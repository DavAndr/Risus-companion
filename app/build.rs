fn main() {
    if let Err(error) = slint_build::compile("ui/main.slint") {
        eprintln!("No se pudo compilar la interfaz Slint: {error}");
        std::process::exit(1);
    }
}
