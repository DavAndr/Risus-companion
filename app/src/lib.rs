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
use slint::{ModelRc, VecModel};

#[cfg(target_os = "android")]
mod android_bridge;

slint::include_modules!();

#[derive(Clone, Copy, Debug, PartialEq)]
enum BackAction {
    GoTo(Screen),
    ConfirmDiscard,
    Exit,
}

fn back_target(screen: Screen, editor_dirty: bool) -> BackAction {
    match screen {
        Screen::Editor if editor_dirty => BackAction::ConfirmDiscard,
        Screen::Editor | Screen::Settings | Screen::Sheet | Screen::About => {
            BackAction::GoTo(Screen::List)
        }
        Screen::Tools => BackAction::GoTo(Screen::Sheet),
        Screen::Advancement => BackAction::GoTo(Screen::Sheet),
        Screen::List => BackAction::Exit,
    }
}

struct DraftSaver {
    repository: Rc<dyn CharacterStorage>,
    pending: Option<Character>,
    timer: slint::Timer,
}

impl DraftSaver {
    fn new(repository: Rc<dyn CharacterStorage>) -> Self {
        Self {
            repository,
            pending: None,
            timer: slint::Timer::default(),
        }
    }

    fn mark_changed(&mut self, character: Character) {
        self.pending = Some(character.clone());
        self.timer.stop();
        let repository = Rc::clone(&self.repository);
        self.timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(750),
            move || {
                let _ = repository.save_draft(&character);
            },
        );
    }

    fn flush(&mut self) -> Result<(), StoreError> {
        let Some(character) = self.pending.take() else {
            return Ok(());
        };
        self.timer.stop();
        self.repository.save_draft(&character)
    }

    fn cancel(&mut self) {
        self.pending = None;
        self.timer.stop();
    }
}

struct AppState {
    repository: Rc<dyn CharacterStorage>,
    draft_saver: DraftSaver,
    #[cfg(target_os = "android")]
    app_data_dir: PathBuf,
    characters: Vec<Character>,
    selected_id: Option<CharacterId>,
    draft: Option<Character>,
    dirty: bool,
    settings: AppSettings,
    game_character_id: Option<CharacterId>,
    game_cliche_signature: Vec<(String, u8)>,
    game_dice: Vec<u8>,
    io_pending: bool,
    #[cfg(target_os = "android")]
    pending_export_path: Option<PathBuf>,
    advancement_challenged: Vec<bool>,
    advancement_results: Vec<String>,
    advancement_mode: AdvancementMode,
}

