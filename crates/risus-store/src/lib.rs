#![forbid(unsafe_code)]

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use risus_core::{CHARACTER_SCHEMA_VERSION, Character, CharacterId};
use thiserror::Error;
use uuid::Uuid;

pub trait CharacterRepository {
    fn list(&self) -> Result<Vec<Character>, StoreError>;
    fn get(&self, id: CharacterId) -> Result<Character, StoreError>;
    fn save(&self, character: &Character) -> Result<(), StoreError>;
    fn delete(&self, id: CharacterId) -> Result<(), StoreError>;
}

pub trait DraftRepository {
    fn load_draft(&self) -> Result<Option<Character>, StoreError>;
    fn save_draft(&self, character: &Character) -> Result<(), StoreError>;
    fn delete_draft(&self, id: CharacterId) -> Result<bool, StoreError>;
}

pub trait CharacterStorage: CharacterRepository + DraftRepository {}

impl<T: CharacterRepository + DraftRepository> CharacterStorage for T {}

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

    fn read_character(&self, path: &Path) -> Result<Character, StoreError> {
        let contents = fs::read(path).map_err(|source| StoreError::Io {
            operation: "leer",
            path: path.to_path_buf(),
            source,
        })?;
        let character: Character =
            serde_json::from_slice(&contents).map_err(|source| StoreError::InvalidJson {
                path: path.to_path_buf(),
                source,
            })?;
        if character.schema_version != CHARACTER_SCHEMA_VERSION {
            return Err(StoreError::UnsupportedSchemaVersion {
                path: path.to_path_buf(),
                actual: character.schema_version,
                supported: CHARACTER_SCHEMA_VERSION,
            });
        }
        Ok(character)
    }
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
        let contents =
            serde_json::to_vec_pretty(character).map_err(|source| StoreError::Serialization {
                path: path.clone(),
                source,
            })?;
        write_atomic(&path, &contents)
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

impl CharacterRepository for JsonCharacterRepository {
    fn list(&self) -> Result<Vec<Character>, StoreError> {
        let entries = match fs::read_dir(&self.characters_dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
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

        paths.iter().map(|path| self.read_character(path)).collect()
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
        let contents =
            serde_json::to_vec_pretty(character).map_err(|source| StoreError::Serialization {
                path: path.clone(),
                source,
            })?;
        write_atomic(&path, &contents)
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
}

fn write_atomic(path: &Path, contents: &[u8]) -> Result<(), StoreError> {
    let temp_path = path.with_extension(format!("{}.tmp", Uuid::new_v4()));

    let write_result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;
        file.write_all(contents)?;
        file.sync_all()?;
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
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use risus_core::{CHARACTER_SCHEMA_VERSION, Character, CharacterId};
    use tempfile::tempdir;

    use super::{CharacterRepository, DraftRepository, JsonCharacterRepository, StoreError};

    #[test]
    fn saves_loads_lists_and_deletes_characters() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        let character = Character::new("Grolfnar Vainsson");

        repository.save(&character).expect("guardar personaje");
        assert_eq!(repository.get(character.id).expect("leer"), character);
        assert_eq!(repository.list().expect("listar"), vec![character.clone()]);

        repository.delete(character.id).expect("eliminar");
        assert!(repository.list().expect("listar vacío").is_empty());
        assert!(matches!(
            repository.get(character.id),
            Err(StoreError::NotFound { .. })
        ));
    }

    #[test]
    fn replaces_an_existing_character_atomically() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        let mut character = Character::new("Antes");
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
    fn reports_corrupt_character_json_instead_of_skipping_it() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        fs::create_dir_all(repository.characters_dir()).expect("crear directorio");
        fs::write(
            repository.characters_dir().join("broken.json"),
            "esto no es JSON",
        )
        .expect("escribir archivo inválido");

        assert!(matches!(
            repository.list(),
            Err(StoreError::InvalidJson { .. })
        ));
    }

    #[test]
    fn rejects_unknown_schema_versions() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        let mut character = Character::new("Viajerx");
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
    fn ignores_non_json_files() {
        let directory = tempdir().expect("directorio temporal");
        let repository = JsonCharacterRepository::new(directory.path());
        fs::create_dir_all(repository.characters_dir()).expect("crear directorio");
        fs::write(
            Path::new(repository.characters_dir()).join("pending.tmp"),
            "temporal",
        )
        .expect("escribir temporal");

        assert!(repository.list().expect("listar").is_empty());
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
        let mut character = Character::new("Borrador");
        character.description = "Texto no guardado".to_string();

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
