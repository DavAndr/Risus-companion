#![forbid(unsafe_code)]

mod advancement;
mod character;
mod game;
mod settings;
mod validation;

pub use advancement::{AdvancementError, advancement_roll_qualifies, apply_advancement};
pub use character::{
    AdvancementMode, AdvancementRecord, CHARACTER_SCHEMA_VERSION, Character, CharacterId, Cliche,
    CreationSettings, RuleBudget,
};
pub use game::{GameError, MAX_SCENE_DICE, MIN_SCENE_DICE, adjust_scene_dice, roll_d6};
pub use settings::AppSettings;
pub use validation::{Severity, ValidationCode, ValidationIssue, validate_character};

pub fn cliche_advances(current_dice: u8, results: &[u8]) -> bool {
    current_dice < 6
        && !results.is_empty()
        && results
            .iter()
            .all(|result| (1..=6).contains(result) && result % 2 == 0)
}

#[cfg(test)]
mod tests {
    use super::cliche_advances;

    #[test]
    fn advancement_requires_every_result_to_be_a_valid_even_die() {
        assert!(cliche_advances(3, &[2, 4, 6]));
        assert!(!cliche_advances(3, &[2, 3, 6]));
        assert!(!cliche_advances(3, &[0, 4]));
        assert!(!cliche_advances(3, &[]));
    }

    #[test]
    fn advancement_never_exceeds_six_dice() {
        assert!(!cliche_advances(6, &[2, 2]));
    }
}
