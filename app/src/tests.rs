use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use slint::Model;

use risus_core::{AdvancementMode, Character, Cliche, apply_advancement};
use risus_store::{
    AppSettings, CharacterListing, CharacterRepository, CharacterStorage, DraftRepository,
    SettingsRepository, StoreError,
};

use super::{
    BackAction, CharacterLibrary, DraftSaver, EditorSession, adjust_scene_dice, back_target,
    filter_ascii_digits, invoke_export_picker, load_initial_state, open_editor, save_draft,
    sync_model, to_slint_int,
};
use crate::platform::{FilePicker, PickedFile, PlatformError};

struct FakeStorage {
    draft_error: bool,
    draft_save_error: Rc<Cell<bool>>,
    settings_error: bool,
    save_count: Rc<RefCell<usize>>,
}

struct CancelPicker;

impl FilePicker for CancelPicker {
    fn pick_import(&self, on_done: Box<dyn FnOnce(Result<PickedFile, PlatformError>)>) {
        on_done(Err(PlatformError::Cancelled));
    }

    fn save_export(
        &self,
        _suggested_name: &str,
        _contents: Vec<u8>,
        _on_done: Box<dyn FnOnce(Result<(), PlatformError>)>,
    ) {
        panic!("save_export no debería llamarse");
    }

    fn share(
        &self,
        _suggested_name: &str,
        _contents: Vec<u8>,
        _on_done: Box<dyn FnOnce(Result<(), PlatformError>)>,
    ) {
        panic!("share no debería llamarse");
    }
}

struct SynchronousPicker;

impl FilePicker for SynchronousPicker {
    fn pick_import(&self, on_done: Box<dyn FnOnce(Result<PickedFile, PlatformError>)>) {
        on_done(Err(PlatformError::Cancelled));
    }

    fn save_export(
        &self,
        _suggested_name: &str,
        _contents: Vec<u8>,
        on_done: Box<dyn FnOnce(Result<(), PlatformError>)>,
    ) {
        on_done(Ok(()));
    }

    fn share(
        &self,
        _suggested_name: &str,
        _contents: Vec<u8>,
        on_done: Box<dyn FnOnce(Result<(), PlatformError>)>,
    ) {
        on_done(Ok(()));
    }
}

impl CharacterRepository for FakeStorage {
    fn list(&self) -> Result<CharacterListing, StoreError> {
        Ok(CharacterListing {
            characters: Vec::new(),
            skipped: Vec::new(),
        })
    }
    fn get(&self, _id: risus_core::CharacterId) -> Result<Character, StoreError> {
        Err(StoreError::NotFound { id: _id })
    }
    fn save(&self, _character: &Character) -> Result<(), StoreError> {
        Ok(())
    }
    fn delete(&self, _id: risus_core::CharacterId) -> Result<(), StoreError> {
        Ok(())
    }
    fn export_json(&self, _id: risus_core::CharacterId) -> Result<Vec<u8>, StoreError> {
        Ok(Vec::new())
    }
    fn import_json(&self, _contents: &[u8]) -> Result<Character, StoreError> {
        Ok(Character::new("Importada", 10))
    }
}

impl DraftRepository for FakeStorage {
    fn load_draft(&self) -> Result<Option<Character>, StoreError> {
        if self.draft_error {
            Err(StoreError::Io {
                operation: "leer",
                path: "draft.json".into(),
                source: std::io::Error::other("borrador corrupto"),
            })
        } else {
            Ok(None)
        }
    }
    fn save_draft(&self, _character: &Character) -> Result<(), StoreError> {
        *self.save_count.borrow_mut() += 1;
        if self.draft_save_error.get() {
            Err(StoreError::Io {
                operation: "guardar",
                path: "draft.json".into(),
                source: std::io::Error::other("fallo de prueba"),
            })
        } else {
            Ok(())
        }
    }
    fn delete_draft(&self, _id: risus_core::CharacterId) -> Result<bool, StoreError> {
        Ok(false)
    }
}

impl SettingsRepository for FakeStorage {
    fn load_settings(&self) -> Result<AppSettings, StoreError> {
        if self.settings_error {
            Err(StoreError::Io {
                operation: "leer",
                path: "settings.json".into(),
                source: std::io::Error::other("ajustes corruptos"),
            })
        } else {
            Ok(AppSettings::default())
        }
    }
    fn save_settings(&self, _settings: &AppSettings) -> Result<(), StoreError> {
        Ok(())
    }
}

#[test]
fn budget_values_saturate_at_the_ui_integer_limit() {
    assert_eq!(to_slint_int(i32::MAX as u32), i32::MAX);
    assert_eq!(to_slint_int(u32::MAX), i32::MAX);
}

