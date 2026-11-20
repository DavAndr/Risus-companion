use super::*;
pub(crate) fn open_advancement(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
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

pub(crate) fn set_advancement_mode(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    mode: i32,
) {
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

pub(crate) fn toggle_advancement_challenge(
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

pub(crate) fn roll_advancement(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    index: i32,
) {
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

pub(crate) fn save_advanced_character(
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

pub(crate) fn refresh_advancement_models(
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

pub(crate) fn advancement_mode_code(mode: AdvancementMode) -> i32 {
    match mode {
        AdvancementMode::Adventure => 0,
        AdvancementMode::MidSession => 1,
        AdvancementMode::LongHaul => 2,
        AdvancementMode::NewCliche => 3,
    }
}
