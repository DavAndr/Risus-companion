use thiserror::Error;

use crate::{AdvancementMode, AdvancementRecord, Character, Cliche};

#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum AdvancementError {
    #[error("No existe el cliché elegido.")]
    ClicheNotFound,
    #[error("El nombre del nuevo cliché no puede quedar vacío.")]
    EmptyNewClicheName,
    #[error("Ya existe un cliché con ese nombre.")]
    DuplicateNewClicheName,
    #[error("La tirada no califica para un avance.")]
    RollDoesNotQualify,
}

pub fn advancement_roll_qualifies(results: &[u8]) -> bool {
    !results.is_empty()
        && results
            .iter()
            .all(|result| (1..=6).contains(result) && result % 2 == 0)
}

pub fn cliche_advances(current_dice: u8, results: &[u8]) -> bool {
    current_dice < 6
        && !results.is_empty()
        && results
            .iter()
            .all(|result| (1..=6).contains(result) && result % 2 == 0)
}

pub fn apply_advancement(
    character: &mut Character,
    challenged_index: usize,
    results: Vec<u8>,
    mode: AdvancementMode,
    adventure: impl Into<String>,
    new_cliche_name: Option<&str>,
) -> Result<AdvancementRecord, AdvancementError> {
    let challenged = character
        .cliches
        .get(challenged_index)
        .ok_or(AdvancementError::ClicheNotFound)?;
    if results.len() != usize::from(challenged.dice) || !advancement_roll_qualifies(&results) {
        return Err(AdvancementError::RollDoesNotQualify);
    }

    let (cliche_name, previous_dice, new_dice) = if mode == AdvancementMode::NewCliche {
        let name = new_cliche_name
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .ok_or(AdvancementError::EmptyNewClicheName)?;
        if character
            .cliches
            .iter()
            .any(|cliche| cliche.name.trim().eq_ignore_ascii_case(name))
        {
            return Err(AdvancementError::DuplicateNewClicheName);
        }
        let mut cliche = Cliche::new(name);
        cliche.dice = 1;
        character.cliches.push(cliche);
        (name.to_owned(), 0, 1)
    } else {
        if challenged.dice >= 6 {
            return Err(AdvancementError::RollDoesNotQualify);
        }
        let cliche = character
            .cliches
            .get_mut(challenged_index)
            .ok_or(AdvancementError::ClicheNotFound)?;
        let previous_dice = cliche.dice;
        cliche.dice += 1;
        (cliche.name.clone(), previous_dice, cliche.dice)
    };

    let record = AdvancementRecord {
        adventure: adventure.into().trim().to_owned(),
        cliche_name,
        previous_dice,
        new_dice,
        results,
        mode,
    };
    character.advancement_history.push(record.clone());
    Ok(record)
}

#[cfg(test)]
mod tests {
    use crate::{AdvancementMode, Character, Cliche};

    use super::{AdvancementError, advancement_roll_qualifies, apply_advancement, cliche_advances};

    #[test]
    fn cliche_advances_requires_valid_even_results_and_stays_below_six() {
        assert!(cliche_advances(3, &[2, 4, 6]));
        assert!(!cliche_advances(3, &[2, 3, 6]));
        assert!(!cliche_advances(3, &[0, 4]));
        assert!(!cliche_advances(3, &[]));
        assert!(!cliche_advances(6, &[2, 2]));
    }

    #[test]
    fn only_a_nonempty_list_of_even_d6_results_qualifies() {
        assert!(advancement_roll_qualifies(&[2, 4, 6]));
        assert!(!advancement_roll_qualifies(&[]));
        assert!(!advancement_roll_qualifies(&[2, 3]));
        assert!(!advancement_roll_qualifies(&[2, 8]));
    }

    #[test]
    fn successful_advancement_updates_cliche_and_saves_history() {
        let mut character = Character::new("Aventurero", 10);
        let mut cliche = Cliche::new("Vikingo");
        cliche.dice = 5;
        character.cliches.push(cliche);

        let record = apply_advancement(
            &mut character,
            0,
            vec![2, 4, 6, 2, 4],
            AdvancementMode::Adventure,
            "La torre",
            None,
        )
        .expect("avance exitoso");

        assert_eq!(character.cliches[0].dice, 6);
        assert_eq!(record.previous_dice, 5);
        assert_eq!(record.new_dice, 6);
        assert_eq!(character.advancement_history, vec![record]);
    }

