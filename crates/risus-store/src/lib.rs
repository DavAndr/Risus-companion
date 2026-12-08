#![forbid(unsafe_code)]

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use risus_core::{CHARACTER_SCHEMA_VERSION, Character, CharacterId, CreationSettings};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

pub const MAX_IMPORT_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug)]
pub struct CharacterListing {
    pub characters: Vec<Character>,
    pub skipped: Vec<SkippedFile>,
}

#[derive(Debug)]
pub struct SkippedFile {
    pub file_name: String,
    pub error: StoreError,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AppSettings {
    #[serde(default = "default_settings_schema_version")]
    pub schema_version: u32,
    #[serde(flatten)]
    pub creation: CreationSettings,
    #[serde(default = "default_dark_theme")]
    pub dark_theme: bool,
}

fn default_settings_schema_version() -> u32 {
    1
}

fn default_dark_theme() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            creation: CreationSettings::default(),
            dark_theme: default_dark_theme(),
        }
    }
}

impl AppSettings {
    pub fn is_valid(self) -> bool {
        self.creation.is_valid()
    }
}

pub trait CharacterRepository {
    fn list(&self) -> Result<CharacterListing, StoreError>;
    fn get(&self, id: CharacterId) -> Result<Character, StoreError>;
    fn save(&self, character: &Character) -> Result<(), StoreError>;
    fn delete(&self, id: CharacterId) -> Result<(), StoreError>;
    fn export_json(&self, id: CharacterId) -> Result<Vec<u8>, StoreError>;
    fn import_json(&self, contents: &[u8]) -> Result<Character, StoreError>;
}

pub trait DraftRepository {
    fn load_draft(&self) -> Result<Option<Character>, StoreError>;
    fn save_draft(&self, character: &Character) -> Result<(), StoreError>;
    /// Borra el único borrador únicamente si pertenece al identificador indicado.
    fn delete_draft(&self, id: CharacterId) -> Result<bool, StoreError>;
}

pub trait SettingsRepository {
    fn load_settings(&self) -> Result<AppSettings, StoreError>;
    fn save_settings(&self, settings: &AppSettings) -> Result<(), StoreError>;
}

pub trait CharacterStorage: CharacterRepository + DraftRepository + SettingsRepository {}

impl<T: CharacterRepository + DraftRepository + SettingsRepository> CharacterStorage for T {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Durability {
    Full,
    Fast,
}

#[derive(Debug)]
pub struct JsonCharacterRepository {
    app_data_dir: PathBuf,
    characters_dir: PathBuf,
}

impl JsonCharacterRepository {
    pub fn new(app_data_dir: impl Into<PathBuf>) -> Self {
        let app_data_dir = app_data_dir.into();
        Self {
            characters_dir: app_data_dir.join("characters"),
            app_data_dir,
        }
    }

    pub fn characters_dir(&self) -> &Path {
        &self.characters_dir
    }

    fn character_path(&self, id: CharacterId) -> PathBuf {
        self.characters_dir.join(format!("{id}.json"))
    }

    fn draft_path(&self) -> PathBuf {
        self.app_data_dir.join("drafts").join("current.json")
    }

    fn settings_path(&self) -> PathBuf {
        self.app_data_dir.join("settings.json")
    }

    fn read_character(&self, path: &Path) -> Result<Character, StoreError> {
        let contents = fs::read(path).map_err(|source| StoreError::Io {
            operation: "leer",
            path: path.to_path_buf(),
            source,
        })?;
        let value: serde_json::Value =
            serde_json::from_slice(&contents).map_err(|source| StoreError::InvalidJson {
                path: path.to_path_buf(),
                source,
            })?;
        migrate(value, path)
    }

