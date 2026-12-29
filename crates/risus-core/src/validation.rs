use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{Character, CreationSettings};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationCode {
    EmptyName,
    NoCliches,
    EmptyClicheName,
    ClicheDiceOutOfRange,
    ClicheAboveCreationLimit,
    EmptyHook,
    TooManyHooks,
    BudgetExceeded,
    UnspentBudget,
    DuplicateCliche,
    LuckyShotsUsageExceeded,
}

impl ValidationCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EmptyName => "empty-name",
            Self::NoCliches => "no-cliches",
            Self::EmptyClicheName => "empty-cliche-name",
            Self::ClicheDiceOutOfRange => "cliche-dice-out-of-range",
            Self::ClicheAboveCreationLimit => "cliche-above-creation-limit",
            Self::EmptyHook => "empty-hook",
            Self::TooManyHooks => "too-many-hooks",
            Self::BudgetExceeded => "budget-exceeded",
            Self::UnspentBudget => "unspent-budget",
            Self::DuplicateCliche => "duplicate-cliche",
            Self::LuckyShotsUsageExceeded => "lucky-shots-usage-exceeded",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ValidationIssue {
    pub severity: Severity,
    pub code: ValidationCode,
}

impl ValidationIssue {
    fn new(severity: Severity, code: ValidationCode, settings: &CreationSettings) -> Self {
        let severity = if settings.gm_mode && severity == Severity::Error {
            Severity::Warning
        } else {
            severity
        };

        Self { severity, code }
    }
}

pub fn validate_character(
    character: &Character,
    settings: &CreationSettings,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let mut report = |severity, code| {
        issues.push(ValidationIssue::new(severity, code, settings));
    };

    if character.name.trim().is_empty() {
        report(Severity::Error, ValidationCode::EmptyName);
    }

    if character.cliches.is_empty() {
        report(Severity::Error, ValidationCode::NoCliches);
    }

    let mut cliche_names = HashSet::new();
    for cliche in &character.cliches {
        if cliche.name.trim().is_empty() {
            report(Severity::Error, ValidationCode::EmptyClicheName);
        } else if !cliche_names.insert(cliche.name.trim().to_lowercase()) {
            report(Severity::Warning, ValidationCode::DuplicateCliche);
        }

        if !(1..=6).contains(&cliche.dice) {
            report(Severity::Error, ValidationCode::ClicheDiceOutOfRange);
        } else if let crate::character::CreationClicheState::Original(creation_dice) =
            character.creation_cliche_state(cliche)
            && creation_dice > settings.max_cliche_dice
        {
            report(Severity::Error, ValidationCode::ClicheAboveCreationLimit);
        }
    }

    let non_empty_hooks = character
        .hooks
        .iter()
        .filter(|hook| !hook.trim().is_empty())
        .count();
    if character.hooks.iter().any(|hook| hook.trim().is_empty()) {
        report(Severity::Warning, ValidationCode::EmptyHook);
    }
    if non_empty_hooks as u32 > settings.max_hooks {
        report(Severity::Error, ValidationCode::TooManyHooks);
    }

    if character.lucky_shots_used > character.lucky_shots_total() {
        report(Severity::Error, ValidationCode::LuckyShotsUsageExceeded);
    }

    let budget = character.creation_rule_budget();
    if budget.is_exceeded() {
        report(Severity::Error, ValidationCode::BudgetExceeded);
    } else if budget.remaining() > 0 {
        report(Severity::Warning, ValidationCode::UnspentBudget);
    }

    issues
}

#[cfg(test)]
mod tests {
    use crate::{
        AdvancementMode, Character, Cliche, CreationSettings, Severity, ValidationCode,
        apply_advancement, validate_character,
    };

    fn grolfnar() -> Character {
        let mut character = Character::new("Grolfnar Vainsson", 10);
        character.cliches = [
            ("Vikingo", 4),
            ("Apostador", 3),
            ("Mujeriego", 2),
            ("Poeta", 1),
        ]
        .into_iter()
        .map(|(name, dice)| Cliche {
            name: name.to_string(),
            dice,
            double_pump: false,
            tools: String::new(),
        })
        .collect();
        character.creation_budget = 10;
        character
    }

    fn has_issue(
        issues: &[crate::ValidationIssue],
        code: ValidationCode,
        severity: Severity,
    ) -> bool {
        issues
            .iter()
            .any(|issue| issue.code == code && issue.severity == severity)
    }

    #[test]
    fn grolfnar_with_ten_dice_is_valid() {
        let issues = validate_character(&grolfnar(), &CreationSettings::default());

        assert!(issues.is_empty());
    }

    #[test]
    fn exceeding_creation_limit_is_an_error_but_a_gm_warning() {
        let mut character = Character::new("Hechicero", 10);
        character.cliches.push(Cliche {
            name: "Hechicero".to_string(),
            dice: 5,
            double_pump: false,
            tools: String::new(),
        });

        let issues = validate_character(&character, &CreationSettings::default());
        assert!(has_issue(
            &issues,
            ValidationCode::ClicheAboveCreationLimit,
            Severity::Error
        ));

        let settings = CreationSettings {
            gm_mode: true,
            ..CreationSettings::default()
        };
        let issues = validate_character(&character, &settings);
        assert!(has_issue(
            &issues,
            ValidationCode::ClicheAboveCreationLimit,
            Severity::Warning
        ));
    }

