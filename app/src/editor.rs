use super::*;
pub(crate) fn open_editor(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    character: Character,
) {
    {
        let mut app_state = state.borrow_mut();
        app_state.draft = Some(character.clone());
        app_state.editor = Some(EditorSession {
            draft: character.clone(),
            baseline: character.clone(),
        });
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

pub(crate) fn open_character_view(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    id: &str,
) {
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

pub(crate) fn duplicate_character(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    id: &str,
) {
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

pub(crate) fn delete_character(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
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

pub(crate) fn save_draft(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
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

pub(crate) fn save_character_to_repository(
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

pub(crate) fn persist_current_draft(
    _window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
) {
    let draft = state.borrow().draft.clone();
    if let Some(draft) = draft {
        if let Ok(mut app_state) = state.try_borrow_mut() {
            app_state.dirty = app_state
                .editor
                .as_ref()
                .is_none_or(|session| session.baseline != draft);
            if let Some(session) = app_state.editor.as_mut() {
                session.draft = draft.clone();
            }
            app_state.draft_saver.mark_changed(draft);
        }
    } else {
        state.borrow_mut().draft_saver.cancel();
    }
}

pub(crate) fn update_draft_from_fields(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
) {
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

pub(crate) fn update_creation_budget(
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

pub(crate) fn update_cliche(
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

pub(crate) fn move_cliche(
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

pub(crate) fn remove_cliche(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    index: i32,
) {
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

pub(crate) fn update_hook(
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

pub(crate) fn remove_hook(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    index: i32,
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

pub(crate) fn adjust_lucky_shot_dice(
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

pub(crate) fn refresh_editor_feedback(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
) {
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

pub(crate) fn refresh_cliche_model(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    if let Some(draft) = state.borrow().draft.as_ref() {
        set_cliche_model(window, &draft.cliches);
    }
}

pub(crate) fn refresh_hook_model(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    if let Some(draft) = state.borrow().draft.as_ref() {
        set_hook_model(window, &draft.hooks);
    }
}
