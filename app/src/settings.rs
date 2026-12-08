use super::*;
pub(crate) fn open_settings(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let settings = state.borrow().settings;
    window.set_error_message("".into());
    window.set_settings_base_dice(settings.creation.base_creation_dice.to_string().into());
    window.set_settings_max_cliche_dice(settings.creation.max_cliche_dice.to_string().into());
    window.set_settings_max_hooks(settings.creation.max_hooks.to_string().into());
    window.set_settings_gm_mode(settings.creation.gm_mode);
    window.set_settings_dark_theme(settings.dark_theme);
    window.set_screen(Screen::Settings);
}

pub(crate) fn save_settings(window: &MainWindow, state: &Rc<std::cell::RefCell<AppState>>) {
    let settings = AppSettings {
        schema_version: 1,
        creation: CreationSettings {
            base_creation_dice: match window.get_settings_base_dice().trim().parse::<u32>() {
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
            max_hooks: match window.get_settings_max_hooks().trim().parse::<u32>() {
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
        },
        dark_theme: window.get_settings_dark_theme(),
    };

    let repository = Rc::clone(&state.borrow().repository);
    if let Err(error) = repository.save_settings(&settings) {
        set_error(window, &error.to_string());
        return;
    }
    state.borrow_mut().settings = settings;
    apply_theme(window, settings.dark_theme);
    window.set_error_message("".into());
    window.set_screen(Screen::List);
}