    #[test]
    fn advancement_never_exceeds_six_dice() {
        let mut character = Character::new("Aventurero", 10);
        let mut cliche = Cliche::new("Vikingo");
        cliche.dice = 6;
        character.cliches.push(cliche);

        assert_eq!(
            apply_advancement(
                &mut character,
                0,
                vec![2, 4, 6, 2, 4, 6],
                AdvancementMode::Adventure,
                "",
                None,
            ),
            Err(AdvancementError::RollDoesNotQualify)
        );
        assert_eq!(character.cliches[0].dice, 6);
        assert!(character.advancement_history.is_empty());
    }

    #[test]
    fn a_success_can_put_the_gained_die_into_a_new_cliche() {
        let mut character = Character::new("Aventurero", 10);
        let mut cliche = Cliche::new("Vikingo");
        cliche.dice = 6;
        character.cliches.push(cliche);

        apply_advancement(
            &mut character,
            0,
            vec![2, 4, 6, 2, 4, 6],
            AdvancementMode::NewCliche,
            "La torre",
            Some("Cartógrafo"),
        )
        .expect("crear cliché nuevo");

        assert_eq!(character.cliches[0].dice, 6);
        assert_eq!(character.cliches[1].name, "Cartógrafo");
        assert_eq!(character.cliches[1].dice, 1);
        assert_eq!(
            character.advancement_history[0].mode,
            AdvancementMode::NewCliche
        );
    }

    #[test]
    fn new_cliche_name_is_required_and_must_be_unique() {
        let mut character = Character::new("Aventurero", 10);
        character.cliches.push(Cliche::new("Vikingo"));
        assert_eq!(
            apply_advancement(
                &mut character,
                0,
                vec![2],
                AdvancementMode::NewCliche,
                "",
                Some(" "),
            ),
            Err(AdvancementError::EmptyNewClicheName)
        );
        assert_eq!(
            apply_advancement(
                &mut character,
                0,
                vec![2],
                AdvancementMode::NewCliche,
                "",
                Some("vikingo"),
            ),
            Err(AdvancementError::DuplicateNewClicheName)
        );
    }

    #[test]
    fn failed_roll_does_not_change_character_or_history() {
        let mut character = Character::new("Aventurero", 10);
        character.cliches.push(Cliche::new("Vikingo"));
        assert_eq!(
            apply_advancement(
                &mut character,
                0,
                vec![2, 3],
                AdvancementMode::MidSession,
                "",
                None,
            ),
            Err(AdvancementError::RollDoesNotQualify)
        );
        assert_eq!(character.cliches[0].dice, 1);
        assert!(character.advancement_history.is_empty());
    }

    #[test]
    fn advancing_the_second_duplicate_name_changes_only_that_index() {
        let mut character = Character::new("Aventurero", 10);
        let mut first = Cliche::new("Gemelo");
        first.dice = 2;
        let mut second = Cliche::new("Gemelo");
        second.dice = 3;
        character.cliches.push(first);
        character.cliches.push(second);

        apply_advancement(
            &mut character,
            1,
            vec![2, 4, 6],
            AdvancementMode::Adventure,
            "La expedición",
            None,
        )
        .expect("avance por índice");

        assert_eq!(character.cliches[0].dice, 2);
        assert_eq!(character.cliches[1].dice, 4);
        assert_eq!(
            apply_advancement(
                &mut character,
                99,
                vec![2],
                AdvancementMode::Adventure,
                "",
                None,
            ),
            Err(AdvancementError::ClicheNotFound)
        );
    }

    #[test]
    fn advancement_requires_one_result_per_permanent_die() {
        let mut character = Character::new("Aventurero", 10);
        let mut cliche = Cliche::new("Vikingo");
        cliche.dice = 3;
        character.cliches.push(cliche);

        assert_eq!(
            apply_advancement(
                &mut character,
                0,
                vec![2, 4],
                AdvancementMode::Adventure,
                "",
                None,
            ),
            Err(AdvancementError::RollDoesNotQualify)
        );
        assert_eq!(character.cliches[0].dice, 3);
        assert!(character.advancement_history.is_empty());
    }
}
