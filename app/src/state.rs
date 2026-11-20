#![allow(dead_code)]
use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EditorSession {
    pub(crate) draft: Character,
    pub(crate) baseline: Character,
}

impl EditorSession {
    pub(crate) fn is_dirty(&self) -> bool {
        self.draft != self.baseline
    }
}

#[derive(Clone, Debug)]
pub(crate) struct GameSession;

#[derive(Clone, Debug)]
pub(crate) struct AdvancementSession;

pub(crate) struct AppState {
    pub(crate) repository: Rc<dyn CharacterStorage>,
    pub(crate) draft_saver: DraftSaver,
    #[cfg(target_os = "android")]
    pub(crate) app_data_dir: PathBuf,
    pub(crate) characters: Vec<Character>,
    pub(crate) library: CharacterLibrary,
    pub(crate) selected_id: Option<CharacterId>,
    pub(crate) draft: Option<Character>,
    pub(crate) editor: Option<EditorSession>,
    pub(crate) game: Option<GameSession>,
    pub(crate) advancement: Option<AdvancementSession>,
    pub(crate) dirty: bool,
    pub(crate) settings: AppSettings,
    pub(crate) game_character_id: Option<CharacterId>,
    pub(crate) game_cliche_signature: Vec<(String, u8)>,
    pub(crate) game_dice: Vec<u8>,
    pub(crate) io_pending: bool,
    #[cfg(target_os = "android")]
    pub(crate) pending_export_path: Option<PathBuf>,
    pub(crate) advancement_challenged: Vec<bool>,
    pub(crate) advancement_results: Vec<String>,
    pub(crate) advancement_mode: AdvancementMode,
}

pub(crate) fn load_initial_state(storage: Rc<dyn CharacterStorage>) -> (AppState, Vec<String>) {
    let mut warnings = Vec::new();

    let listing = match storage.list() {
        Ok(listing) => listing,
        Err(error) => {
            warnings.push(format!("No se pudieron listar las fichas: {error}"));
            risus_store::CharacterListing {
                characters: Vec::new(),
                skipped: Vec::new(),
            }
        }
    };
    if !listing.skipped.is_empty() {
        warnings.push(format!(
            "Se omitieron {} archivos que no se pudieron leer.",
            listing.skipped.len()
        ));
    }

    let draft = match storage.load_draft() {
        Ok(draft) => draft,
        Err(error) => {
            warnings.push(format!("No se pudo cargar el borrador: {error}"));
            None
        }
    };
    let settings = match storage.load_settings() {
        Ok(settings) => settings,
        Err(error) => {
            warnings.push(format!("No se pudo cargar la configuración: {error}"));
            AppSettings::default()
        }
    };

    let draft_saver = DraftSaver::new(Rc::clone(&storage));
    let library = CharacterLibrary::new(Rc::clone(&storage), listing.characters.clone());
    let state = AppState {
        repository: storage,
        draft_saver,
        #[cfg(target_os = "android")]
        app_data_dir: PathBuf::new(),
        library,
        characters: listing.characters,
        selected_id: None,
        editor: draft.clone().map(|character| EditorSession {
            baseline: character.clone(),
            draft: character,
        }),
        game: None,
        advancement: None,
        draft: draft.clone(),
        dirty: draft.is_some(),
        settings,
        game_character_id: None,
        game_cliche_signature: Vec::new(),
        game_dice: Vec::new(),
        io_pending: false,
        #[cfg(target_os = "android")]
        pending_export_path: None,
        advancement_challenged: Vec::new(),
        advancement_results: Vec::new(),
        advancement_mode: AdvancementMode::Adventure,
    };
    (state, warnings)
}
