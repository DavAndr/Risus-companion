#![forbid(unsafe_code)]

mod advancement;
mod character;
mod game;
mod settings;
mod validation;

pub use advancement::{
    AdvancementError, advancement_roll_qualifies, apply_advancement, cliche_advances,
};
pub use character::{
    AdvancementMode, AdvancementRecord, CHARACTER_SCHEMA_VERSION, Character, CharacterId, Cliche,
    RuleBudget,
};
pub use game::{
    GameError, MAX_SCENE_DICE, MIN_SCENE_DICE, adjust_scene_dice, roll_d6, roll_d6_with,
};
pub use settings::CreationSettings;
pub use validation::{Severity, ValidationCode, ValidationIssue, validate_character};
