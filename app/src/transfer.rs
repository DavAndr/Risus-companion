use super::*;
pub(crate) fn import_character(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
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
pub(crate) fn read_import_file(path: &Path) -> std::io::Result<Vec<u8>> {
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
    if safe_name.is_empty() {
        "personaje.json".to_string()
    } else {
        format!("{safe_name}.json")
    }
}

#[cfg(target_os = "android")]
pub(crate) fn handle_android_bridge_event(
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