#[test]
fn creation_budget_input_keeps_only_ascii_digits() {
    assert_eq!(filter_ascii_digits("12 dados 3"), "123");
    assert_eq!(filter_ascii_digits("4.5"), "45");
    assert_eq!(filter_ascii_digits(""), "");
}

#[test]
fn back_navigation_matches_the_screen_table() {
    assert_eq!(back_target(super::Screen::List, false), BackAction::Exit);
    assert_eq!(
        back_target(super::Screen::Editor, false),
        BackAction::GoTo(super::Screen::List)
    );
    assert_eq!(
        back_target(super::Screen::Editor, true),
        BackAction::ConfirmDiscard
    );
    assert_eq!(
        back_target(super::Screen::Sheet, false),
        BackAction::GoTo(super::Screen::List)
    );
    assert_eq!(
        back_target(super::Screen::About, false),
        BackAction::GoTo(super::Screen::List)
    );
    assert_eq!(
        back_target(super::Screen::Settings, false),
        BackAction::GoTo(super::Screen::List)
    );
    assert_eq!(
        back_target(super::Screen::Tools, false),
        BackAction::GoTo(super::Screen::Sheet)
    );
    assert_eq!(
        back_target(super::Screen::Advancement, false),
        BackAction::GoTo(super::Screen::Sheet)
    );
}

#[test]
fn game_dice_adjust_by_exactly_one_and_stay_within_bounds() {
    assert_eq!(adjust_scene_dice(3, 1), 4);
    assert_eq!(adjust_scene_dice(3, -1), 2);
    assert_eq!(adjust_scene_dice(0, -1), 0);
    assert_eq!(adjust_scene_dice(u8::MAX, 1), u8::MAX);
}

#[test]
fn initial_state_uses_default_settings_when_settings_are_corrupt() {
    let storage: Rc<dyn CharacterStorage> = Rc::new(FakeStorage {
        draft_error: false,
        draft_save_error: Rc::new(Cell::new(false)),
        settings_error: true,
        save_count: Rc::new(RefCell::new(0)),
    });
    let (state, warnings) = load_initial_state(storage);
    assert_eq!(state.settings, AppSettings::default());
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("configuración"))
    );
}

#[test]
fn draft_saver_batches_changes_and_cancel_discards_pending_save() {
    let count = Rc::new(RefCell::new(0));
    let storage: Rc<dyn CharacterStorage> = Rc::new(FakeStorage {
        draft_error: false,
        draft_save_error: Rc::new(Cell::new(false)),
        settings_error: false,
        save_count: Rc::clone(&count),
    });
    let mut saver = DraftSaver::new(storage);
    for _ in 0..5 {
        saver.mark_changed(Character::new("Borrador", 10));
    }
    assert_eq!(*count.borrow(), 0);
    saver.flush().expect("flush de borrador");
    assert_eq!(*count.borrow(), 1);

    saver.mark_changed(Character::new("Cancelado", 10));
    saver.cancel();
    saver.flush().expect("flush cancelado");
    assert_eq!(*count.borrow(), 1);
}

#[test]
fn failed_draft_flush_preserves_pending_save_for_retry() {
    let count = Rc::new(RefCell::new(0));
    let draft_save_error = Rc::new(Cell::new(true));
    let storage: Rc<dyn CharacterStorage> = Rc::new(FakeStorage {
        draft_error: false,
        draft_save_error: Rc::clone(&draft_save_error),
        settings_error: false,
        save_count: Rc::clone(&count),
    });
    let mut saver = DraftSaver::new(storage);
    saver.mark_changed(Character::new("Borrador", 10));

    assert!(saver.flush().is_err());
    assert!(saver.pending.is_some());

    draft_save_error.set(false);
    saver.flush().expect("retry de borrador");
    assert!(saver.pending.is_none());
}

#[test]
fn synchronous_export_callback_can_mutate_app_state() {
    let storage: Rc<dyn CharacterStorage> = Rc::new(FakeStorage {
        draft_error: false,
        draft_save_error: Rc::new(Cell::new(false)),
        settings_error: false,
        save_count: Rc::new(RefCell::new(0)),
    });
    let (initial_state, _) = load_initial_state(storage);
    let state = Rc::new(RefCell::new(initial_state));
    state.borrow_mut().picker = Rc::new(SynchronousPicker);
    state.borrow_mut().io_pending = true;

    let callback_state = Rc::clone(&state);
    invoke_export_picker(
        &state,
        false,
        "Ficha.json",
        Vec::new(),
        Box::new(move |_| {
            callback_state.borrow_mut().io_pending = false;
        }),
    );

    assert!(!state.borrow().io_pending);
}

