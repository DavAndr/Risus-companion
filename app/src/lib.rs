use std::{error::Error, path::Path, rc::Rc};

use directories::ProjectDirs;
use risus_core::{
    AppSettings, Character, CharacterId, Cliche, Severity, combat_dice_lost, pump_dice_lost,
    pumped_dice_count, roll_d6, validate_character,
};
use risus_store::{CharacterStorage, JsonCharacterRepository};
use slint::{ModelRc, VecModel};

slint::include_modules!();

struct AppState {
    repository: Rc<dyn CharacterStorage>,
    characters: Vec<Character>,
    selected_id: Option<CharacterId>,
    draft: Option<Character>,
    dirty: bool,
    settings: AppSettings,
    game_character_id: Option<CharacterId>,
    game_base_dice: Vec<u8>,
    game_dice: Vec<u8>,
    combat_active: bool,
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let project_dirs = ProjectDirs::from("com", "DavAndr", "Risus Companion")
        .ok_or_else(|| std::io::Error::other("No se pudo determinar el directorio de datos"))?;
    run_with_data_dir(project_dirs.data_local_dir())
}

fn run_with_data_dir(data_dir: impl AsRef<Path>) -> Result<(), Box<dyn Error>> {
    let repository: Rc<dyn CharacterStorage> =
        Rc::new(JsonCharacterRepository::new(data_dir.as_ref()));
    let characters = repository.list()?;
    let recovered_draft = repository.load_draft()?;
    let settings = repository.load_settings()?;
    let window = MainWindow::new()?;
    window.set_dark_theme(settings.dark_theme);
    let state = Rc::new(std::cell::RefCell::new(AppState {
        repository,
        characters,
        selected_id: None,
        draft: recovered_draft.clone(),
        dirty: recovered_draft.is_some(),
        settings,
        game_character_id: None,
        game_base_dice: Vec::new(),
        game_dice: Vec::new(),
        combat_active: false,
    }));

    refresh_character_list(&window, &state.borrow().characters);
    connect_callbacks(&window, &state);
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
        window.on_create_character(move || {
            if let Some(window) = weak.upgrade() {
                let mut character = Character::new("");
                character.creation_budget = Some(state.borrow().settings.base_creation_dice);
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
                if window.get_screen() == 1 && state.borrow().dirty {
                    window.set_show_unsaved_confirmation(true);
                } else {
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
                    window.set_screen(0);
                }
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_discard_changes(move || {
            if let Some(window) = weak.upgrade() {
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
                window.set_screen(0);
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
                window.set_screen(0);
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
        window.on_start_combat(move || {
            if let Some(window) = weak.upgrade() {
                start_combat(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_end_combat(move || {
            if let Some(window) = weak.upgrade() {
                end_combat(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_lose_game_cliche(move |index, inappropriate| {
            if let Some(window) = weak.upgrade() {
                lose_game_cliche(&window, &state, index, inappropriate);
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
                let Some(cliche) = selected_character(&state)
                    .and_then(|character| character.cliches.get(index).cloned())
                else {
                    set_error(&window, "No se encontró el cliché elegido.");
                    return;
                };
                window.set_selected_game_cliche(index as i32);
                window.set_selected_game_cliche_name(cliche.display_name().into());
            }
        });
    }

    {
        let weak = window.as_weak();
        window.on_roll_general_dice(move || {
            if let Some(window) = weak.upgrade() {
                roll_general_dice(&window);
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
        window.on_toggle_lucky_shot(move || {
            if let Some(window) = weak.upgrade() {
                window.set_use_lucky_shot(!window.get_use_lucky_shot());
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.on_reset_lucky_shots(move || {
            if let Some(window) = weak.upgrade() {
                reset_lucky_shots(&window, &state);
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
            if window.get_screen() == 5 {
                window.set_screen(2);
                return slint::CloseRequestResponse::KeepWindowShown;
            }
            if window.get_screen() == 4 {
                window.set_screen(0);
                return slint::CloseRequestResponse::KeepWindowShown;
            }
            if window.get_screen() == 1 {
                if state.borrow().dirty {
                    window.set_show_unsaved_confirmation(true);
                } else {
                    if let Some(character) = state.borrow().draft.as_ref()
                        && let Err(error) = state.borrow().repository.delete_draft(character.id)
                    {
                        set_error(&window, &error.to_string());
                        return slint::CloseRequestResponse::KeepWindowShown;
                    }
                    let mut state = state.borrow_mut();
                    state.draft = None;
                    window.set_screen(0);
                }
                return slint::CloseRequestResponse::KeepWindowShown;
            }
            if window.get_screen() != 0 {
                window.set_screen(0);
                return slint::CloseRequestResponse::KeepWindowShown;
            }
            slint::CloseRequestResponse::HideWindow
        });
    }
}

fn open_settings(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let settings = state.borrow().settings;
    window.set_error_message("".into());
    window.set_settings_base_dice(settings.base_creation_dice.to_string().into());
    window.set_settings_max_cliche_dice(settings.max_cliche_dice.to_string().into());
    window.set_settings_max_hooks(settings.max_hooks.to_string().into());
    window.set_settings_gm_mode(settings.gm_mode);
    window.set_settings_dark_theme(settings.dark_theme);
    window.set_screen(4);
}

fn save_settings(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let settings = AppSettings {
        base_creation_dice: match window.get_settings_base_dice().trim().parse::<u16>() {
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
        max_hooks: match window.get_settings_max_hooks().trim().parse::<u16>() {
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
        dark_theme: window.get_settings_dark_theme(),
    };

    let repository = Rc::clone(&state.borrow().repository);
    if let Err(error) = repository.save_settings(&settings) {
        set_error(window, &error.to_string());
        return;
    }
    state.borrow_mut().settings = settings;
    window.set_dark_theme(settings.dark_theme);
    window.set_error_message("".into());
    window.set_screen(0);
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
        let base_dice = character
            .cliches
            .iter()
            .map(|cliche| cliche.dice)
            .collect::<Vec<_>>();
        if state.game_character_id != Some(character.id) || state.game_base_dice != base_dice {
            state.game_character_id = Some(character.id);
            state.game_base_dice = base_dice.clone();
            state.game_dice = base_dice;
            state.combat_active = false;
        }
    }
    window.set_roll_dice_input("1".into());
    window.set_roll_target_input("5".into());
    window.set_pump_dice_input("0".into());
    window.set_use_lucky_shot(false);
    window.set_game_has_result(false);
    window.set_lucky_shots_reset_notice(false);
    window.set_selected_game_cliche(-1);
    window.set_selected_game_cliche_name("".into());
    refresh_game_cliches(window, state);
    window.set_screen(5);
}

fn start_combat(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let character = selected_character(state);
    let Some(character) = character else {
        set_error(window, "No se encontró la ficha seleccionada.");
        return;
    };
    {
        let mut state = state.borrow_mut();
        state.game_base_dice = character.cliches.iter().map(|cliche| cliche.dice).collect();
        state.game_dice = state.game_base_dice.clone();
        state.combat_active = true;
    }
    window.set_game_has_result(false);
    refresh_game_cliches(window, state);
}

fn end_combat(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let Some(character) = selected_character(state) else {
        set_error(window, "No se encontró la ficha seleccionada.");
        return;
    };
    {
        let mut state = state.borrow_mut();
        state.game_base_dice = character.cliches.iter().map(|cliche| cliche.dice).collect();
        state.game_dice = state.game_base_dice.clone();
        state.combat_active = false;
    }
    window.set_game_has_result(false);
    refresh_game_cliches(window, state);
}

fn lose_game_cliche(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    index: i32,
    inappropriate: bool,
) {
    let Ok(index) = usize::try_from(index) else {
        set_error(window, "El índice del cliché no es válido.");
        return;
    };
    {
        let mut app_state = state.borrow_mut();
        if !app_state.combat_active {
            set_error(window, "Primero iniciá el combate.");
            return;
        }
        let Some(current_dice) = app_state.game_dice.get_mut(index) else {
            set_error(window, "No se encontró el cliché de combate.");
            return;
        };
        *current_dice = combat_dice_lost(*current_dice, inappropriate);
    }
    window.set_game_has_result(false);
    refresh_game_cliches(window, state);
}

fn roll_general_dice(window: &MainWindow) {
    let dice_count = match window.get_roll_dice_input().trim().parse::<u16>() {
        Ok(dice_count) if dice_count > 0 => dice_count,
        _ => {
            set_error(window, "Ingresá una cantidad de dados mayor que cero.");
            return;
        }
    };
    let Some(target) = parse_roll_target(window) else {
        return;
    };
    match roll_d6(dice_count, target) {
        Ok(outcome) => show_roll_outcome(
            window,
            outcome.dice,
            outcome.total,
            outcome.target,
            outcome.success,
        ),
        Err(error) => set_error(window, &error.to_string()),
    }
}

fn roll_selected_cliche(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let Some(character) = selected_character(state) else {
        set_error(window, "No se encontró la ficha seleccionada.");
        return;
    };
    let Ok(index) = usize::try_from(window.get_selected_game_cliche()) else {
        set_error(window, "Elegí un cliché para la tirada.");
        return;
    };
    let Some(cliche) = character.cliches.get(index).cloned() else {
        set_error(window, "No se encontró el cliché seleccionado.");
        return;
    };
    let (current_dice, combat_active) = {
        let state = state.borrow();
        (state.game_dice.get(index).copied(), state.combat_active)
    };
    let Some(current_dice) = current_dice else {
        set_error(window, "No se encontró el cliché de combate.");
        return;
    };
    if !combat_active {
        set_error(window, "Primero iniciá el combate.");
        return;
    }
    if current_dice == 0 {
        set_error(
            window,
            "Este cliché llegó a cero dados: el personaje está derrotado.",
        );
        return;
    }
    let pump_dice = match window.get_pump_dice_input().trim().parse::<u8>() {
        Ok(pump_dice) => pump_dice,
        Err(_) => {
            set_error(
                window,
                "El impulso debe ser un número entero entre 0 y 255.",
            );
            return;
        }
    };
    let Some(target) = parse_roll_target(window) else {
        return;
    };
    let use_lucky_shot = window.get_use_lucky_shot();
    if use_lucky_shot && character.lucky_shots_used >= character.lucky_shots_total() {
        set_error(window, "No quedan usos de Lucky Shots disponibles.");
        return;
    }
    let dice_count =
        pumped_dice_count(current_dice, pump_dice).saturating_add(u16::from(use_lucky_shot));
    let outcome = match roll_d6(dice_count, target) {
        Ok(outcome) => outcome,
        Err(error) => {
            set_error(window, &error.to_string());
            return;
        }
    };

    let mut updated_character = character;
    if use_lucky_shot {
        let Some(next_used) = updated_character.lucky_shots_used.checked_add(1) else {
            set_error(window, "No se puede registrar otro uso de Lucky Shots.");
            return;
        };
        updated_character.lucky_shots_used = next_used;
        if !persist_character_update(window, state, updated_character.clone()) {
            return;
        }
        window.set_view_lucky_shots_used(to_slint_int(updated_character.lucky_shots_used));
    }

    let lost = pump_dice_lost(pump_dice, &cliche);
    let remaining = current_dice.saturating_sub(lost);
    if let Some(game_dice) = state.borrow_mut().game_dice.get_mut(index) {
        *game_dice = remaining;
    }
    show_roll_outcome(
        window,
        outcome.dice,
        outcome.total,
        outcome.target,
        outcome.success,
    );
    window.set_game_pump_loss(i32::from(lost));
    window.set_game_remaining_dice(i32::from(remaining));
    window.set_use_lucky_shot(false);
    refresh_game_cliches(window, state);
}

fn reset_lucky_shots(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let Some(mut character) = selected_character(state) else {
        set_error(window, "No se encontró la ficha seleccionada.");
        return;
    };
    character.lucky_shots_used = 0;
    if !persist_character_update(window, state, character) {
        return;
    }
    window.set_view_lucky_shots_used(0);
    window.set_lucky_shots_reset_notice(true);
}

fn selected_character(state: &Rc<std::cell::RefCell<AppState>>) -> Option<Character> {
    let state = state.borrow();
    state
        .selected_id
        .and_then(|id| state.characters.iter().find(|character| character.id == id))
        .cloned()
}

fn parse_roll_target(window: &MainWindow) -> Option<u32> {
    match window.get_roll_target_input().trim().parse::<i32>() {
        Ok(target) if target > 0 => Some(target as u32),
        _ => {
            set_error(
                window,
                "El número objetivo debe estar entre 1 y 2147483647.",
            );
            None
        }
    }
}

fn persist_character_update(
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
    *existing = character;
    window.set_error_message("".into());
    true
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
                        name: cliche.display_name().into(),
                        base_dice: i32::from(cliche.dice),
                        current_dice: i32::from(current_dice),
                        double_pump: cliche.double_pump,
                        defeated: current_dice == 0,
                    }
                })
                .collect::<Vec<_>>()
        })
    };
    window.set_game_cliches(ModelRc::new(VecModel::from(game_items.unwrap_or_default())));
    window.set_combat_active(state.borrow().combat_active);
    window.set_lucky_shots_used(to_slint_int(
        selected_character(state)
            .map(|character| character.lucky_shots_used)
            .unwrap_or_default(),
    ));
    window.set_lucky_shots_total(to_slint_int(
        selected_character(state)
            .map(|character| character.lucky_shots_total())
            .unwrap_or_default(),
    ));
}

fn show_roll_outcome(window: &MainWindow, dice: Vec<u8>, total: u32, target: u32, success: bool) {
    window.set_game_result_dice(
        dice.iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(", ")
            .into(),
    );
    window.set_game_result_total(to_slint_int(total));
    window.set_game_result_target(to_slint_int(target));
    window.set_game_roll_success(success);
    window.set_game_pump_loss(0);
    window.set_game_remaining_dice(-1);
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
    window.set_character_budget(
        character
            .creation_budget
            .map_or_else(String::new, |budget| budget.to_string())
            .into(),
    );
    window.set_character_tale(character.tale.unwrap_or_default().into());
    window.set_lucky_shots_dice(i32::from(character.lucky_shots_dice));
    window.set_screen(1);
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
    window.set_view_lucky_shots_dice(i32::from(character.lucky_shots_dice));
    window.set_view_lucky_shots_used(to_slint_int(character.lucky_shots_used));
    set_cliche_model(window, &character.cliches);
    set_hook_model(window, &character.hooks);
    window.set_screen(2);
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
    window.set_screen(0);
    window.set_selected_character_id("".into());
    window.set_pending_delete_id("".into());
    window.set_error_message("".into());
    window.set_recovered_draft(false);
    refresh_character_list(window, &state.characters);
}

fn save_draft(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    update_draft_from_fields(window, state);
    if !update_creation_budget(window, state, window.get_character_budget().as_str()) {
        return;
    }
    let Some(character) = state.borrow().draft.clone() else {
        set_error(window, "No hay una ficha en edición para guardar.");
        return;
    };

    let settings = state.borrow().settings.creation_rules();
    let issues = validate_character(&character, &settings);
    set_validation_model(window, &issues);
    if issues.iter().any(|issue| issue.severity == Severity::Error) {
        return;
    }

    let id = character.id;
    save_character_to_repository(window, state, character);
    refresh_character_list(window, &state.borrow().characters);
    if window.get_error_message().is_empty() {
        let repository = Rc::clone(&state.borrow().repository);
        if let Err(error) = repository.delete_draft(id) {
            set_error(window, &error.to_string());
            return;
        }
        let mut state = state.borrow_mut();
        state.draft = None;
        state.dirty = false;
        window.set_show_unsaved_confirmation(false);
        window.set_screen(0);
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

fn persist_current_draft(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let (repository, draft) = {
        let state = state.borrow();
        (Rc::clone(&state.repository), state.draft.clone())
    };
    if let Some(draft) = draft
        && let Err(error) = repository.save_draft(&draft)
    {
        set_error(window, &error.to_string());
    }
}

fn update_draft_from_fields(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let mut state = state.borrow_mut();
    if let Some(draft) = state.draft.as_mut() {
        draft.name = window.get_character_name().to_string();
        let tale = window.get_character_tale().to_string();
        draft.tale = (!tale.trim().is_empty()).then_some(tale);
        let lucky_shots_dice = window.get_lucky_shots_dice();
        if let Ok(lucky_shots_dice) = u16::try_from(lucky_shots_dice) {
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
        "El presupuesto debe ser un número entero entre 0 y 65535.";
    let value = value.trim();
    let budget = if value.is_empty() {
        None
    } else {
        match value.parse::<u16>() {
            Ok(budget) => Some(budget),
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
        window.set_lucky_shots_dice(i32::from(draft.lucky_shots_dice));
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
    let settings = state.borrow().settings.creation_rules();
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
    use super::{filter_ascii_digits, to_slint_int};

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
}