    fn deserialize_import(&self, contents: &[u8]) -> Result<Character, StoreError> {
        if contents.len() > MAX_IMPORT_BYTES {
            return Err(StoreError::ImportedFileTooLarge {
                actual: contents.len(),
                maximum: MAX_IMPORT_BYTES,
            });
        }

        let value: serde_json::Value = serde_json::from_slice(contents)
            .map_err(|source| StoreError::InvalidImportJson { source })?;
        migrate(value, Path::new("importación JSON")).map_err(|error| match error {
            StoreError::InvalidJson { source, .. } => StoreError::InvalidImportJson { source },
            error => error,
        })
    }
}

fn migrate(value: serde_json::Value, path: &Path) -> Result<Character, StoreError> {
    let mut value = value;
    let actual = match value.get("schema_version") {
        None => 1,
        Some(version) => match version.as_u64() {
            Some(version) if version <= u32::MAX as u64 => version as u32,
            _ => u32::MAX,
        },
    };
    if actual == 0 || actual > CHARACTER_SCHEMA_VERSION {
        return Err(StoreError::UnsupportedSchemaVersion {
            path: path.to_path_buf(),
            actual,
            supported: CHARACTER_SCHEMA_VERSION,
        });
    }

    if actual == 1 {
        let object = value
            .as_object_mut()
            .ok_or_else(|| StoreError::InvalidJson {
                path: path.to_path_buf(),
                source: serde_json::from_slice::<Character>(b"[]").unwrap_err(),
            })?;
        object
            .entry("advancement_history".to_string())
            .or_insert_with(|| serde_json::json!([]));
        object
            .entry("creation_budget".to_string())
            .or_insert_with(|| serde_json::json!(10));
        if object
            .get("creation_budget")
            .is_some_and(|budget| budget.is_null())
        {
            object.insert("creation_budget".to_string(), serde_json::json!(10));
        }
        object.insert(
            "schema_version".to_string(),
            serde_json::json!(CHARACTER_SCHEMA_VERSION),
        );
    }

    let mut character: Character =
        serde_json::from_value(value).map_err(|source| StoreError::InvalidJson {
            path: path.to_path_buf(),
            source,
        })?;
    character.normalize();
    Ok(character)
}

impl DraftRepository for JsonCharacterRepository {
    fn load_draft(&self) -> Result<Option<Character>, StoreError> {
        let path = self.draft_path();
        match self.read_character(&path) {
            Ok(character) => Ok(Some(character)),
            Err(StoreError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    fn save_draft(&self, character: &Character) -> Result<(), StoreError> {
        if character.schema_version != CHARACTER_SCHEMA_VERSION {
            return Err(StoreError::UnsupportedSchemaVersion {
                path: self.draft_path(),
                actual: character.schema_version,
                supported: CHARACTER_SCHEMA_VERSION,
            });
        }

        let path = self.draft_path();
        let parent = path.parent().ok_or_else(|| StoreError::Io {
            operation: "determinar la carpeta del borrador",
            path: path.clone(),
            source: io::Error::other("La ruta no tiene una carpeta superior"),
        })?;
        fs::create_dir_all(parent).map_err(|source| StoreError::Io {
            operation: "crear",
            path: parent.to_path_buf(),
            source,
        })?;
        let mut character = character.clone();
        character.normalize();
        let contents =
            serde_json::to_vec_pretty(&character).map_err(|source| StoreError::Serialization {
                path: path.clone(),
                source,
            })?;
        write_atomic(&path, &contents, Durability::Fast)
    }

    fn delete_draft(&self, id: CharacterId) -> Result<bool, StoreError> {
        let Some(draft) = self.load_draft()? else {
            return Ok(false);
        };
        if draft.id != id {
            return Ok(false);
        }

        let path = self.draft_path();
        fs::remove_file(&path)
            .map(|()| true)
            .map_err(|source| StoreError::Io {
                operation: "eliminar",
                path,
                source,
            })
    }
}

impl SettingsRepository for JsonCharacterRepository {
    fn load_settings(&self) -> Result<AppSettings, StoreError> {
        let path = self.settings_path();
        let contents = match fs::read(&path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(AppSettings::default());
            }
            Err(source) => {
                return Err(StoreError::Io {
                    operation: "leer",
                    path,
                    source,
                });
            }
        };
        let settings: AppSettings =
            serde_json::from_slice(&contents).map_err(|source| StoreError::InvalidSettings {
                path: path.clone(),
                source,
            })?;
        if settings.schema_version > 1 {
            return Err(StoreError::UnsupportedSettingsSchemaVersion {
                path: path.clone(),
                actual: settings.schema_version,
                supported: 1,
            });
        }
        if !settings.is_valid() {
            return Err(StoreError::InvalidSettingsValues {
                path,
                max_cliche_dice: settings.creation.max_cliche_dice,
            });
        }
        Ok(settings)
    }

    fn save_settings(&self, settings: &AppSettings) -> Result<(), StoreError> {
        let path = self.settings_path();
        if settings.schema_version > 1 {
            return Err(StoreError::UnsupportedSettingsSchemaVersion {
                path: path.clone(),
                actual: settings.schema_version,
                supported: 1,
            });
        }
        if !settings.is_valid() {
            return Err(StoreError::InvalidSettingsValues {
                path,
                max_cliche_dice: settings.creation.max_cliche_dice,
            });
        }
        fs::create_dir_all(&self.app_data_dir).map_err(|source| StoreError::Io {
            operation: "crear",
            path: self.app_data_dir.clone(),
            source,
        })?;
        let contents =
            serde_json::to_vec_pretty(settings).map_err(|source| StoreError::Serialization {
                path: path.clone(),
                source,
            })?;
        write_atomic(&path, &contents, Durability::Full)
    }
}

impl CharacterRepository for JsonCharacterRepository {
    fn list(&self) -> Result<CharacterListing, StoreError> {
        let entries = match fs::read_dir(&self.characters_dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(CharacterListing {
                    characters: Vec::new(),
                    skipped: Vec::new(),
                });
            }
            Err(source) => {
                return Err(StoreError::Io {
                    operation: "listar",
                    path: self.characters_dir.clone(),
                    source,
                });
            }
        };

        let mut paths = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|source| StoreError::Io {
                operation: "leer una entrada de",
                path: self.characters_dir.clone(),
                source,
            })?;
            let file_type = entry.file_type().map_err(|source| StoreError::Io {
                operation: "consultar el tipo de",
                path: entry.path(),
                source,
            })?;
            if file_type.is_file()
                && entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "json")
            {
                paths.push(entry.path());
            }
        }
        paths.sort();

