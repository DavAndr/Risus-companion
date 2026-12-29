use super::*;
use crate::messages::UiMessage;

pub(crate) fn import_character(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    if state.borrow().io_pending {
        set_error(window, "Ya hay una operación de archivos en curso.");
        return;
    }

    state.borrow_mut().io_pending = true;
    let weak = window.as_weak();
    let app_state = Rc::clone(state);
    let picker = Rc::clone(&state.borrow().picker);
    picker.pick_import(Box::new(move |result| {
        if let Some(window) = weak.upgrade() {
            app_state.borrow_mut().io_pending = false;
            match result {
                Ok(file) => import_character_json(&window, &app_state, &file.contents),
                Err(crate::platform::PlatformError::Cancelled) => {}
                Err(crate::platform::PlatformError::Failure(error)) => set_error(&window, &error),
            }
        }
    }));
}

pub(crate) fn import_character_json(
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
    let character = match state.borrow_mut().library.import(contents) {
        Ok(character) => character,
        Err(error) => {
            set_error(window, &error.to_string());
            return;
        }
    };
    window.set_error_message("".into());
    window.set_status_message(UiMessage::imported(&character.name).into());
    refresh_character_list(window, state.borrow().library.all());
}

pub(crate) fn export_character(
    window: &MainWindow,
    state: &Rc<std::cell::RefCell<AppState>>,
    share: bool,
) {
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
    let contents = match state.borrow().repository.export_json(character.id) {
        Ok(contents) => contents,
        Err(error) => {
            set_error(window, &error.to_string());
            return;
        }
    };
    let filename = export_filename(&character.name);
    state.borrow_mut().io_pending = true;
    let weak = window.as_weak();
    let app_state = Rc::clone(state);
    let on_done = Box::new(move |result: Result<(), crate::platform::PlatformError>| {
        app_state.borrow_mut().io_pending = false;
        if let Some(window) = weak.upgrade() {
            match result {
                Ok(()) => {
                    window.set_error_message("".into());
                    window.set_status_message(if share {
                        "Guardé el JSON. En escritorio, compartilo desde el explorador de archivos."
                            .into()
                    } else {
                        "Se exportó el JSON correctamente.".into()
                    });
                }
                Err(crate::platform::PlatformError::Cancelled) => {}
                Err(crate::platform::PlatformError::Failure(error)) => set_error(&window, &error),
            }
        }
    });
    invoke_export_picker(state, share, &filename, contents, on_done);
}

pub(crate) fn invoke_export_picker(
    state: &Rc<std::cell::RefCell<AppState>>,
    share: bool,
    filename: &str,
    contents: Vec<u8>,
    on_done: Box<dyn FnOnce(Result<(), crate::platform::PlatformError>)>,
) {
    let picker = Rc::clone(&state.borrow().picker);
    if share {
        picker.share(filename, contents, on_done);
    } else {
        picker.save_export(filename, contents, on_done);
    }
}

pub(crate) fn export_filename(character_name: &str) -> String {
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
    UiMessage::filename(&safe_name)
}