fn load_initial_state(storage: Rc<dyn CharacterStorage>) -> (AppState, Vec<String>) {
    let mut warnings = Vec::new();

    let listing = match storage.list() {
        Ok(listing) => listing,
        Err(error) => {
            warnings.push(format!("No se pudieron listar las fichas: {error}"));
            risus_store::CharacterListing {
                characters: Vec::new(),
                skipped: Vec::new(),
            }
        }
    };
    if !listing.skipped.is_empty() {
        warnings.push(format!(
            "Se omitieron {} archivos que no se pudieron leer.",
            listing.skipped.len()
        ));
    }

    let draft = match storage.load_draft() {
        Ok(draft) => draft,
        Err(error) => {
            warnings.push(format!("No se pudo cargar el borrador: {error}"));
            None
        }
    };
    let settings = match storage.load_settings() {
        Ok(settings) => settings,
        Err(error) => {
            warnings.push(format!("No se pudo cargar la configuración: {error}"));
            AppSettings::default()
        }
    };

    let draft_saver = DraftSaver::new(Rc::clone(&storage));
    let state = AppState {
        repository: storage,
        draft_saver,
        #[cfg(target_os = "android")]
        app_data_dir: PathBuf::new(),
        characters: listing.characters,
        selected_id: None,
        draft: draft.clone(),
        dirty: draft.is_some(),
        settings,
        game_character_id: None,
        game_cliche_signature: Vec::new(),
        game_dice: Vec::new(),
        io_pending: false,
        #[cfg(target_os = "android")]
        pending_export_path: None,
        advancement_challenged: Vec::new(),
        advancement_results: Vec::new(),
        advancement_mode: AdvancementMode::Adventure,
    };
    (state, warnings)
}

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
        window.on_search_changed(move |_| {
            if let Some(window) = weak.upgrade() {
                refresh_character_list(&window, &state.borrow().characters);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_import_character(move || {
            if let Some(window) = weak.upgrade() {
                import_character(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_export_character(move |share| {
            if let Some(window) = weak.upgrade() {
                export_character(&window, &state, share);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_open_advancement(move || {
            if let Some(window) = weak.upgrade() {
                open_advancement(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_set_advancement_mode(move |mode| {
            if let Some(window) = weak.upgrade() {
                set_advancement_mode(&window, &state, mode);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_toggle_advancement_challenge(move |index| {
            if let Some(window) = weak.upgrade() {
                toggle_advancement_challenge(&window, &state, index);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_roll_advancement(move |index| {
            if let Some(window) = weak.upgrade() {
                roll_advancement(&window, &state, index);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_create_character(move || {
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
        window.on_open_character(move |id| {
            if let Some(window) = weak.upgrade() {
                open_character_view(&window, &state, &id);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_edit_character(move || {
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
        window.on_duplicate_character(move |id| {
            if let Some(window) = weak.upgrade() {
                duplicate_character(&window, &state, &id);
            }
        });
    }

    {
        let weak = window.as_weak();
        window.on_request_delete(move |id| {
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
        window.on_save_character(move || {
            if let Some(window) = weak.upgrade() {
                save_draft(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_cancel_editing(move || {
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
        window.on_draft_changed(move || {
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
        window.on_creation_budget_changed(move |value| {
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
        window.on_cliche_name_changed(move |index, name| {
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
        window.on_cliche_tools_changed(move |index, tools| {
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
        window.on_cliche_dice_changed(move |index, dice| {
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
        window.on_cliche_double_pump_changed(move |index| {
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
        window.on_add_cliche(move || {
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
        window.on_move_cliche(move |index, offset| {
            if let Some(window) = weak.upgrade() {
                move_cliche(&window, &state, index, offset);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_remove_cliche(move |index| {
            if let Some(window) = weak.upgrade() {
                remove_cliche(&window, &state, index);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_hook_changed(move |index, value| {
            if let Some(window) = weak.upgrade() {
                update_hook(&window, &state, index, value.to_string());
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_remove_hook(move |index| {
            if let Some(window) = weak.upgrade() {
                remove_hook(&window, &state, index);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_add_hook(move || {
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
        window.on_add_lucky_shot_die(move || {
            if let Some(window) = weak.upgrade() {
                adjust_lucky_shot_dice(&window, &state, true);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_remove_lucky_shot_die(move || {
            if let Some(window) = weak.upgrade() {
                adjust_lucky_shot_dice(&window, &state, false);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_open_settings(move || {
            if let Some(window) = weak.upgrade() {
                open_settings(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_save_settings(move || {
            if let Some(window) = weak.upgrade() {
                save_settings(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        window.on_back_to_main(move || {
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
        window.on_open_game_tools(move || {
            if let Some(window) = weak.upgrade() {
                open_game_tools(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_select_game_cliche(move |index| {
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
        window.on_adjust_game_cliche(move |index, increase| {
            if let Some(window) = weak.upgrade() {
                adjust_game_cliche(&window, &state, index, increase);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_roll_selected_cliche(move || {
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

fn import_character(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    if state.borrow().io_pending {
        set_error(window, "Ya hay una operación de archivos en curso.");
        return;
    }

    #[cfg(target_os = "android")]
    {
        state.borrow_mut().io_pending = true;
        if let Err(error) = android_bridge::request_import() {
            state.borrow_mut().io_pending = false;
            set_error(window, &error);
        }
    }
    #[cfg(not(target_os = "android"))]
    if let Some(path) = rfd::FileDialog::new()
        .add_filter("JSON", &["json"])
        .pick_file()
    {
        match read_import_file(&path) {
            Ok(contents) => import_character_json(window, state, &contents),
            Err(error) => set_error(
                window,
                &format!("No se pudo leer el archivo {}: {error}", path.display()),
            ),
        }
    }
}

#[cfg(not(target_os = "android"))]
fn read_import_file(path: &Path) -> std::io::Result<Vec<u8>> {
    const MAX_IMPORT_SIZE: u64 = MAX_IMPORT_BYTES as u64;
    let file = fs::File::open(path)?;
    let mut contents = Vec::new();
    file.take(MAX_IMPORT_SIZE + 1).read_to_end(&mut contents)?;
    if contents.len() as u64 > MAX_IMPORT_SIZE {
        return Err(std::io::Error::other(
            "El archivo supera el límite de importación de 5 MiB.",
        ));
    }
    Ok(contents)
}

fn import_character_json(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    contents: &[u8],
) {
    if contents.len() > MAX_IMPORT_BYTES {
        set_error(
            window,
            "El archivo supera el límite de importación de 5 MiB.",
        );
        return;
    }

    let repository = Rc::clone(&state.borrow().repository);
    let character = match repository.import_json(contents) {
        Ok(character) => character,
        Err(error) => {
            set_error(window, &error.to_string());
            return;
        }
    };

    let name = character.name.clone();
    {
        let mut state = state.borrow_mut();
        state.characters.push(character);
        state
            .characters
            .sort_by_key(|item| item.name.to_lowercase());
    }
    window.set_error_message("".into());
    window.set_status_message(format!("Se importó la ficha «{name}» correctamente.").into());
    refresh_character_list(window, &state.borrow().characters);
}

fn export_character(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>, share: bool) {
    if state.borrow().io_pending {
        set_error(window, "Ya hay una operación de archivos en curso.");
        return;
    }
    let Some(character) = selected_character(state) else {
        set_error(
            window,
            "No se encontró la ficha seleccionada para exportar.",
        );
        return;
    };
    let repository = Rc::clone(&state.borrow().repository);
    let contents = match repository.export_json(character.id) {
        Ok(contents) => contents,
        Err(error) => {
            set_error(window, &error.to_string());
            return;
        }
    };
    let filename = export_filename(&character.name);

    #[cfg(target_os = "android")]
    {
        let path = state
            .borrow()
            .app_data_dir
            .join("exports")
            .join(format!("{}-{filename}", character.id));
        let result = (|| {
            let parent = path
                .parent()
                .ok_or_else(|| std::io::Error::other("La ruta de exportación no tiene carpeta"))?;
            fs::create_dir_all(parent)?;
            fs::write(&path, contents)?;
            android_bridge::request_export(
                path.to_str()
                    .ok_or_else(|| std::io::Error::other("La ruta no es UTF-8"))?,
                &filename,
                share,
            )
            .map_err(std::io::Error::other)
        })();
        match result {
            Ok(()) => {
                let mut app_state = state.borrow_mut();
                app_state.io_pending = true;
                app_state.pending_export_path = Some(path);
                window.set_error_message("".into());
                window.set_status_message(
                    if share {
                        "Elegí dónde guardar el JSON; después se va a abrir el menú para compartir."
                    } else {
                        "Elegí dónde guardar el archivo JSON."
                    }
                    .into(),
                );
            }
            Err(error) => {
                let _ = fs::remove_file(&path);
                set_error(
                    window,
                    &format!("No se pudo preparar la exportación: {error}"),
                );
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name(&filename)
            .save_file()
        else {
            return;
        };
        match fs::write(&path, contents) {
            Ok(()) => {
                window.set_error_message("".into());
                window.set_status_message(
                    format!("Se exportó el JSON en {}.", path.display()).into(),
                );
            }
            Err(error) => set_error(
                window,
                &format!("No se pudo escribir el archivo {}: {error}", path.display()),
            ),
        }
        if share {
            window.set_status_message(
                format!(
                    "Guardé el JSON en {}. En escritorio, compartilo desde el explorador de archivos.",
                    path.display()
                )
                .into(),
            );
        }
    }
}

fn export_filename(character_name: &str) -> String {
    let safe_name = character_name
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || matches!(character, ' ' | '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .to_string();
    if safe_name.is_empty() {
        "personaje.json".to_string()
    } else {
        format!("{safe_name}.json")
    }
}

#[cfg(target_os = "android")]
fn handle_android_bridge_event(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    event: android_bridge::BridgeEvent,
) {
    match event {
        android_bridge::BridgeEvent::Imported(Ok(contents)) => {
            state.borrow_mut().io_pending = false;
            import_character_json(window, state, &contents);
        }
        android_bridge::BridgeEvent::Imported(Err(error)) => {
            state.borrow_mut().io_pending = false;
            set_error(window, &error);
        }
        android_bridge::BridgeEvent::ImportCancelled => {
            state.borrow_mut().io_pending = false;
        }
        android_bridge::BridgeEvent::Exported(result) => {
            let path = {
                let mut state = state.borrow_mut();
                state.io_pending = false;
                state.pending_export_path.take()
            };
            if let Some(path) = path
                && let Err(error) = fs::remove_file(&path)
            {
                set_error(
                    window,
                    &format!("Se exportó el archivo, pero no se pudo borrar el temporal: {error}"),
                );
                return;
            }
            match result {
                Ok(()) => {
                    window.set_error_message("".into());
                    window.set_status_message("La ficha se exportó correctamente.".into());
                }
                Err(error) => set_error(window, &error),
            }
        }
        android_bridge::BridgeEvent::ExportCancelled => {
            let path = {
                let mut state = state.borrow_mut();
                state.io_pending = false;
                state.pending_export_path.take()
            };
            if let Some(path) = path
                && let Err(error) = fs::remove_file(&path)
            {
                set_error(
                    window,
                    &format!("No se pudo borrar el archivo temporal de exportación: {error}"),
                );
            }
        }
    }
}

fn open_advancement(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let Some(character) = selected_character(state) else {
        set_error(window, "No se encontró la ficha para registrar avances.");
        return;
    };
    {
        let mut state = state.borrow_mut();
        state.advancement_challenged = vec![false; character.cliches.len()];
        state.advancement_results = vec![String::new(); character.cliches.len()];
        state.advancement_mode = AdvancementMode::Adventure;
    }
    window.set_advancement_mode(0);
    window.set_advancement_name("".into());
    window.set_new_cliche_name("".into());
    window.set_error_message("".into());
    window.set_status_message("".into());
    refresh_advancement_models(window, state, &character);
    window.set_screen(Screen::Advancement);
}

fn set_advancement_mode(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>, mode: i32) {
    let mode = match mode {
        0 => AdvancementMode::Adventure,
        1 => AdvancementMode::MidSession,
        2 => AdvancementMode::LongHaul,
        3 => AdvancementMode::NewCliche,
        _ => {
            set_error(window, "El tipo de avance seleccionado no es válido.");
            return;
        }
    };
    let mut app_state = state.borrow_mut();
    app_state.advancement_mode = mode;
    app_state.advancement_challenged.fill(false);
    app_state.advancement_results.fill(String::new());
    window.set_advancement_mode(advancement_mode_code(mode));
    if let Some(character) = app_state
        .selected_id
        .and_then(|id| {
            app_state
                .characters
                .iter()
                .find(|character| character.id == id)
        })
        .cloned()
    {
        drop(app_state);
        refresh_advancement_models(window, state, &character);
    }
}

fn toggle_advancement_challenge(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    index: i32,
) {
    let Ok(index) = usize::try_from(index) else {
        set_error(window, "El índice del cliché no es válido.");
        return;
    };
    let character = selected_character(state);
    let Some(character) = character else {
        set_error(window, "No se encontró la ficha seleccionada.");
        return;
    };
    {
        let mut state = state.borrow_mut();
        if index >= state.advancement_challenged.len() || index >= character.cliches.len() {
            set_error(window, "No se encontró el cliché elegido.");
            return;
        }
        if state.advancement_mode == AdvancementMode::LongHaul {
            state.advancement_challenged.fill(false);
        }
        state.advancement_challenged[index] = !state.advancement_challenged[index];
        state.advancement_results[index].clear();
    }
    refresh_advancement_models(window, state, &character);
}

fn roll_advancement(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>, index: i32) {
    let Ok(index) = usize::try_from(index) else {
        set_error(window, "El índice del cliché no es válido.");
        return;
    };
    let Some(character) = selected_character(state) else {
        set_error(window, "No se encontró la ficha seleccionada.");
        return;
    };
    let mode = state.borrow().advancement_mode;
    if !state
        .borrow()
        .advancement_challenged
        .get(index)
        .copied()
        .unwrap_or(false)
    {
        set_error(window, "Marcá el cliché como desafiado antes de tirar.");
        return;
    }
    let Some(cliche) = character.cliches.get(index) else {
        set_error(window, "No se encontró el cliché elegido.");
        return;
    };
    let results = match roll_d6(u32::from(cliche.dice)) {
        Ok(results) => results,
        Err(error) => {
            set_error(window, &error.to_string());
            return;
        }
    };
    let mut updated = character;
    let new_name = window.get_new_cliche_name().to_string();
    let adventure = window.get_advancement_name().to_string();
    match apply_advancement(
        &mut updated,
        index,
        results.clone(),
        mode,
        adventure,
        (mode == AdvancementMode::NewCliche).then_some(new_name.as_str()),
    ) {
        Ok(record) => {
            if !save_advanced_character(window, state, updated.clone()) {
                return;
            }
            let results_text = results
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            let text = if record.mode == AdvancementMode::NewCliche {
                format!(
                    "Resultados: {results_text}. Se agregó {} (1).",
                    record.cliche_name
                )
            } else {
                format!(
                    "Resultados: {results_text}. {} sube de {} a {} dados.",
                    record.cliche_name, record.previous_dice, record.new_dice
                )
            };
            {
                let mut state = state.borrow_mut();
                state
                    .advancement_challenged
                    .resize(updated.cliches.len(), false);
                state
                    .advancement_results
                    .resize(updated.cliches.len(), String::new());
                if let Some(result) = state.advancement_results.get_mut(index) {
                    *result = text;
                }
            }
        }
        Err(AdvancementError::RollDoesNotQualify) => {
            let results_text = results
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            if let Some(result) = state.borrow_mut().advancement_results.get_mut(index) {
                *result = format!("Resultados: {results_text}. No avanza.");
            }
        }
        Err(error) => {
            set_error(window, &error.to_string());
            return;
        }
    }
    window.set_error_message("".into());
    refresh_advancement_models(window, state, &selected_character(state).unwrap_or(updated));
}

fn save_advanced_character(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    character: Character,
) -> bool {
    let repository = Rc::clone(&state.borrow().repository);
    if let Err(error) = repository.save(&character) {
        set_error(window, &error.to_string());
        return false;
    }
    let mut state = state.borrow_mut();
    let Some(existing) = state
        .characters
        .iter_mut()
        .find(|existing| existing.id == character.id)
    else {
        set_error(
            window,
            "No se encontró la ficha que se estaba actualizando.",
        );
        return false;
    };
    *existing = character.clone();
    window.set_error_message("".into());
    refresh_character_list(window, &state.characters);
    true
}

fn refresh_advancement_models(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    character: &Character,
) {
    let (challenged, results) = {
        let state = state.borrow();
        (
            state.advancement_challenged.clone(),
            state.advancement_results.clone(),
        )
    };
    let cliches = character
        .cliches
        .iter()
        .enumerate()
        .map(|(index, cliche)| AdvancementClicheItem {
            name: cliche.name.clone().into(),
            dice: i32::from(cliche.dice),
            challenged: challenged.get(index).copied().unwrap_or(false),
            result: results.get(index).cloned().unwrap_or_default().into(),
        })
        .collect::<Vec<_>>();
    window.set_advancement_cliches(ModelRc::new(VecModel::from(cliches)));
    let history = character
        .advancement_history
        .iter()
        .rev()
        .map(|record| AdvancementHistoryItem {
            adventure: record.adventure.clone().into(),
            cliche_name: record.cliche_name.clone().into(),
            previous_dice: i32::from(record.previous_dice),
            new_dice: i32::from(record.new_dice),
            results: record
                .results
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(", ")
                .into(),
            mode: advancement_mode_code(record.mode),
        })
        .collect::<Vec<_>>();
    window.set_advancement_history(ModelRc::new(VecModel::from(history)));
}

fn advancement_mode_code(mode: AdvancementMode) -> i32 {
    match mode {
        AdvancementMode::Adventure => 0,
        AdvancementMode::MidSession => 1,
        AdvancementMode::LongHaul => 2,
        AdvancementMode::NewCliche => 3,
    }
}

fn open_settings(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let settings = state.borrow().settings;
    window.set_error_message("".into());
    window.set_settings_base_dice(settings.creation.base_creation_dice.to_string().into());
    window.set_settings_max_cliche_dice(settings.creation.max_cliche_dice.to_string().into());
    window.set_settings_max_hooks(settings.creation.max_hooks.to_string().into());
    window.set_settings_gm_mode(settings.creation.gm_mode);
    window.set_settings_dark_theme(settings.dark_theme);
    window.set_screen(Screen::Settings);
}

fn save_settings(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let settings = AppSettings {
        schema_version: 1,
        creation: CreationSettings {
            base_creation_dice: match window.get_settings_base_dice().trim().parse::<u32>() {
                Ok(value) => value,
                Err(_) => {
                    set_error(
                        window,
                        "El presupuesto base debe ser un entero entre 0 y 65535.",
                    );
                    return;
                }
            },
            max_cliche_dice: match window.get_settings_max_cliche_dice().trim().parse::<u8>() {
                Ok(value @ 1..=6) => value,
                _ => {
                    set_error(window, "El tope por cliché debe estar entre 1 y 6.");
                    return;
                }
            },
            max_hooks: match window.get_settings_max_hooks().trim().parse::<u32>() {
                Ok(value) => value,
                Err(_) => {
                    set_error(
                        window,
                        "El máximo de Hooks debe ser un entero entre 0 y 65535.",
                    );
                    return;
                }
            },
            gm_mode: window.get_settings_gm_mode(),
        },
        dark_theme: window.get_settings_dark_theme(),
    };

    let repository = Rc::clone(&state.borrow().repository);
    if let Err(error) = repository.save_settings(&settings) {
        set_error(window, &error.to_string());
        return;
    }
    state.borrow_mut().settings = settings;
    apply_theme(window, settings.dark_theme);
    window.set_error_message("".into());
    window.set_screen(Screen::List);
}

fn open_game_tools(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let selected_id = state.borrow().selected_id;
    let Some(character) = selected_id.and_then(|id| {
        state
            .borrow()
            .characters
            .iter()
            .find(|character| character.id == id)
            .cloned()
    }) else {
        set_error(window, "No se encontró la ficha seleccionada.");
        return;
    };

    window.set_error_message("".into());
    {
        let mut state = state.borrow_mut();
        let cliche_signature = character
            .cliches
            .iter()
            .map(|cliche| (cliche.name.clone(), cliche.dice))
            .collect::<Vec<_>>();
        if state.game_character_id != Some(character.id)
            || state.game_cliche_signature != cliche_signature
        {
            state.game_character_id = Some(character.id);
            state.game_cliche_signature = cliche_signature;
            state.game_dice = character.cliches.iter().map(|cliche| cliche.dice).collect();
        }
    }
    window.set_game_has_result(false);
    window.set_selected_game_cliche(-1);
    refresh_game_cliches(window, state);
    window.set_screen(Screen::Tools);
}

fn adjust_game_cliche(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    index: i32,
    increase: bool,
) {
    let Ok(index) = usize::try_from(index) else {
        set_error(window, "El índice del cliché no es válido.");
        return;
    };
    {
        let mut app_state = state.borrow_mut();
        let Some(current_dice) = app_state.game_dice.get_mut(index) else {
            set_error(window, "No se encontró el cliché seleccionado.");
            return;
        };
        let next_dice = adjust_scene_dice(*current_dice, if increase { 1 } else { -1 });
        if next_dice == *current_dice {
            set_error(
                window,
                if increase {
                    "No se pueden agregar más dados a este cliché."
                } else {
                    "El cliché ya tiene cero dados."
                },
            );
            return;
        };
        *current_dice = next_dice;
    }
    window.set_error_message("".into());
    window.set_game_has_result(false);
    refresh_game_cliches(window, state);
}

fn roll_selected_cliche(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let Ok(index) = usize::try_from(window.get_selected_game_cliche()) else {
        set_error(window, "Elegí un cliché para la tirada.");
        return;
    };
    let current_dice = {
        let state = state.borrow();
        state.game_dice.get(index).copied()
    };
    let Some(current_dice) = current_dice else {
        set_error(window, "No se encontró el cliché seleccionado.");
        return;
    };
    if current_dice == 0 {
        set_error(window, "El cliché seleccionado tiene cero dados.");
        return;
    }
    match roll_d6(u32::from(current_dice)) {
        Ok(dice) => {
            window.set_error_message("".into());
            show_roll_outcome(window, dice);
        }
        Err(error) => set_error(window, &error.to_string()),
    }
}

fn selected_character(state: &Rc<std::cell::RefCell<AppState>>) -> Option<Character> {
    let state = state.borrow();
    state
        .selected_id
        .and_then(|id| state.characters.iter().find(|character| character.id == id))
        .cloned()
}

fn refresh_game_cliches(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let game_items = {
        let state = state.borrow();
        let character = state
            .selected_id
            .and_then(|id| state.characters.iter().find(|character| character.id == id));
        character.map(|character| {
            character
                .cliches
                .iter()
                .enumerate()
                .map(|(index, cliche)| {
                    let current_dice = state.game_dice.get(index).copied().unwrap_or(cliche.dice);
                    GameClicheItem {
                        name: cliche.name.clone().into(),
                        current_dice: i32::from(current_dice),
                    }
                })
                .collect::<Vec<_>>()
        })
    };
    window.set_game_cliches(ModelRc::new(VecModel::from(game_items.unwrap_or_default())));
}

fn show_roll_outcome(window: &MainWindow, dice: Vec<u8>) {
    let sum = dice.iter().map(|die| u32::from(*die)).sum();
    window.set_game_result_dice(
        dice.iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(", ")
            .into(),
    );
    window.set_game_result_sum(to_slint_int(sum));
    window.set_game_has_result(true);
}

fn open_editor(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    character: Character,
) {
    {
        let mut app_state = state.borrow_mut();
        app_state.draft = Some(character.clone());
        app_state.dirty = false;
    }
    window.set_character_name(character.name.into());
    window.set_character_budget(character.creation_budget.to_string().into());
    window.set_character_tale(character.tale.unwrap_or_default().into());
    window.set_lucky_shots_dice(to_slint_int(character.lucky_shots_dice));
    window.set_screen(Screen::Editor);
    window.set_show_unsaved_confirmation(false);
    set_cliche_model(window, &character.cliches);
    set_hook_model(window, &character.hooks);
    window.set_recovered_draft(false);
    persist_current_draft(window, state);
    refresh_editor_feedback(window, state);
}

fn open_character_view(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>, id: &str) {
    let Some(id) = parse_character_id(window, id) else {
        return;
    };
    let character = state
        .borrow()
        .characters
        .iter()
        .find(|character| character.id == id)
        .cloned();
    let Some(character) = character else {
        set_error(window, "No se encontró la ficha seleccionada.");
        return;
    };

    state.borrow_mut().selected_id = Some(character.id);
    window.set_selected_character_id(character.id.to_string().into());
    window.set_view_lucky_shots_total(to_slint_int(character.lucky_shots_total()));
    window.set_view_name(character.name.into());
    window.set_view_tale(character.tale.as_deref().unwrap_or_default().into());
    window.set_view_lucky_shots_dice(to_slint_int(character.lucky_shots_dice));
    window.set_view_lucky_shots_used(to_slint_int(character.lucky_shots_used));
    set_cliche_model(window, &character.cliches);
    set_hook_model(window, &character.hooks);
    window.set_status_message("".into());
    window.set_screen(Screen::Sheet);
}

fn duplicate_character(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>, id: &str) {
    let Some(id) = parse_character_id(window, id) else {
        return;
    };
    let Some(character) = state
        .borrow()
        .characters
        .iter()
        .find(|character| character.id == id)
        .map(Character::duplicate)
    else {
        set_error(window, "No se encontró la ficha que querías duplicar.");
        return;
    };
    save_character_to_repository(window, state, character);
}

fn delete_character(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let id = window.get_pending_delete_id().to_string();
    let Some(id) = parse_character_id(window, &id) else {
        return;
    };

    let result = Rc::clone(&state.borrow().repository).delete(id);
    if let Err(error) = result {
        set_error(window, &error.to_string());
        return;
    }

    let mut state = state.borrow_mut();
    state.characters.retain(|character| character.id != id);
    if state.selected_id == Some(id) {
        state.selected_id = None;
    }
    state.draft = None;
    state.dirty = false;
    window.set_show_delete_confirmation(false);
    window.set_screen(Screen::List);
    window.set_selected_character_id("".into());
    window.set_pending_delete_id("".into());
    window.set_error_message("".into());
    window.set_recovered_draft(false);
    refresh_character_list(window, &state.characters);
}

fn save_draft(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    if let Err(error) = state.borrow_mut().draft_saver.flush() {
        set_error(window, &error.to_string());
        return;
    }
    update_draft_from_fields(window, state);
    if !update_creation_budget(window, state, window.get_character_budget().as_str()) {
        return;
    }
    let Some(character) = state.borrow().draft.clone() else {
        set_error(window, "No hay una ficha en edición para guardar.");
        return;
    };

    let settings = state.borrow().settings.creation;
    let issues = validate_character(&character, &settings);
    set_validation_model(window, &issues);
    if issues.iter().any(|issue| issue.severity == Severity::Error) {
        return;
    }

    let id = character.id;
    save_character_to_repository(window, state, character);
    refresh_character_list(window, &state.borrow().characters);
    if window.get_error_message().is_empty() {
        state.borrow_mut().draft_saver.cancel();
        let repository = Rc::clone(&state.borrow().repository);
        if let Err(error) = repository.delete_draft(id) {
            set_error(window, &error.to_string());
            return;
        }
        let mut state = state.borrow_mut();
        state.draft = None;
        state.dirty = false;
        window.set_show_unsaved_confirmation(false);
        window.set_screen(Screen::List);
        window.set_recovered_draft(false);
        refresh_character_list(window, &state.characters);
    }
}

fn save_character_to_repository(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    character: Character,
) {
    let result = Rc::clone(&state.borrow().repository).save(&character);
    if let Err(error) = result {
        set_error(window, &error.to_string());
        return;
    }

    let mut state = state.borrow_mut();
    if let Some(existing) = state
        .characters
        .iter_mut()
        .find(|existing| existing.id == character.id)
    {
        *existing = character;
    } else {
        state.characters.push(character);
    }
    state
        .characters
        .sort_by_key(|item| item.name.to_lowercase());
    window.set_error_message("".into());
}

fn persist_current_draft(_window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let draft = state.borrow().draft.clone();
    if let Some(draft) = draft {
        state.borrow_mut().draft_saver.mark_changed(draft);
    } else {
        state.borrow_mut().draft_saver.cancel();
    }
}

fn update_draft_from_fields(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let mut state = state.borrow_mut();
    if let Some(draft) = state.draft.as_mut() {
        draft.name = window.get_character_name().to_string();
        let tale = window.get_character_tale().to_string();
        draft.tale = (!tale.trim().is_empty()).then_some(tale);
        let lucky_shots_dice = window.get_lucky_shots_dice();
        if let Ok(lucky_shots_dice) = u32::try_from(lucky_shots_dice) {
            draft.lucky_shots_dice = lucky_shots_dice;
        } else {
            set_error(window, "La cantidad de dados de Lucky Shots no es válida.");
        }
        state.dirty = true;
    }
}

fn update_creation_budget(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    value: &str,
) -> bool {
    const INVALID_BUDGET_MESSAGE: &str =
        "El presupuesto debe ser un número entero entre 0 y 4294967295.";
    let value = value.trim();
    let budget = if value.is_empty() {
        10
    } else {
        match value.parse::<u32>() {
            Ok(budget) => budget,
            Err(_) => {
                set_error(window, INVALID_BUDGET_MESSAGE);
                return false;
            }
        }
    };

    let mut app_state = state.borrow_mut();
    let Some(draft) = app_state.draft.as_mut() else {
        set_error(window, "No hay una ficha en edición.");
        return false;
    };
    draft.creation_budget = budget;
    app_state.dirty = true;
    if window.get_error_message() == INVALID_BUDGET_MESSAGE {
        window.set_error_message("".into());
    }
    true
}

fn update_cliche(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    index: i32,
    update: impl FnOnce(&mut Cliche),
) {
    let Ok(index) = usize::try_from(index) else {
        set_error(window, "El índice del cliché no es válido.");
        return;
    };
    {
        let mut state = state.borrow_mut();
        let Some(draft) = state.draft.as_mut() else {
            set_error(window, "No hay una ficha en edición.");
            return;
        };
        let Some(cliche) = draft.cliches.get_mut(index) else {
            set_error(window, "No se encontró el cliché que querías modificar.");
            return;
        };
        update(cliche);
        state.dirty = true;
    }
    refresh_editor_feedback(window, state);
    persist_current_draft(window, state);
}

fn move_cliche(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    index: i32,
    offset: i32,
) {
    let Ok(index) = usize::try_from(index) else {
        set_error(window, "El índice del cliché no es válido.");
        return;
    };
    let destination = match offset {
        -1 => index.checked_sub(1),
        1 => index.checked_add(1),
        _ => {
            set_error(window, "El desplazamiento del cliché no es válido.");
            return;
        }
    };
    let Some(destination) = destination else {
        return;
    };
    {
        let mut app_state = state.borrow_mut();
        let Some(draft) = app_state.draft.as_mut() else {
            set_error(window, "No hay una ficha en edición.");
            return;
        };
        if index >= draft.cliches.len() || destination >= draft.cliches.len() {
            return;
        }
        draft.cliches.swap(index, destination);
        app_state.dirty = true;
    }
    refresh_cliche_model(window, state);
    refresh_editor_feedback(window, state);
    persist_current_draft(window, state);
}

fn remove_cliche(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>, index: i32) {
    let Ok(index) = usize::try_from(index) else {
        set_error(window, "El índice del cliché no es válido.");
        return;
    };
    {
        let mut app_state = state.borrow_mut();
        let Some(draft) = app_state.draft.as_mut() else {
            set_error(window, "No hay una ficha en edición.");
            return;
        };
        if index >= draft.cliches.len() {
            set_error(window, "No se encontró el cliché que querías quitar.");
            return;
        }
        draft.cliches.remove(index);
        app_state.dirty = true;
    }
    refresh_cliche_model(window, state);
    refresh_editor_feedback(window, state);
    persist_current_draft(window, state);
}

fn update_hook(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    index: i32,
    value: String,
) {
    let Ok(index) = usize::try_from(index) else {
        set_error(window, "El índice del Hook no es válido.");
        return;
    };
    {
        let mut app_state = state.borrow_mut();
        let Some(draft) = app_state.draft.as_mut() else {
            set_error(window, "No hay una ficha en edición.");
            return;
        };
        let Some(hook) = draft.hooks.get_mut(index) else {
            set_error(window, "No se encontró el Hook que querías modificar.");
            return;
        };
        *hook = value;
        app_state.dirty = true;
    }
    refresh_editor_feedback(window, state);
    persist_current_draft(window, state);
}

fn remove_hook(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>, index: i32) {
    let Ok(index) = usize::try_from(index) else {
        set_error(window, "El índice del Hook no es válido.");
        return;
    };
    {
        let mut app_state = state.borrow_mut();
        let Some(draft) = app_state.draft.as_mut() else {
            set_error(window, "No hay una ficha en edición.");
            return;
        };
        if index >= draft.hooks.len() {
            set_error(window, "No se encontró el Hook que querías quitar.");
            return;
        }
        draft.hooks.remove(index);
        app_state.dirty = true;
    }
    refresh_hook_model(window, state);
    refresh_editor_feedback(window, state);
    persist_current_draft(window, state);
}

fn adjust_lucky_shot_dice(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    increase: bool,
) {
    {
        let mut app_state = state.borrow_mut();
        let Some(draft) = app_state.draft.as_mut() else {
            set_error(window, "No hay una ficha en edición.");
            return;
        };
        if increase {
            let Some(next) = draft.lucky_shots_dice.checked_add(1) else {
                set_error(window, "No se pueden comprar más dados de Lucky Shots.");
                return;
            };
            draft.lucky_shots_dice = next;
        } else {
            draft.lucky_shots_dice = draft.lucky_shots_dice.saturating_sub(1);
        }
        window.set_lucky_shots_dice(to_slint_int(draft.lucky_shots_dice));
        app_state.dirty = true;
    }
    refresh_editor_feedback(window, state);
    persist_current_draft(window, state);
}

fn refresh_editor_feedback(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let character = state.borrow().draft.clone();
    let Some(character) = character else {
        window.set_validation_issues(ModelRc::new(VecModel::from(Vec::<ValidationItem>::new())));
        return;
    };
    let settings = state.borrow().settings.creation;
    let budget = character.budget();
    window.set_budget_spent(to_slint_int(budget.spent));
    window.set_budget_total(to_slint_int(budget.total));
    window.set_budget_exceeded(budget.is_exceeded());
    set_validation_model(window, &validate_character(&character, &settings));
}

fn refresh_cliche_model(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    if let Some(draft) = state.borrow().draft.as_ref() {
        set_cliche_model(window, &draft.cliches);
    }
}

fn refresh_hook_model(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    if let Some(draft) = state.borrow().draft.as_ref() {
        set_hook_model(window, &draft.hooks);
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

    use risus_core::Character;
    use risus_store::{
        AppSettings, CharacterListing, CharacterRepository, CharacterStorage, DraftRepository,
        SettingsRepository, StoreError,
    };

    use super::{
        BackAction, DraftSaver, adjust_scene_dice, back_target, filter_ascii_digits,
        load_initial_state, to_slint_int,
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
