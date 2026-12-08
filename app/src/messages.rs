#![allow(dead_code)]
use risus_core::GameError;
use risus_store::StoreError;

pub(crate) enum UiMessage {
    Error(String),
}

impl From<&str> for UiMessage {
    fn from(message: &str) -> Self {
        Self::Error(message.to_string())
    }
}

impl From<&String> for UiMessage {
    fn from(message: &String) -> Self {
        Self::Error(message.clone())
    }
}

impl From<String> for UiMessage {
    fn from(message: String) -> Self {
        Self::Error(message)
    }
}

impl UiMessage {
    pub(crate) fn list_warning(error: &impl std::fmt::Display) -> String {
        format!("No se pudieron listar las fichas: {error}")
    }
    pub(crate) fn skipped(count: usize) -> String {
        format!("Se omitieron {} archivos que no se pudieron leer.", count)
    }
    pub(crate) fn draft_warning(error: &impl std::fmt::Display) -> String {
        format!("No se pudo cargar el borrador: {error}")
    }
    pub(crate) fn settings_warning(error: &impl std::fmt::Display) -> String {
        format!("No se pudo cargar la configuración: {error}")
    }
    pub(crate) fn advancement_new_cliche(results: &str, name: &str) -> String {
        format!("Resultados: {results}. Se agregó {name} (1).")
    }
    pub(crate) fn advancement_increased(
        results: &str,
        name: &str,
        previous: u8,
        new: u8,
    ) -> String {
        format!("Resultados: {results}. {name} sube de {previous} a {new} dados.")
    }
    pub(crate) fn advancement_failed(results: &str) -> String {
        format!("Resultados: {results}. No avanza.")
    }
    pub(crate) fn invalid_character_id(error: &impl std::fmt::Display) -> String {
        format!("El identificador de ficha no es válido: {error}")
    }
    pub(crate) fn imported(name: &str) -> String {
        format!("Se importó la ficha «{name}» correctamente.")
    }
    pub(crate) fn filename(safe_name: &str) -> String {
        if safe_name.is_empty() {
            "personaje.json".to_string()
        } else {
            format!("{}.json", safe_name)
        }
    }
    pub(crate) fn text(&self) -> String {
        match self {
            Self::Error(message) => message.clone(),
        }
    }
}

impl From<&StoreError> for UiMessage {
    fn from(error: &StoreError) -> Self {
        Self::Error(match error {
            StoreError::NotFound { .. } => "No se encontró la ficha solicitada.".to_string(),
            StoreError::InvalidJson { .. } => "La ficha tiene contenido JSON inválido.".to_string(),
            StoreError::InvalidImportJson { .. } => {
                "El archivo no contiene una ficha válida.".to_string()
            }
            StoreError::UnsupportedSchemaVersion { .. } => {
                "La ficha usa una versión de datos no compatible.".to_string()
            }
            StoreError::ImportedFileTooLarge { .. } => {
                "El archivo supera el límite de importación de 5 MiB.".to_string()
            }
            StoreError::UnsupportedSettingsSchemaVersion { .. } => {
                "La configuración usa una versión no compatible.".to_string()
            }
            _ => "No se pudo completar la operación de archivos.".to_string(),
        })
    }
}

impl From<&GameError> for UiMessage {
    fn from(error: &GameError) -> Self {
        match error {
            GameError::NoDice => Self::Error("La tirada necesita al menos un dado.".to_string()),
        }
    }
}
