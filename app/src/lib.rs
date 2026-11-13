slint::include_modules!();

pub fn run() -> Result<(), slint::PlatformError> {
    MainWindow::new()?.run()
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: slint::android::AndroidApp) {
    if let Err(error) = slint::android::init(app) {
        eprintln!("No se pudo inicializar el backend Android de Slint: {error}");
        return;
    }

    if let Err(error) = run() {
        eprintln!("No se pudo ejecutar Risus Companion: {error}");
    }
}
