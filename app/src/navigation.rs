#![allow(dead_code)]
use super::*;
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BackAction {
    GoTo(Screen),
    ConfirmDiscard,
    Exit,
}

pub(crate) fn back_target(screen: Screen, editor_dirty: bool) -> BackAction {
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
