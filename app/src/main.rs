fn main() {
    if let Err(error) = risus_companion_app::run() {
        eprintln!("No se pudo ejecutar Risus Companion: {error}");
        std::process::exit(1);
    }
}
