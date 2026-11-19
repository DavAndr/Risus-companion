use rand::Rng;
use thiserror::Error;

#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum GameError {
    #[error("La tirada necesita al menos un dado.")]
    NoDice,
}

pub fn roll_d6(dice_count: u16) -> Result<Vec<u8>, GameError> {
    if dice_count == 0 {
        return Err(GameError::NoDice);
    }

    let mut rng = rand::rng();
    Ok((0..dice_count).map(|_| rng.random_range(1..=6)).collect())
}

#[cfg(test)]
mod tests {
    use super::{GameError, roll_d6};

    #[test]
    fn random_roll_produces_the_requested_number_of_six_sided_dice() {
        let dice = roll_d6(20).expect("tirada aleatoria válida");

        assert_eq!(dice.len(), 20);
        assert!(dice.iter().all(|die| (1..=6).contains(die)));
    }

    #[test]
    fn random_roll_rejects_zero_dice() {
        assert_eq!(roll_d6(0), Err(GameError::NoDice));
    }
}
