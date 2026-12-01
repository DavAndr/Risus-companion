use super::*;

pub(crate) fn connect_callbacks(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    {
        let weak = window.as_weak();
        let state = Rc::clone(state);
        window.global::<ListLogic>().on_search_changed(move |_| {
            if let Some(window) = weak.upgrade() {
                refresh_character_list(&window, state.borrow().library.all());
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
                let character = selected.and_then(|id| state.borrow().library.get(id));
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
                if window.get_screen() == Screen::Editor
                    && state
                        .borrow()
                        .editor
                        .as_ref()
                        .is_some_and(EditorSession::is_dirty)
                {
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
            match back_target(
                window.get_screen(),
                state
                    .borrow()
                    .editor
                    .as_ref()
                    .is_some_and(EditorSession::is_dirty),
            ) {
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
