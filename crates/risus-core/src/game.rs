use rand::Rng;
use thiserror::Error;

use crate::Cliche;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RollOutcome {
    pub dice: Vec<u8>,
    pub total: u32,
    pub target: u32,
    pub success: bool,
}

#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum GameError {
    #[error("La tirada necesita al menos un dado.")]
    NoDice,
    #[error("El número objetivo debe ser mayor que cero.")]
    InvalidTarget,
    #[error("Cada resultado de dado debe estar entre 1 y 6.")]
    InvalidDie,
}

pub fn roll_d6(dice_count: u16, target: u32) -> Result<RollOutcome, GameError> {
    if dice_count == 0 {
        return Err(GameError::NoDice);
    }
    if target == 0 {
        return Err(GameError::InvalidTarget);
    }

    let mut rng = rand::rng();
    let dice = (0..dice_count)
        .map(|_| rng.random_range(1..=6))
        .collect::<Vec<u8>>();
    evaluate_roll(dice, target)
}

pub fn evaluate_roll(dice: Vec<u8>, target: u32) -> Result<RollOutcome, GameError> {
    if dice.is_empty() {
        return Err(GameError::NoDice);
    }
    if target == 0 {
        return Err(GameError::InvalidTarget);
    }
    if dice.iter().any(|die| !(1..=6).contains(die)) {
        return Err(GameError::InvalidDie);
    }

    let total = dice.iter().map(|die| u32::from(*die)).sum();
    Ok(RollOutcome {
        dice,
        total,
        target,
        success: total >= target,
    })
}

pub fn combat_dice_lost(current_dice: u8, defeated_by_inappropriate_cliche: bool) -> u8 {
    current_dice.saturating_sub(if defeated_by_inappropriate_cliche {
        3
    } else {
        1
    })
}

pub fn pumped_dice_count(current_dice: u8, pump_dice: u8) -> u16 {
    u16::from(current_dice) + u16::from(pump_dice)
}

pub fn pump_dice_lost(pump_dice: u8, cliche: &Cliche) -> u8 {
    cliche.dice_lost_after_pump(pump_dice)
}

#[cfg(test)]
mod tests {
    use crate::Cliche;

    use super::{
        GameError, combat_dice_lost, evaluate_roll, pump_dice_lost, pumped_dice_count, roll_d6,
    };

    #[test]
    fn random_roll_produces_the_requested_number_of_six_sided_dice() {
        let outcome = roll_d6(20, 30).expect("tirada aleatoria válida");

        assert_eq!(outcome.dice.len(), 20);
        assert!(outcome.dice.iter().all(|die| (1..=6).contains(die)));
        assert_eq!(
            outcome.total,
            outcome.dice.iter().map(|die| u32::from(*die)).sum::<u32>()
        );
        assert_eq!(outcome.success, outcome.total >= 30);
    }

    #[test]
    fn random_roll_rejects_zero_dice() {
        assert_eq!(roll_d6(0, 5), Err(GameError::NoDice));
    }

    #[test]
    fn dice_roll_results_sum_and_compare_against_the_target() {
        let success = evaluate_roll(vec![5, 5], 10).expect("tirada válida");
        let failure = evaluate_roll(vec![3, 4], 10).expect("tirada válida");

        assert_eq!(success.total, 10);
        assert!(success.success);
        assert_eq!(failure.total, 7);
        assert!(!failure.success);
    }

    #[test]
    fn roll_evaluation_rejects_empty_dice_and_invalid_faces() {
        assert_eq!(evaluate_roll(Vec::new(), 5), Err(GameError::NoDice));
        assert_eq!(evaluate_roll(vec![1, 7], 5), Err(GameError::InvalidDie));
        assert_eq!(evaluate_roll(vec![1], 0), Err(GameError::InvalidTarget));
    }

    #[test]
    fn an_inappropriate_loss_costs_three_dice_and_never_goes_below_zero() {
        assert_eq!(combat_dice_lost(5, false), 4);
        assert_eq!(combat_dice_lost(5, true), 2);
        assert_eq!(combat_dice_lost(2, true), 0);
    }

    #[test]
    fn pumping_adds_the_roll_dice_and_double_pump_halves_the_cost() {
        let mut cliche = Cliche::new("Hechicero");
        cliche.double_pump = true;
        cliche.dice = 5;

        assert_eq!(pumped_dice_count(5, 6), 11);
        assert_eq!(pump_dice_lost(6, &cliche), 3);
    }
}