        let mut characters = Vec::new();
        let mut skipped = Vec::new();
        for path in paths {
            match self.read_character(&path) {
                Ok(character) => characters.push(character),
                Err(error) => skipped.push(SkippedFile {
                    file_name: path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    error,
                }),
            }
        }
        Ok(CharacterListing {
            characters,
            skipped,
        })
    }

    fn get(&self, id: CharacterId) -> Result<Character, StoreError> {
        let path = self.character_path(id);
        match self.read_character(&path) {
            Err(StoreError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
                Err(StoreError::NotFound { id })
            }
            result => result,
        }
    }

    fn save(&self, character: &Character) -> Result<(), StoreError> {
        if character.schema_version != CHARACTER_SCHEMA_VERSION {
            return Err(StoreError::UnsupportedSchemaVersion {
                path: self.character_path(character.id),
                actual: character.schema_version,
                supported: CHARACTER_SCHEMA_VERSION,
            });
        }

        fs::create_dir_all(&self.characters_dir).map_err(|source| StoreError::Io {
            operation: "crear",
            path: self.characters_dir.clone(),
            source,
        })?;

        let path = self.character_path(character.id);
        let mut character = character.clone();
        character.normalize();
        let contents =
            serde_json::to_vec_pretty(&character).map_err(|source| StoreError::Serialization {
                path: path.clone(),
                source,
            })?;
        write_atomic(&path, &contents, Durability::Full)
    }

    fn delete(&self, id: CharacterId) -> Result<(), StoreError> {
        let path = self.character_path(id);
        fs::remove_file(&path).map_err(|source| {
            if source.kind() == io::ErrorKind::NotFound {
                StoreError::NotFound { id }
            } else {
                StoreError::Io {
                    operation: "eliminar",
                    path,
                    source,
                }
            }
        })
    }

    fn export_json(&self, id: CharacterId) -> Result<Vec<u8>, StoreError> {
        let character = self.get(id)?;
        serde_json::to_vec_pretty(&character).map_err(|source| StoreError::Serialization {
            path: self.character_path(id),
            source,
        })
    }

    fn import_json(&self, contents: &[u8]) -> Result<Character, StoreError> {
        let mut character = self.deserialize_import(contents)?;
        if self.get(character.id).is_ok() {
            character.id = CharacterId::new();
            while self.get(character.id).is_ok() {
                character.id = CharacterId::new();
            }
        }
        self.save(&character)?;
        Ok(character)
    }
}

