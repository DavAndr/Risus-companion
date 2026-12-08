use super::*;
use crate::messages::UiMessage;

pub(crate) fn refresh_character_list(window: &MainWindow, characters: &[Character]) {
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
    let model = window.get_characters();
    if let Some(existing) = model.as_any().downcast_ref::<VecModel<CharacterCard>>() {
        sync_model(existing, cards);
    }
}

pub(crate) fn set_cliche_model(window: &MainWindow, cliches: &[Cliche]) {
    let items = cliches
        .iter()
        .map(|cliche| ClicheItem {
            name: cliche.name.clone().into(),
            dice: i32::from(cliche.dice),
            double_pump: cliche.double_pump,
            tools: cliche.tools.clone().into(),
        })
        .collect::<Vec<_>>();
    let model = window.get_cliches();
    if let Some(existing) = model.as_any().downcast_ref::<VecModel<ClicheItem>>() {
        sync_model(existing, items);
    }
}

pub(crate) fn set_hook_model(window: &MainWindow, hooks: &[String]) {
    let items = hooks
        .iter()
        .map(|hook| HookItem {
            value: hook.clone().into(),
        })
        .collect::<Vec<_>>();
    let model = window.get_hooks();
    if let Some(existing) = model.as_any().downcast_ref::<VecModel<HookItem>>() {
        sync_model(existing, items);
    }
}

pub(crate) fn set_validation_model(window: &MainWindow, issues: &[risus_core::ValidationIssue]) {
    let items = issues
        .iter()
        .map(|issue| ValidationItem {
            code: issue.code.as_str().into(),
            is_error: issue.severity == Severity::Error,
        })
        .collect::<Vec<_>>();
    let model = window.get_validation_issues();
    if let Some(existing) = model.as_any().downcast_ref::<VecModel<ValidationItem>>() {
        sync_model(existing, items);
    }
}

pub(crate) fn parse_character_id(window: &MainWindow, value: &str) -> Option<CharacterId> {
    match CharacterId::parse(value) {
        Ok(id) => Some(id),
        Err(error) => {
            set_error(window, UiMessage::invalid_character_id(&error));
            None
        }
    }
}

pub(crate) fn apply_theme(window: &MainWindow, dark: bool) {
    window.set_dark_theme(dark);
}

pub(crate) fn set_error(window: &MainWindow, message: impl Into<UiMessage>) {
    let message = message.into();
    window.set_error_message(message.text().into());
}

pub(crate) fn sync_model<T: Clone + PartialEq + 'static>(model: &VecModel<T>, desired: Vec<T>) {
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

pub(crate) fn to_slint_int(value: u32) -> i32 {
    value.min(i32::MAX as u32) as i32
}

pub(crate) fn filter_ascii_digits(value: &str) -> String {
    value.chars().filter(char::is_ascii_digit).collect()
}
