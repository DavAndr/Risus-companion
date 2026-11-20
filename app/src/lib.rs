use std::{error::Error, fs, path::Path, rc::Rc};

#[cfg(not(target_os = "android"))]
use std::io::Read;

#[cfg(target_os = "android")]
use std::path::PathBuf;

use directories::ProjectDirs;
use risus_core::{
    AdvancementError, AdvancementMode, Character, CharacterId, Cliche, CreationSettings, Severity,
    adjust_scene_dice, apply_advancement, roll_d6, validate_character,
};
use risus_store::{
    AppSettings, CharacterStorage, JsonCharacterRepository, MAX_IMPORT_BYTES, StoreError,
};
use slint::{Model, ModelRc, VecModel};

#[cfg(target_os = "android")]
mod android_bridge;

slint::include_modules!();

mod advancement;
mod character_library;
mod draft_saver;
mod editor;
mod game_tools;
mod messages;
mod navigation;
mod platform;
mod settings;
mod state;
mod transfer;

use advancement::*;
use character_library::*;
use draft_saver::*;
use editor::*;
use game_tools::*;
use navigation::*;
use settings::*;
use state::*;
use transfer::*;

pub fn run() -> Result<(), Box<dyn Error>> {
    let project_dirs = ProjectDirs::from("com", "DavAndr", "Risus Companion")
        .ok_or_else(|| std::io::Error::other("No se pudo determinar el directorio de datos"))?;
    run_with_data_dir(project_dirs.data_local_dir())
}

fn run_with_data_dir(data_dir: impl AsRef<Path>) -> Result<(), Box<dyn Error>> {
    let app_data_dir = data_dir.as_ref().to_path_buf();
    let repository: Rc<dyn CharacterStorage> = Rc::new(JsonCharacterRepository::new(&app_data_dir));
    let (initial_state, warnings) = load_initial_state(repository);
    let recovered_draft = initial_state.draft.clone();
    let window = MainWindow::new()?;
    apply_theme(&window, initial_state.settings.dark_theme);
    let state = Rc::new(std::cell::RefCell::new(initial_state));
    #[cfg(target_os = "android")]
    {
        state.borrow_mut().app_data_dir = app_data_dir;
    }

    if !warnings.is_empty() {
        set_error(&window, &warnings.join(" "));
    }
    refresh_character_list(&window, &state.borrow().characters);
    connect_callbacks(&window, &state);
    #[cfg(target_os = "android")]
    {
        let weak = window.as_weak();
        let state = Rc::clone(&state);
        android_bridge::set_event_sink(move |event| {
            if let Some(window) = weak.upgrade() {
                handle_android_bridge_event(&window, &state, event);
            }
        });
    }
    if let Some(character) = recovered_draft {
        open_editor(&window, &state, character);
        state.borrow_mut().dirty = true;
        window.set_recovered_draft(true);
    }

    window.run()?;
    Ok(())
}