fn write_atomic(path: &Path, contents: &[u8], durability: Durability) -> Result<(), StoreError> {
    let temp_path = path.with_extension(format!("{}.tmp", Uuid::new_v4()));

    let write_result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;
        file.write_all(contents)?;
        if durability == Durability::Full {
            file.sync_all()?;
        }
        drop(file);
        fs::rename(&temp_path, path)?;
        Ok::<(), io::Error>(())
    })();

    match write_result {
        Ok(()) => Ok(()),
        Err(source) => {
            let cleanup_error = match fs::remove_file(&temp_path) {
                Ok(()) => String::new(),
                Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
                Err(error) => {
                    format!("; también falló la limpieza del temporal: {error}")
                }
            };
            Err(StoreError::AtomicWrite {
                path: path.to_path_buf(),
                source,
                cleanup_error,
            })
        }
    }
}

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("No se pudo {operation} {path}: {source}")]
    Io {
        operation: &'static str,
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("El archivo {path} no contiene un JSON de personaje válido: {source}")]
    InvalidJson {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("El archivo importado no contiene un JSON de personaje válido: {source}")]
    InvalidImportJson {
        #[source]
        source: serde_json::Error,
    },
    #[error("El archivo de configuración {path} no contiene un JSON válido: {source}")]
    InvalidSettings {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("La configuración {path} tiene un tope por cliché inválido: {max_cliche_dice}")]
    InvalidSettingsValues { path: PathBuf, max_cliche_dice: u8 },
    #[error("No se pudo serializar el personaje para {path}: {source}")]
    Serialization {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("No se pudo escribir atómicamente {path}: {source}{cleanup_error}")]
    AtomicWrite {
        path: PathBuf,
        #[source]
        source: io::Error,
        cleanup_error: String,
    },
    #[error(
        "El archivo {path} usa la versión de esquema {actual}; la versión compatible es {supported}"
    )]
    UnsupportedSchemaVersion {
        path: PathBuf,
        actual: u32,
        supported: u32,
    },
    #[error("No existe la ficha con identificador {id}")]
    NotFound { id: CharacterId },
    #[error("El archivo importado ocupa {actual} bytes; el máximo permitido es {maximum} bytes")]
    ImportedFileTooLarge { actual: usize, maximum: usize },
    #[error(
        "El archivo de configuración {path} usa la versión de esquema {actual}; la compatible es {supported}"
    )]
    UnsupportedSettingsSchemaVersion {
        path: PathBuf,
        actual: u32,
        supported: u32,
    },
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use risus_core::{CHARACTER_SCHEMA_VERSION, Character, CharacterId, CreationSettings};
    use tempfile::tempdir;

    use super::{
        AppSettings, CharacterRepository, DraftRepository, JsonCharacterRepository,
        SettingsRepository, StoreError,
    };

    #[test]
    fn settings_default_and_round_trip() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());

        assert_eq!(
            repository.load_settings().expect("ajustes predeterminados"),
            AppSettings::default()
        );
        let settings = AppSettings {
            schema_version: 1,
            creation: CreationSettings {
                base_creation_dice: 12,
                max_cliche_dice: 5,
                max_hooks: 4,
                gm_mode: true,
            },
            dark_theme: false,
        };
        repository
            .save_settings(&settings)
            .expect("guardar configuración");

        assert_eq!(
            repository.load_settings().expect("leer configuración"),
            settings
        );
    }

    #[test]
    fn reports_invalid_settings_instead_of_silently_using_defaults() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        fs::write(directory.path().join("settings.json"), "no es JSON")
            .expect("escribir configuración inválida");

        assert!(matches!(
            repository.load_settings(),
            Err(StoreError::InvalidSettings { .. })
        ));
    }

    #[test]
    fn rejects_settings_with_an_invalid_cliche_limit() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        let settings = AppSettings {
            schema_version: 1,
            creation: CreationSettings {
                max_cliche_dice: 0,
                ..CreationSettings::default()
            },
            ..AppSettings::default()
        };

        assert!(matches!(
            repository.save_settings(&settings),
            Err(StoreError::InvalidSettingsValues { .. })
        ));
        fs::write(
            directory.path().join("settings.json"),
            r#"{"base_creation_dice":10,"max_cliche_dice":0,"max_hooks":2,"gm_mode":false,"dark_theme":true}"#,
        )
        .expect("escribir tope inválido");
        assert!(matches!(
            repository.load_settings(),
            Err(StoreError::InvalidSettingsValues { .. })
        ));
    }

    #[test]
    fn saves_loads_lists_and_deletes_characters() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        let character = Character::new("Grolfnar Vainsson", 10);

        repository.save(&character).expect("guardar personaje");
        assert_eq!(repository.get(character.id).expect("leer"), character);
        assert_eq!(
            repository.list().expect("listar").characters,
            vec![character.clone()]
        );

        repository.delete(character.id).expect("eliminar");
        assert!(
            repository
                .list()
                .expect("listar vacío")
                .characters
                .is_empty()
        );
        assert!(matches!(
            repository.get(character.id),
            Err(StoreError::NotFound { .. })
        ));
    }

    #[test]
    fn replaces_an_existing_character_atomically() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        let mut character = Character::new("Antes", 10);
        repository.save(&character).expect("guardar inicial");
        character.name = "Después".to_string();

        repository.save(&character).expect("reemplazar");

        assert_eq!(
            repository.get(character.id).expect("leer reemplazo").name,
            "Después"
        );
        assert_eq!(
            fs::read_dir(repository.characters_dir())
                .expect("directorio")
                .count(),
            1
        );
    }

    #[test]
    fn skips_corrupt_and_unknown_schema_characters() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        fs::create_dir_all(repository.characters_dir()).expect("crear directorio");
        fs::write(
            repository.characters_dir().join("broken.json"),
            "esto no es JSON",
        )
        .expect("escribir archivo inválido");

        let mut unknown = Character::new("Desconocido", 10);
        unknown.schema_version = CHARACTER_SCHEMA_VERSION + 1;
        fs::write(
            repository.characters_dir().join("unknown.json"),
            serde_json::to_vec(&unknown).expect("serializar versión desconocida"),
        )
        .expect("escribir versión desconocida");

        let valid = Character::new("Válido", 10);
        repository.save(&valid).expect("guardar válido");
        fs::write(repository.characters_dir().join("ignored.txt"), "texto")
            .expect("escribir archivo ignorado");

        let listing = repository.list().expect("listar tolerante");
        assert_eq!(listing.characters, vec![valid]);
        assert_eq!(listing.skipped.len(), 2);
        assert!(
            listing
                .skipped
                .iter()
                .any(|file| matches!(file.error, StoreError::InvalidJson { .. }))
        );
        assert!(
            listing
                .skipped
                .iter()
                .any(|file| matches!(file.error, StoreError::UnsupportedSchemaVersion { .. }))
        );
    }

    #[test]
    fn rejects_unknown_schema_versions() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        let mut character = Character::new("Viajerx", 10);
        character.schema_version = CHARACTER_SCHEMA_VERSION + 1;
        fs::create_dir_all(repository.characters_dir()).expect("crear directorio");
        let path = repository
            .characters_dir()
            .join(format!("{}.json", character.id));
        fs::write(
            &path,
            serde_json::to_vec(&character).expect("serializar JSON de prueba"),
        )
        .expect("escribir versión desconocida");

        assert!(matches!(
            repository.get(character.id),
            Err(StoreError::UnsupportedSchemaVersion { .. })
        ));
    }

    #[test]
    fn importing_a_version_one_character_migrates_it_and_initializes_history() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        let json = br#"{"id":"00000000-0000-0000-0000-000000000001","schema_version":1,"name":"Aventurero","cliches":[],"hooks":[],"tale":null,"lucky_shots_dice":0,"lucky_shots_used":0}"#;

        let character = repository.import_json(json).expect("importación válida");

        assert_eq!(character.schema_version, CHARACTER_SCHEMA_VERSION);
        assert!(character.advancement_history.is_empty());
        assert_eq!(character.creation_budget, 10);
    }

    #[test]
    fn import_collision_assigns_a_new_id() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        let mut character = Character::new("Original", 10);
        repository.save(&character).expect("guardar original");

        character.name = "Importada".to_string();
        let contents = serde_json::to_vec(&character).expect("serializar ficha");
        let imported = repository
            .import_json(&contents)
            .expect("importar con colisión");

        assert_ne!(imported.id, character.id);
        assert_eq!(
            repository.get(imported.id).expect("leer importada").name,
            "Importada"
        );
    }

    #[test]
    fn character_json_export_and_import_round_trip() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        let mut character = Character::new("Aventurero", 10);
        character
            .advancement_history
            .push(risus_core::AdvancementRecord {
                adventure: "La torre".to_string(),
                cliche_name: "Vikingo".to_string(),
                previous_dice: 3,
                new_dice: 4,
                results: vec![2, 4, 6],
                mode: risus_core::AdvancementMode::Adventure,
            });
        repository.save(&character).expect("guardar personaje");

        let exported = repository
            .export_json(character.id)
            .expect("exportar personaje");
        let imported = repository
            .import_json(&exported)
            .expect("importar personaje");
        assert_ne!(imported.id, character.id);
        assert_eq!(imported.name, character.name);
        assert_eq!(imported.advancement_history, character.advancement_history);
    }

    #[test]
    fn ignores_non_json_files() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        fs::create_dir_all(repository.characters_dir()).expect("crear directorio");
        fs::write(
            Path::new(repository.characters_dir()).join("pending.tmp"),
            "temporal",
        )
        .expect("escribir temporal");

        assert!(repository.list().expect("listar").characters.is_empty());
    }

    #[test]
    fn deleting_a_missing_id_returns_a_specific_error() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());

        assert!(matches!(
            repository.delete(CharacterId::new()),
            Err(StoreError::NotFound { .. })
        ));
    }

    #[test]
    fn saves_recovers_and_discards_an_unsaved_draft() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        let character = Character::new("Borrador", 10);

        repository.save_draft(&character).expect("guardar borrador");
        assert_eq!(
            repository.load_draft().expect("recuperar"),
            Some(character.clone())
        );
        assert!(
            !repository
                .delete_draft(CharacterId::new())
                .expect("no borrar otro borrador")
        );
        assert!(
            repository
                .delete_draft(character.id)
                .expect("descartar borrador")
        );
        assert_eq!(repository.load_draft().expect("sin borrador"), None);
    }
}