#[test]
fn draft_timer_reports_failure_once_and_recovers() {
    let count = Rc::new(RefCell::new(0));
    let draft_save_error = Rc::new(Cell::new(true));
    let storage: Rc<dyn CharacterStorage> = Rc::new(FakeStorage {
        draft_error: false,
        draft_save_error: Rc::clone(&draft_save_error),
        settings_error: false,
        save_count: Rc::clone(&count),
    });
    let errors = Rc::new(Cell::new(0));
    let successes = Rc::new(Cell::new(0));
    let character = Character::new("Borrador", 10);

    let error_count = Rc::clone(&errors);
    let success_count = Rc::clone(&successes);
    DraftSaver::save_and_report(&storage, &character, &|result| match result {
        Ok(()) => success_count.set(success_count.get() + 1),
        Err(_) => error_count.set(error_count.get() + 1),
    });
    assert_eq!(errors.get(), 1);
    assert_eq!(successes.get(), 0);

    draft_save_error.set(false);
    let error_count = Rc::clone(&errors);
    let success_count = Rc::clone(&successes);
    DraftSaver::save_and_report(&storage, &character, &|result| match result {
        Ok(()) => success_count.set(success_count.get() + 1),
        Err(_) => error_count.set(error_count.get() + 1),
    });
    assert_eq!(errors.get(), 1);
    assert_eq!(successes.get(), 1);
}

#[test]
fn editor_save_path_saves_name_only_edit_of_advanced_character() {
    let count = Rc::new(RefCell::new(0));
    let storage: Rc<dyn CharacterStorage> = Rc::new(FakeStorage {
        draft_error: false,
        draft_save_error: Rc::new(Cell::new(false)),
        settings_error: false,
        save_count: Rc::clone(&count),
    });
    let (mut initial_state, _) = load_initial_state(storage);
    initial_state.picker = Rc::new(CancelPicker);
    let state = Rc::new(RefCell::new(initial_state));
    let window = super::MainWindow::new().expect("crear ventana");

    let mut character = Character::new("Aventurero", 10);
    character.cliches = [("Vikingo", 4), ("Apostador", 3), ("Mujeriego", 3)]
        .into_iter()
        .map(|(name, dice)| Cliche {
            name: name.to_string(),
            dice,
            double_pump: false,
            tools: String::new(),
        })
        .collect();
    apply_advancement(
        &mut character,
        0,
        vec![2, 2, 2, 2],
        AdvancementMode::Adventure,
        "Primera aventura",
        None,
    )
    .expect("avance");

    open_editor(&window, &state, character);
    window.set_character_name("Renombrado".into());
    save_draft(&window, &state);

    assert_eq!(state.borrow().library.all().len(), 1);
    assert_eq!(state.borrow().library.all()[0].name, "Renombrado");

    super::import_character(&window, &state);

    assert!(!state.borrow().io_pending);
}

#[test]
fn editor_session_detects_edit_revert_and_save_baseline() {
    let original = Character::new("Aventurero", 10);
    let mut session = EditorSession {
        draft: original.clone(),
        baseline: original,
    };
    assert!(!session.is_dirty());
    session.draft.name = "Modificada".to_string();
    assert!(session.is_dirty());
    session.draft.name = "Aventurero".to_string();
    assert!(!session.is_dirty());
    session.baseline = session.draft.clone();
    assert!(!session.is_dirty());
}

#[test]
fn sync_model_updates_equal_and_different_lengths() {
    let model = slint::VecModel::from(vec![1_i32, 2_i32]);
    sync_model(&model, vec![1, 3]);
    assert_eq!(model.row_data(1), Some(3));
    sync_model(&model, vec![1, 3, 4]);
    assert_eq!(model.row_count(), 3);
    sync_model(&model, vec![1]);
    assert_eq!(model.row_count(), 1);
}

#[test]
fn character_library_updates_cache_only_after_successful_save() {
    let storage: Rc<dyn CharacterStorage> = Rc::new(FakeStorage {
        draft_error: false,
        draft_save_error: Rc::new(Cell::new(false)),
        settings_error: false,
        save_count: Rc::new(RefCell::new(0)),
    });
    let mut library = CharacterLibrary::new(Rc::clone(&storage), Vec::new());
    let character = Character::new("Guardada", 10);
    library.save(character.clone()).expect("guardar biblioteca");
    assert_eq!(library.all(), &[character]);
}

#[test]
fn initial_state_drops_corrupt_draft_with_warning() {
    let storage: Rc<dyn CharacterStorage> = Rc::new(FakeStorage {
        draft_error: true,
        draft_save_error: Rc::new(Cell::new(false)),
        settings_error: false,
        save_count: Rc::new(RefCell::new(0)),
    });
    let (state, warnings) = load_initial_state(storage);
    assert!(state.draft.is_none());
    assert!(warnings.iter().any(|warning| warning.contains("borrador")));
}
