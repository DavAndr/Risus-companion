use std::{fs, path::Path};

use risus_core::{CHARACTER_SCHEMA_VERSION, Character, CharacterId};
use risus_store::{CharacterRepository, JsonCharacterRepository, SettingsRepository, StoreError};

fn fixture(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .expect("fixture presente")
}

#[test]
fn loads_v1_and_v2_with_compatible_defaults() {
    let directory = tempfile::tempdir().expect("directorio temporal");
    let repository = JsonCharacterRepository::new(directory.path());

    let v1: Character = serde_json::from_slice(&fixture("character_v1.json")).expect("v1 válida");
    let v1 = repository
        .import_json(&serde_json::to_vec(&v1).expect("serializar v1"))
        .expect("cargar v1");
    assert_eq!(v1.schema_version, CHARACTER_SCHEMA_VERSION);
    assert_eq!(v1.creation_budget, 10);
    assert!(v1.advancement_history.is_empty());

    let v2 = repository
        .import_json(&fixture("character_v2.json"))
        .expect("cargar v2");
    assert_eq!(
        v2.id,
        CharacterId::parse("00000000-0000-0000-0000-000000000002").expect("UUID")
    );
    assert_eq!(v2.name, "Maga");
    assert_eq!(v2.creation_budget, 12);
    assert_eq!(v2.advancement_history.len(), 1);

    let null_budget = repository
        .import_json(&fixture("character_v2_null_budget.json"))
        .expect("cargar presupuesto null");
    assert_eq!(null_budget.creation_budget, 10);
}

#[test]
fn serializes_v2_as_the_fixture_value() {
    let character: Character =
        serde_json::from_slice(&fixture("character_v2.json")).expect("v2 válida");
    let serialized = serde_json::to_value(character).expect("serializar personaje");
    let fixture_value: serde_json::Value =
        serde_json::from_slice(&fixture("character_v2.json")).expect("JSON de fixture");

    assert_eq!(serialized, fixture_value);
}

#[test]
fn settings_round_trip_preserves_flat_keys() {
    let directory = tempfile::tempdir().expect("directorio temporal");
    let repository = JsonCharacterRepository::new(directory.path());
    fs::write(
        directory.path().join("settings.json"),
        fixture("settings.json"),
    )
    .expect("copiar ajustes");

    let settings = repository.load_settings().expect("cargar ajustes");
    assert_eq!(settings.creation.base_creation_dice, 12);
    assert_eq!(settings.creation.max_cliche_dice, 5);
    assert_eq!(settings.creation.max_hooks, 4);
    assert!(settings.creation.gm_mode);
    assert!(!settings.dark_theme);

    repository
        .save_settings(&settings)
        .expect("reescribir ajustes");
    let mut before: serde_json::Value =
        serde_json::from_slice(&fixture("settings.json")).expect("fixture válido");
    before
        .as_object_mut()
        .expect("objeto de ajustes")
        .insert("schema_version".to_string(), serde_json::json!(1));
    let after: serde_json::Value = serde_json::from_slice(
        &fs::read(directory.path().join("settings.json")).expect("leer ajustes"),
    )
    .expect("ajustes válidos");
    assert_eq!(after, before);
}

#[test]
fn unknown_schema_version_is_rejected() {
    let directory = tempfile::tempdir().expect("directorio temporal");
    let repository = JsonCharacterRepository::new(directory.path());
    let mut value: serde_json::Value =
        serde_json::from_slice(&fixture("character_v2.json")).expect("v2 válida");
    value["schema_version"] = serde_json::Value::from(CHARACTER_SCHEMA_VERSION + 1);

    assert!(matches!(
        repository.import_json(&serde_json::to_vec(&value).expect("serializar")),
        Err(StoreError::UnsupportedSchemaVersion { .. })
    ));
}

#[test]
fn import_rejects_files_larger_than_five_mebibytes() {
    let directory = tempfile::tempdir().expect("directorio temporal");
    let repository = JsonCharacterRepository::new(directory.path());
    let contents = vec![b' '; 5 * 1024 * 1024 + 1];

    assert!(matches!(
        repository.import_json(&contents),
        Err(StoreError::ImportedFileTooLarge { .. })
    ));
}