fn connect_callbacks(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<ListLogic>().on_search_changed(move |_| {
            if let Some(window) = weak.upgrade() {
                refresh_character_list(&window, &state.borrow().characters);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<TransferLogic>()
            .on_import_character(move || {
                if let Some(window) = weak.upgrade() {
                    import_character(&window, &state);
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<TransferLogic>()
            .on_export_character(move |share| {
                if let Some(window) = weak.upgrade() {
                    export_character(&window, &state, share);
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<SheetLogic>().on_open_advancement(move || {
            if let Some(window) = weak.upgrade() {
                open_advancement(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<AdvancementLogic>()
            .on_set_advancement_mode(move |mode| {
                if let Some(window) = weak.upgrade() {
                    set_advancement_mode(&window, &state, mode);
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<AdvancementLogic>()
            .on_toggle_advancement_challenge(move |index| {
                if let Some(window) = weak.upgrade() {
                    toggle_advancement_challenge(&window, &state, index);
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<AdvancementLogic>()
            .on_roll_advancement(move |index| {
                if let Some(window) = weak.upgrade() {
                    roll_advancement(&window, &state, index);
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<ListLogic>().on_create_character(move || {
            if let Some(window) = weak.upgrade() {
                let mut character =
                    Character::new("", state.borrow().settings.creation.base_creation_dice);
                character.cliches.push(Cliche::new(""));
                open_editor(&window, &state, character);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<ListLogic>().on_open_character(move |id| {
            if let Some(window) = weak.upgrade() {
                open_character_view(&window, &state, &id);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<SheetLogic>().on_edit_character(move || {
            if let Some(window) = weak.upgrade() {
                let selected = state.borrow().selected_id;
                let character = selected.and_then(|id| {
                    state
                        .borrow()
                        .characters
                        .iter()
                        .find(|character| character.id == id)
                        .cloned()
                });
                if let Some(character) = character {
                    open_editor(&window, &state, character);
                } else {
                    set_error(&window, "No se encontró el personaje seleccionado.");
                }
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<ListLogic>()
            .on_duplicate_character(move |id| {
                if let Some(window) = weak.upgrade() {
                    duplicate_character(&window, &state, &id);
                }
            });
    }

    {
        let weak = window.as_weak();
        window.global::<ListLogic>().on_request_delete(move |id| {
            if let Some(window) = weak.upgrade() {
                window.set_pending_delete_id(id);
                window.set_show_delete_confirmation(true);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_confirm_delete(move || {
            if let Some(window) = weak.upgrade() {
                delete_character(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        window.on_cancel_delete(move || {
            if let Some(window) = weak.upgrade() {
                window.set_show_delete_confirmation(false);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<EditorLogic>().on_save_character(move || {
            if let Some(window) = weak.upgrade() {
                save_draft(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<EditorLogic>().on_cancel_editing(move || {
            if let Some(window) = weak.upgrade() {
                if window.get_screen() == Screen::Editor && state.borrow().dirty {
                    if let Err(error) = state.borrow_mut().draft_saver.flush() {
                        set_error(&window, &error.to_string());
                        return;
                    }
                    window.set_show_unsaved_confirmation(true);
                } else {
                    state.borrow_mut().draft_saver.cancel();
                    if let Some(character) = state.borrow().draft.as_ref()
                        && let Err(error) = state.borrow().repository.delete_draft(character.id)
                    {
                        set_error(&window, &error.to_string());
                        return;
                    }
                    let mut state = state.borrow_mut();
                    state.draft = None;
                    state.dirty = false;
                    window.set_recovered_draft(false);
                    window.set_screen(Screen::List);
                }
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_discard_changes(move || {
            if let Some(window) = weak.upgrade() {
                state.borrow_mut().draft_saver.cancel();
                if let Some(character) = state.borrow().draft.as_ref()
                    && let Err(error) = state.borrow().repository.delete_draft(character.id)
                {
                    set_error(&window, &error.to_string());
                    return;
                }
                let mut state = state.borrow_mut();
                state.draft = None;
                state.dirty = false;
                window.set_show_unsaved_confirmation(false);
                window.set_recovered_draft(false);
                window.set_screen(Screen::List);
            }
        });
    }

    {
        let weak = window.as_weak();
        window.on_keep_editing(move || {
            if let Some(window) = weak.upgrade() {
                window.set_show_unsaved_confirmation(false);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<EditorLogic>().on_draft_changed(move || {
            if let Some(window) = weak.upgrade() {
                update_draft_from_fields(&window, &state);
                refresh_editor_feedback(&window, &state);
                persist_current_draft(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<EditorLogic>()
            .on_creation_budget_changed(move |value| {
                if let Some(window) = weak.upgrade() {
                    let numeric_value = filter_ascii_digits(value.as_str());
                    window.set_character_budget(numeric_value.clone().into());
                    if update_creation_budget(&window, &state, &numeric_value) {
                        refresh_editor_feedback(&window, &state);
                        persist_current_draft(&window, &state);
                    }
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<EditorLogic>()
            .on_cliche_name_changed(move |index, name| {
                if let Some(window) = weak.upgrade() {
                    update_cliche(&window, &state, index, |cliche| {
                        cliche.name = name.to_string();
                    });
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<EditorLogic>()
            .on_cliche_tools_changed(move |index, tools| {
                if let Some(window) = weak.upgrade() {
                    update_cliche(&window, &state, index, |cliche| {
                        cliche.tools = tools.to_string();
                    });
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<EditorLogic>()
            .on_cliche_dice_changed(move |index, dice| {
                if let Some(window) = weak.upgrade() {
                    update_cliche(&window, &state, index, |cliche| match u8::try_from(dice) {
                        Ok(dice) => cliche.dice = dice,
                        Err(_) => set_error(&window, "El rango del cliché no es válido."),
                    });
                    refresh_cliche_model(&window, &state);
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<EditorLogic>()
            .on_cliche_double_pump_changed(move |index| {
                if let Some(window) = weak.upgrade() {
                    update_cliche(&window, &state, index, |cliche| {
                        cliche.double_pump = !cliche.double_pump;
                    });
                    refresh_cliche_model(&window, &state);
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<EditorLogic>().on_add_cliche(move || {
            if let Some(window) = weak.upgrade() {
                let added = {
                    let mut state = state.borrow_mut();
                    if let Some(draft) = state.draft.as_mut() {
                        draft.cliches.push(Cliche::new(""));
                        state.dirty = true;
                        true
                    } else {
                        false
                    }
                };
                if added {
                    refresh_cliche_model(&window, &state);
                    refresh_editor_feedback(&window, &state);
                    persist_current_draft(&window, &state);
                } else {
                    set_error(&window, "No hay una ficha en edición.");
                }
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<EditorLogic>()
            .on_move_cliche(move |index, offset| {
                if let Some(window) = weak.upgrade() {
                    move_cliche(&window, &state, index, offset);
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<EditorLogic>()
            .on_remove_cliche(move |index| {
                if let Some(window) = weak.upgrade() {
                    remove_cliche(&window, &state, index);
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<EditorLogic>()
            .on_hook_changed(move |index, value| {
                if let Some(window) = weak.upgrade() {
                    update_hook(&window, &state, index, value.to_string());
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<EditorLogic>().on_remove_hook(move |index| {
            if let Some(window) = weak.upgrade() {
                remove_hook(&window, &state, index);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<EditorLogic>().on_add_hook(move || {
            if let Some(window) = weak.upgrade() {
                let added = {
                    let mut state = state.borrow_mut();
                    if let Some(draft) = state.draft.as_mut() {
                        draft.hooks.push(String::new());
                        state.dirty = true;
                        true
                    } else {
                        false
                    }
                };
                if added {
                    refresh_hook_model(&window, &state);
                    refresh_editor_feedback(&window, &state);
                    persist_current_draft(&window, &state);
                } else {
                    set_error(&window, "No hay una ficha en edición.");
                }
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<EditorLogic>()
            .on_add_lucky_shot_die(move || {
                if let Some(window) = weak.upgrade() {
                    adjust_lucky_shot_dice(&window, &state, true);
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<EditorLogic>()
            .on_remove_lucky_shot_die(move || {
                if let Some(window) = weak.upgrade() {
                    adjust_lucky_shot_dice(&window, &state, false);
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<SettingsLogic>().on_open_settings(move || {
            if let Some(window) = weak.upgrade() {
                open_settings(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<SettingsLogic>().on_save_settings(move || {
            if let Some(window) = weak.upgrade() {
                save_settings(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        window.global::<SheetLogic>().on_back_to_main(move || {
            if let Some(window) = weak.upgrade() {
                match back_target(window.get_screen(), false) {
                    BackAction::GoTo(screen) => window.set_screen(screen),
                    BackAction::ConfirmDiscard => window.set_show_unsaved_confirmation(true),
                    BackAction::Exit => {}
                }
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<SheetLogic>().on_open_game_tools(move || {
            if let Some(window) = weak.upgrade() {
                open_game_tools(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<GameLogic>()
            .on_select_game_cliche(move |index| {
                if let Some(window) = weak.upgrade() {
                    let Ok(index) = usize::try_from(index) else {
                        set_error(&window, "El índice del cliché no es válido.");
                        return;
                    };
                    if selected_character(&state)
                        .is_none_or(|character| index >= character.cliches.len())
                    {
                        set_error(&window, "No se encontró el cliché elegido.");
                        return;
                    }
                    window.set_selected_game_cliche(index as i32);
                    window.set_error_message("".into());
                    window.set_game_has_result(false);
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<GameLogic>()
            .on_adjust_game_cliche(move |index, increase| {
                if let Some(window) = weak.upgrade() {
                    adjust_game_cliche(&window, &state, index, increase);
                }
            });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window
            .global::<GameLogic>()
            .on_roll_selected_cliche(move || {
                if let Some(window) = weak.upgrade() {
                    roll_selected_cliche(&window, &state);
                }
            });
    }

    {
        let weak = window.as_weak();
        window.on_dismiss_error(move || {
            if let Some(window) = weak.upgrade() {
                window.set_error_message("".into());
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.window().on_close_requested(move || {
            let Some(window) = weak.upgrade() else {
                return slint::CloseRequestResponse::HideWindow;
            };
            match back_target(window.get_screen(), state.borrow().dirty) {
                BackAction::GoTo(screen) => {
                    window.set_screen(screen);
                    slint::CloseRequestResponse::KeepWindowShown
                }
                BackAction::ConfirmDiscard => {
                    if let Err(error) = state.borrow_mut().draft_saver.flush() {
                        set_error(&window, &error.to_string());
                        slint::CloseRequestResponse::KeepWindowShown
                    } else {
                        window.set_show_unsaved_confirmation(true);
                        slint::CloseRequestResponse::KeepWindowShown
                    }
                }
                BackAction::Exit => {
                    if let Err(error) = state.borrow_mut().draft_saver.flush() {
                        set_error(&window, &error.to_string());
                        slint::CloseRequestResponse::KeepWindowShown
                    } else {
                        slint::CloseRequestResponse::HideWindow
                    }
                }
            }
        });
    }
}

fn refresh_character_list(window: &MainWindow, characters: &[Character]) {
    let query = window.get_search_query().to_string().trim().to_lowercase();
    let cards = characters
        .iter()
        .filter(|character| {
            query.is_empty()
                || character.name.to_lowercase().contains(&query)
                || character
                    .cliches
                    .iter()
                    .any(|cliche| cliche.name.to_lowercase().contains(&query))
        })
        .map(|character| CharacterCard {
            id: character.id.to_string().into(),
            name: character.name.clone().into(),
            cliche_count: i32::try_from(character.cliches.len()).unwrap_or(i32::MAX),
        })
        .collect::<Vec<_>>();
    window.set_characters(ModelRc::new(VecModel::from(cards)));
}

fn set_cliche_model(window: &MainWindow, cliches: &[Cliche]) {
    let items = cliches
        .iter()
        .map(|cliche| ClicheItem {
            name: cliche.name.clone().into(),
            dice: i32::from(cliche.dice),
            double_pump: cliche.double_pump,
            tools: cliche.tools.clone().into(),
        })
        .collect::<Vec<_>>();
    window.set_cliches(ModelRc::new(VecModel::from(items)));
}

fn set_hook_model(window: &MainWindow, hooks: &[String]) {
    let items = hooks
        .iter()
        .map(|hook| HookItem {
            value: hook.clone().into(),
        })
        .collect::<Vec<_>>();
    window.set_hooks(ModelRc::new(VecModel::from(items)));
}

fn set_validation_model(window: &MainWindow, issues: &[risus_core::ValidationIssue]) {
    let items = issues
        .iter()
        .map(|issue| ValidationItem {
            code: issue.code.as_str().into(),
            is_error: issue.severity == Severity::Error,
        })
        .collect::<Vec<_>>();
    window.set_validation_issues(ModelRc::new(VecModel::from(items)));
}

fn parse_character_id(window: &MainWindow, value: &str) -> Option<CharacterId> {
    match CharacterId::parse(value) {
        Ok(id) => Some(id),
        Err(error) => {
            set_error(
                window,
                &format!("El identificador de ficha no es válido: {error}"),
            );
            None
        }
    }
}

fn apply_theme(window: &MainWindow, dark: bool) {
    window.set_dark_theme(dark);
}

fn set_error(window: &MainWindow, message: &str) {
    window.set_error_message(message.into());
}

#[allow(dead_code)]
fn sync_model<T: Clone + PartialEq + 'static>(model: &VecModel<T>, desired: Vec<T>) {
    if model.row_count() == desired.len() {
        for (index, desired) in desired.iter().enumerate() {
            let current = model.row_data(index);
            if current.as_ref() != Some(desired) {
                model.set_row_data(index, desired.clone());
            }
        }
    } else {
        model.set_vec(desired);
    }
}

fn to_slint_int(value: u32) -> i32 {
    value.min(i32::MAX as u32) as i32
}

fn filter_ascii_digits(value: &str) -> String {
    value.chars().filter(char::is_ascii_digit).collect()
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: slint::android::AndroidApp) {
    if let Err(error) = android_bridge::initialize(app.clone()) {
        eprintln!("{error}");
        return;
    }
    if let Err(error) = slint::android::init(app.clone()) {
        eprintln!("No se pudo inicializar el backend Android de Slint: {error}");
        return;
    }

    let Some(data_dir) = app.internal_data_path() else {
        eprintln!("Android no proporcionó el directorio de datos internos.");
        return;
    };
    if let Err(error) = run_with_data_dir(data_dir) {
        eprintln!("No se pudo ejecutar Risus Companion: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use slint::Model;

    use risus_core::Character;
    use risus_store::{
        AppSettings, CharacterListing, CharacterRepository, CharacterStorage, DraftRepository,
        SettingsRepository, StoreError,
    };

    use super::{
        BackAction, CharacterLibrary, DraftSaver, EditorSession, adjust_scene_dice, back_target,
        filter_ascii_digits, load_initial_state, sync_model, to_slint_int,
    };

    struct FakeStorage {
        draft_error: bool,
        settings_error: bool,
        save_count: Rc<RefCell<usize>>,
    }

    impl CharacterRepository for FakeStorage {
        fn list(&self) -> Result<CharacterListing, StoreError> {
            Ok(CharacterListing {
                characters: Vec::new(),
                skipped: Vec::new(),
            })
        }
        fn get(&self, _id: risus_core::CharacterId) -> Result<Character, StoreError> {
            Err(StoreError::NotFound { id: _id })
        }
        fn save(&self, _character: &Character) -> Result<(), StoreError> {
            Ok(())
        }
        fn delete(&self, _id: risus_core::CharacterId) -> Result<(), StoreError> {
            Ok(())
        }
        fn export_json(&self, _id: risus_core::CharacterId) -> Result<Vec<u8>, StoreError> {
            Ok(Vec::new())
        }
        fn import_json(&self, _contents: &[u8]) -> Result<Character, StoreError> {
            Ok(Character::new("Importada", 10))
        }
    }

    impl DraftRepository for FakeStorage {
        fn load_draft(&self) -> Result<Option<Character>, StoreError> {
            if self.draft_error {
                Err(StoreError::Io {
                    operation: "leer",
                    path: "draft.json".into(),
                    source: std::io::Error::other("borrador corrupto"),
                })
            } else {
                Ok(None)
            }
        }
        fn save_draft(&self, _character: &Character) -> Result<(), StoreError> {
            *self.save_count.borrow_mut() += 1;
            Ok(())
        }
        fn delete_draft(&self, _id: risus_core::CharacterId) -> Result<bool, StoreError> {
            Ok(false)
        }
    }

    impl SettingsRepository for FakeStorage {
        fn load_settings(&self) -> Result<AppSettings, StoreError> {
            if self.settings_error {
                Err(StoreError::Io {
                    operation: "leer",
                    path: "settings.json".into(),
                    source: std::io::Error::other("ajustes corruptos"),
                })
            } else {
                Ok(AppSettings::default())
            }
        }
        fn save_settings(&self, _settings: &AppSettings) -> Result<(), StoreError> {
            Ok(())
        }
    }

    #[test]
    fn budget_values_saturate_at_the_ui_integer_limit() {
        assert_eq!(to_slint_int(i32::MAX as u32), i32::MAX);
        assert_eq!(to_slint_int(u32::MAX), i32::MAX);
    }

    #[test]
    fn creation_budget_input_keeps_only_ascii_digits() {
        assert_eq!(filter_ascii_digits("12 dados 3"), "123");
        assert_eq!(filter_ascii_digits("4.5"), "45");
        assert_eq!(filter_ascii_digits(""), "");
    }

    #[test]
    fn back_navigation_matches_the_screen_table() {
        assert_eq!(back_target(super::Screen::List, false), BackAction::Exit);
        assert_eq!(
            back_target(super::Screen::Editor, false),
            BackAction::GoTo(super::Screen::List)
        );
        assert_eq!(
            back_target(super::Screen::Editor, true),
            BackAction::ConfirmDiscard
        );
        assert_eq!(
            back_target(super::Screen::Sheet, false),
            BackAction::GoTo(super::Screen::List)
        );
        assert_eq!(
            back_target(super::Screen::About, false),
            BackAction::GoTo(super::Screen::List)
        );
        assert_eq!(
            back_target(super::Screen::Settings, false),
            BackAction::GoTo(super::Screen::List)
        );
        assert_eq!(
            back_target(super::Screen::Tools, false),
            BackAction::GoTo(super::Screen::Sheet)
        );
        assert_eq!(
            back_target(super::Screen::Advancement, false),
            BackAction::GoTo(super::Screen::Sheet)
        );
    }

    #[test]
    fn game_dice_adjust_by_exactly_one_and_stay_within_bounds() {
        assert_eq!(adjust_scene_dice(3, 1), 4);
        assert_eq!(adjust_scene_dice(3, -1), 2);
        assert_eq!(adjust_scene_dice(0, -1), 0);
        assert_eq!(adjust_scene_dice(u8::MAX, 1), u8::MAX);
    }

    #[test]
    fn initial_state_uses_default_settings_when_settings_are_corrupt() {
        let storage: Rc<dyn CharacterStorage> = Rc::new(FakeStorage {
            draft_error: false,
            settings_error: true,
            save_count: Rc::new(RefCell::new(0)),
        });
        let (state, warnings) = load_initial_state(storage);
        assert_eq!(state.settings, AppSettings::default());
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("configuración"))
        );
    }

    #[test]
    fn draft_saver_batches_changes_and_cancel_discards_pending_save() {
        let count = Rc::new(RefCell::new(0));
        let storage: Rc<dyn CharacterStorage> = Rc::new(FakeStorage {
            draft_error: false,
            settings_error: false,
            save_count: Rc::clone(&count),
        });
        let mut saver = DraftSaver::new(storage);
        for index in 0..5 {
            saver.mark_changed(Character::new(format!("Borrador {index}"), 10));
        }
        assert_eq!(*count.borrow(), 0);
        saver.flush().expect("flush de borrador");
        assert_eq!(*count.borrow(), 1);

        saver.mark_changed(Character::new("Cancelado", 10));
        saver.cancel();
        saver.flush().expect("flush cancelado");
        assert_eq!(*count.borrow(), 1);
    }

    #[test]
    fn editor_session_detects_edit_revert_and_save_baseline() {
        let original = Character::new("Aventurero", 10);
        let mut session = EditorSession {
            draft: original.clone(),
            baseline: original,
        };
        assert!(!session.is_dirty());
        session.draft.name = "Modificada".to_string();
        assert!(session.is_dirty());
        session.draft.name = "Aventurero".to_string();
        assert!(!session.is_dirty());
        session.baseline = session.draft.clone();
        assert!(!session.is_dirty());
    }

    #[test]
    fn sync_model_updates_equal_and_different_lengths() {
        let model = slint::VecModel::from(vec![1_i32, 2_i32]);
        sync_model(&model, vec![1, 3]);
        assert_eq!(model.row_data(1), Some(3));
        sync_model(&model, vec![1, 3, 4]);
        assert_eq!(model.row_count(), 3);
        sync_model(&model, vec![1]);
        assert_eq!(model.row_count(), 1);
    }

    #[test]
    fn character_library_updates_cache_only_after_successful_save() {
        let storage: Rc<dyn CharacterStorage> = Rc::new(FakeStorage {
            draft_error: false,
            settings_error: false,
            save_count: Rc::new(RefCell::new(0)),
        });
        let mut library = CharacterLibrary::new(Rc::clone(&storage), Vec::new());
        let character = Character::new("Guardada", 10);
        library.save(character.clone()).expect("guardar biblioteca");
        assert_eq!(library.all(), &[character]);
    }

    #[test]
    fn initial_state_drops_corrupt_draft_with_warning() {
        let storage: Rc<dyn CharacterStorage> = Rc::new(FakeStorage {
            draft_error: true,
            settings_error: false,
            save_count: Rc::new(RefCell::new(0)),
        });
        let (state, warnings) = load_initial_state(storage);
        assert!(state.draft.is_none());
        assert!(warnings.iter().any(|warning| warning.contains("borrador")));
    }
}
