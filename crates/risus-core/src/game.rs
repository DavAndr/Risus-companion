use rand::Rng;

pub const MIN_SCENE_DICE: u8 = 0;
pub const MAX_SCENE_DICE: u8 = u8::MAX;

pub fn adjust_scene_dice(current: u8, delta: i8) -> u8 {
    if delta < 0 {
        current.saturating_sub(delta.unsigned_abs())
    } else {
        current.saturating_add(delta.unsigned_abs())
    }
}
use thiserror::Error;

#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum GameError {
    #[error("La tirada necesita al menos un dado.")]
    NoDice,
}

pub fn roll_d6_with<R: Rng + ?Sized>(rng: &mut R, dice_count: u32) -> Result<Vec<u8>, GameError> {
    if dice_count == 0 {
        return Err(GameError::NoDice);
    }

    Ok((0..dice_count).map(|_| rng.random_range(1..=6)).collect())
}

pub fn roll_d6(dice_count: u32) -> Result<Vec<u8>, GameError> {
    roll_d6_with(&mut rand::rng(), dice_count)
}

#[cfg(test)]
mod tests {
    use rand::{SeedableRng, rngs::StdRng};

    use super::{GameError, adjust_scene_dice, roll_d6, roll_d6_with};

    #[test]
    fn random_roll_produces_the_requested_number_of_six_sided_dice() {
        let dice = roll_d6(20).expect("tirada aleatoria válida");

        assert_eq!(dice.len(), 20);
        assert!(dice.iter().all(|die| (1..=6).contains(die)));
    }

    #[test]
    fn scene_dice_adjustments_saturate_at_both_limits() {
        assert_eq!(adjust_scene_dice(0, -1), 0);
        assert_eq!(adjust_scene_dice(3, -1), 2);
        assert_eq!(adjust_scene_dice(3, 1), 4);
        assert_eq!(adjust_scene_dice(u8::MAX, 1), u8::MAX);
        assert_eq!(adjust_scene_dice(u8::MAX, -1), 254);
    }

    #[test]
    fn injected_rng_is_seeded_reproducible_and_has_correct_length() {
        let mut first = StdRng::seed_from_u64(42);
        let mut second = StdRng::seed_from_u64(42);
        let a = roll_d6_with(&mut first, 12).expect("tirada reproducible");
        let b = roll_d6_with(&mut second, 12).expect("tirada reproducible");
        assert_eq!(a, b);
        assert_eq!(a.len(), 12);
        assert!(a.iter().all(|die| (1..=6).contains(die)));
        assert_eq!(roll_d6_with(&mut first, 0), Err(GameError::NoDice));
    }

    #[test]
    fn random_roll_rejects_zero_dice() {
        assert_eq!(roll_d6(0), Err(GameError::NoDice));
    }
}
