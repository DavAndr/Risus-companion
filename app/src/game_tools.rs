use super::*;
pub(crate) fn open_game_tools(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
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

pub(crate) fn adjust_game_cliche(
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

pub(crate) fn roll_selected_cliche(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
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

pub(crate) fn selected_character(state: &Rc<std::cell::RefCell<AppState>>) -> Option<Character> {
    let state = state.borrow();
    state
        .selected_id
        .and_then(|id| state.characters.iter().find(|character| character.id == id))
        .cloned()
}

pub(crate) fn refresh_game_cliches(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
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

pub(crate) fn show_roll_outcome(window: &MainWindow, dice: Vec<u8>) {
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
