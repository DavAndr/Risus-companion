use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{CHARACTER_SCHEMA_VERSION, Character, CreationSettings};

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
    MissingCreationBudget,
    DuplicateCliche,
    LuckyShotsUsageExceeded,
    UnsupportedSchemaVersion,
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
            Self::MissingCreationBudget => "missing-creation-budget",
            Self::DuplicateCliche => "duplicate-cliche",
            Self::LuckyShotsUsageExceeded => "lucky-shots-usage-exceeded",
            Self::UnsupportedSchemaVersion => "unsupported-schema-version",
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

    if character.schema_version != CHARACTER_SCHEMA_VERSION {
        report(Severity::Error, ValidationCode::UnsupportedSchemaVersion);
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
        } else if cliche.dice > settings.max_cliche_dice {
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
    if non_empty_hooks > usize::from(settings.max_hooks) {
        report(Severity::Error, ValidationCode::TooManyHooks);
    }

    if character.lucky_shots_used > character.lucky_shots_total() {
        report(Severity::Error, ValidationCode::LuckyShotsUsageExceeded);
    }

    if character.creation_budget.is_none() {
        report(Severity::Error, ValidationCode::MissingCreationBudget);
    }

    let budget = character.budget();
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
        Character, Cliche, CreationSettings, Severity, ValidationCode, validate_character,
    };

    fn grolfnar() -> Character {
        let mut character = Character::new("Grolfnar Vainsson");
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
        character.creation_budget = Some(10);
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
        let mut character = Character::new("Hechicero");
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
        let mut character = Character::new("Hechicero");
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
        let character = Character::new("  ");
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
    fn missing_creation_budget_is_reported() {
        let character = Character::new("Aventurero");
        let issues = validate_character(&character, &CreationSettings::default());

        assert!(has_issue(
            &issues,
            ValidationCode::MissingCreationBudget,
            Severity::Error
        ));
    }
}
