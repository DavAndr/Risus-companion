use std::{error::Error, path::Path, rc::Rc};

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
use slint::{Model, VecModel};

#[cfg(target_os = "android")]
mod android_bridge;

slint::include_modules!();

mod advancement;
mod callbacks;
mod character_library;
mod draft_saver;
mod editor;
mod game_tools;
mod messages;
mod navigation;
mod platform;
mod presentation;
mod settings;
mod state;
mod transfer;

use advancement::*;
use callbacks::*;
use character_library::*;
use draft_saver::*;
use editor::*;
use game_tools::*;
use navigation::*;
use presentation::*;
use settings::*;
use state::*;
use transfer::*;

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
    refresh_character_list(&window, state.borrow().library.all());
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

        window.set_recovered_draft(true);
    }

    window.run()?;
    Ok(())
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
        android_bridge::BridgeEvent::Exported(Ok(())) => {
            state.borrow_mut().io_pending = false;
            window.set_status_message("La ficha se exportó correctamente.".into());
        }
        android_bridge::BridgeEvent::Exported(Err(error)) => {
            state.borrow_mut().io_pending = false;
            set_error(window, &error);
        }
        android_bridge::BridgeEvent::ExportCancelled => {
            state.borrow_mut().io_pending = false;
        }
    }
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
mod tests;