    #[test]
    fn double_pump_costs_twice_the_dice_budget() {
        let mut character = Character::new("Hechicero", 10);
        character.cliches.push(Cliche {
            name: "Hechicero".to_string(),
            dice: 5,
            double_pump: true,
            tools: String::new(),
        });

        let budget = character.budget();
        assert_eq!(budget.spent, 10);
        assert!(
            validate_character(&character, &CreationSettings::default())
                .iter()
                .any(|issue| issue.code == ValidationCode::ClicheAboveCreationLimit)
        );
    }

    #[test]
    fn invalid_name_and_no_cliches_are_reported() {
        let character = Character::new("  ", 10);
        let issues = validate_character(&character, &CreationSettings::default());

        assert!(has_issue(
            &issues,
            ValidationCode::EmptyName,
            Severity::Error
        ));
        assert!(has_issue(
            &issues,
            ValidationCode::NoCliches,
            Severity::Error
        ));
    }

    #[test]
    fn advanced_characters_reproduce_creation_limit_validation() {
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
        .expect("avance de 4 a 5");
        let issues = validate_character(&character, &CreationSettings::default());
        assert!(!has_issue(
            &issues,
            ValidationCode::ClicheAboveCreationLimit,
            Severity::Error
        ));
        assert!(!has_issue(
            &issues,
            ValidationCode::BudgetExceeded,
            Severity::Error
        ));
        assert_eq!(character.creation_rule_budget().spent, 10);

        let gm_settings = CreationSettings {
            gm_mode: true,
            ..CreationSettings::default()
        };
        let gm_issues = validate_character(&character, &gm_settings);
        assert!(
            !gm_issues
                .iter()
                .any(|issue| issue.code == ValidationCode::ClicheAboveCreationLimit)
        );

        let mut double_pump = Character::new("Doble bomba", 14);
        double_pump.cliches = [
            ("Vikingo", 4, true),
            ("Apostador", 3, false),
            ("Mujeriego", 3, false),
        ]
        .into_iter()
        .map(|(name, dice, double_pump)| Cliche {
            name: name.to_string(),
            dice,
            double_pump,
            tools: String::new(),
        })
        .collect();
        apply_advancement(
            &mut double_pump,
            0,
            vec![2, 2, 2, 2],
            AdvancementMode::Adventure,
            "Doble bomba",
            None,
        )
        .expect("avance de doble bomba");
        assert!(
            !validate_character(&double_pump, &CreationSettings::default())
                .iter()
                .any(|issue| issue.code == ValidationCode::ClicheAboveCreationLimit)
        );

        let mut new_cliche = character.clone();
        apply_advancement(
            &mut new_cliche,
            0,
            vec![2, 2, 2, 2, 2],
            AdvancementMode::NewCliche,
            "Nueva cliche",
            Some("Explorador"),
        )
        .expect("avance con cliché nuevo");
        assert!(
            !validate_character(&new_cliche, &CreationSettings::default())
                .iter()
                .any(|issue| issue.code == ValidationCode::BudgetExceeded)
        );
        assert_eq!(new_cliche.creation_rule_budget().spent, 10);

        let mut repeated = character.clone();
        apply_advancement(
            &mut repeated,
            0,
            vec![2, 2, 2, 2, 2],
            AdvancementMode::Adventure,
            "Segunda aventura",
            None,
        )
        .expect("avance de 5 a 6");
        assert!(
            !validate_character(&repeated, &CreationSettings::default())
                .iter()
                .any(|issue| issue.code == ValidationCode::ClicheAboveCreationLimit)
        );
        assert_eq!(repeated.creation_rule_budget().spent, 10);

        let mut renamed = character.clone();
        renamed.cliches[0].name = "Vikingo renombrado".to_string();
        assert!(
            !validate_character(&renamed, &CreationSettings::default())
                .iter()
                .any(|issue| issue.code == ValidationCode::ClicheAboveCreationLimit)
        );

        let mut removed = character.clone();
        removed.cliches.remove(0);
        assert!(
            !validate_character(&removed, &CreationSettings::default())
                .iter()
                .any(|issue| issue.code == ValidationCode::ClicheAboveCreationLimit)
        );
        assert_eq!(removed.advancement_history[0].cliche_name, "Vikingo");

        let duplicate = character.duplicate();
        assert!(
            !validate_character(&duplicate, &CreationSettings::default())
                .iter()
                .any(|issue| issue.code == ValidationCode::ClicheAboveCreationLimit)
        );
        let round_trip = serde_json::from_slice::<Character>(
            &serde_json::to_vec(&character).expect("serializar personaje avanzado"),
        )
        .expect("deserializar personaje avanzado");
        assert!(
            !validate_character(&round_trip, &CreationSettings::default())
                .iter()
                .any(|issue| issue.code == ValidationCode::ClicheAboveCreationLimit)
        );

        let mut brand_new = Character::new("Nuevo", 10);
        brand_new.cliches.push(Cliche {
            name: "Demasiado".to_string(),
            dice: 5,
            double_pump: false,
            tools: String::new(),
        });
        assert!(has_issue(
            &validate_character(&brand_new, &CreationSettings::default()),
            ValidationCode::ClicheAboveCreationLimit,
            Severity::Error
        ));
    }
}
