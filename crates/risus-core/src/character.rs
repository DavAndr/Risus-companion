use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

pub const CHARACTER_SCHEMA_VERSION: u32 = 2;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct CharacterId(Uuid);

impl CharacterId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub fn parse(value: &str) -> Result<Self, uuid::Error> {
        Uuid::parse_str(value).map(Self)
    }

    pub fn as_uuid(self) -> Uuid {
        self.0
    }
}

impl Default for CharacterId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for CharacterId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Cliche {
    pub name: String,
    pub dice: u8,
    pub double_pump: bool,
    pub tools: String,
}

impl Cliche {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            dice: 1,
            double_pump: false,
            tools: String::new(),
        }
    }

    pub fn creation_cost(&self) -> u32 {
        u32::from(self.dice) * if self.double_pump { 2 } else { 1 }
    }

    pub fn display_name(&self) -> String {
        let rank = if self.double_pump {
            format!("[{}]", self.dice)
        } else {
            format!("({})", self.dice)
        };
        format!("{} {}", self.name.trim(), rank)
    }

    // Probado pero todavía no usado por ningún flujo de aplicación.
    pub fn dice_lost_after_pump(&self, pump_dice: u8) -> u8 {
        if self.double_pump {
            pump_dice / 2 + pump_dice % 2
        } else {
            pump_dice
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Character {
    pub id: CharacterId,
    pub schema_version: u32,
    pub name: String,
    #[serde(
        default = "legacy_creation_budget",
        deserialize_with = "deserialize_creation_budget"
    )]
    pub creation_budget: u32,
    pub cliches: Vec<Cliche>,
    pub hooks: Vec<String>,
    pub tale: Option<String>,
    pub lucky_shots_dice: u32,
    pub lucky_shots_used: u32,
    #[serde(default)]
    pub advancement_history: Vec<AdvancementRecord>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AdvancementRecord {
    pub adventure: String,
    pub cliche_name: String,
    pub previous_dice: u8,
    pub new_dice: u8,
    pub results: Vec<u8>,
    pub mode: AdvancementMode,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AdvancementMode {
    Adventure,
    MidSession,
    LongHaul,
    NewCliche,
}

pub fn is_empty_text(value: &str) -> bool {
    value.trim().is_empty()
}

impl Character {
    pub fn new(name: impl Into<String>, creation_budget: u32) -> Self {
        Self {
            id: CharacterId::new(),
            schema_version: CHARACTER_SCHEMA_VERSION,
            name: name.into(),
            creation_budget,
            cliches: Vec::new(),
            hooks: Vec::new(),
            tale: None,
            lucky_shots_dice: 0,
            lucky_shots_used: 0,
            advancement_history: Vec::new(),
        }
    }

    pub fn normalize(&mut self) {
        if self.tale.as_deref().is_some_and(is_empty_text) {
            self.tale = None;
        }
    }

    pub fn lucky_shots_total(&self) -> u32 {
        self.lucky_shots_dice * 3
    }

    pub fn duplicate(&self) -> Self {
        let mut duplicate = self.clone();
        duplicate.id = CharacterId::new();
        duplicate.name = format!("{} (copia)", self.name.trim());
        duplicate.lucky_shots_used = 0;
        duplicate
    }

    pub fn budget(&self) -> RuleBudget {
        let hooks_bonus = self
            .hooks
            .iter()
            .filter(|hook| !hook.trim().is_empty())
            .count()
            .min(u32::MAX as usize) as u32;
        let tale_bonus = u32::from(
            self.tale
                .as_deref()
                .is_some_and(|tale| !tale.trim().is_empty()),
        );
        let total = self
            .creation_budget
            .saturating_add(hooks_bonus)
            .saturating_add(tale_bonus);
        let cliche_cost = self.cliches.iter().fold(0_u32, |spent, cliche| {
            spent.saturating_add(cliche.creation_cost())
        });
        let spent = cliche_cost.saturating_add(self.lucky_shots_dice);

        RuleBudget { total, spent }
    }

    pub fn creation_rule_budget(&self) -> RuleBudget {
        let hooks_bonus = self
            .hooks
            .iter()
            .filter(|hook| !hook.trim().is_empty())
            .count()
            .min(u32::MAX as usize) as u32;
        let tale_bonus = u32::from(
            self.tale
                .as_deref()
                .is_some_and(|tale| !tale.trim().is_empty()),
        );
        let total = self
            .creation_budget
            .saturating_add(hooks_bonus)
            .saturating_add(tale_bonus);
        let cliche_cost = self.cliches.iter().fold(0_u32, |spent, cliche| {
            let creation_dice = match self.creation_cliche_state(cliche) {
                CreationClicheState::Original(dice) => dice,
                CreationClicheState::AddedByAdvancement => 0,
            };
            spent.saturating_add(u32::from(creation_dice) * if cliche.double_pump { 2 } else { 1 })
        });
        let spent = cliche_cost.saturating_add(self.lucky_shots_dice);

        RuleBudget { total, spent }
    }

    pub(crate) fn creation_cliche_state(&self, cliche: &Cliche) -> CreationClicheState {
        let cliche_name = cliche.name.trim().to_lowercase();
        let exact_records = self
            .advancement_history
            .iter()
            .filter(|record| record.cliche_name.trim().to_lowercase() == cliche_name)
            .collect::<Vec<_>>();

        if !exact_records.is_empty() {
            if exact_records
                .iter()
                .any(|record| record.mode == AdvancementMode::NewCliche)
            {
                return CreationClicheState::AddedByAdvancement;
            }
            if let Some(dice) = creation_dice_from_records(&exact_records, cliche.dice) {
                return CreationClicheState::Original(dice);
            }
            return CreationClicheState::Original(cliche.dice);
        }

        let current_names = self
            .cliches
            .iter()
            .map(|item| item.name.trim().to_lowercase())
            .collect::<Vec<_>>();
        let mut unmatched_groups = Vec::new();
        let mut seen_names = Vec::new();
        for record in &self.advancement_history {
            let name = record.cliche_name.trim().to_lowercase();
            if current_names.contains(&name) || seen_names.contains(&name) {
                continue;
            }
            seen_names.push(name.clone());
            let group = self
                .advancement_history
                .iter()
                .filter(|item| item.cliche_name.trim().to_lowercase() == name)
                .collect::<Vec<_>>();
            unmatched_groups.push(group);
        }

        let matching = unmatched_groups
            .into_iter()
            .filter(|group| {
                group
                    .last()
                    .is_some_and(|record| record.new_dice == cliche.dice)
            })
            .collect::<Vec<_>>();
        if matching.len() != 1 {
            return CreationClicheState::Original(cliche.dice);
        }
        let group = &matching[0];
        if group
            .iter()
            .any(|record| record.mode == AdvancementMode::NewCliche)
        {
            return CreationClicheState::AddedByAdvancement;
        }
        creation_dice_from_records(group, cliche.dice)
            .map(CreationClicheState::Original)
            .unwrap_or(CreationClicheState::Original(cliche.dice))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CreationClicheState {
    Original(u8),
    AddedByAdvancement,
}

fn creation_dice_from_records(records: &[&AdvancementRecord], current_dice: u8) -> Option<u8> {
    let first = records.first()?;
    let mut expected = first.previous_dice;
    if expected == 0 {
        return None;
    }
    for record in records {
        if record.previous_dice != expected || record.new_dice != expected.checked_add(1)? {
            return None;
        }
        expected = record.new_dice;
    }
    (expected == current_dice).then_some(first.previous_dice)
}

fn legacy_creation_budget() -> u32 {
    10
}

fn deserialize_creation_budget<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<u32>::deserialize(deserializer)?.unwrap_or_else(legacy_creation_budget))
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RuleBudget {
    pub total: u32,
    pub spent: u32,
}

impl RuleBudget {
    pub fn remaining(self) -> u32 {
        self.total.saturating_sub(self.spent)
    }

    pub fn is_exceeded(self) -> bool {
        self.spent > self.total
    }
}

#[cfg(test)]
mod tests {
    use super::{Character, Cliche};

    #[test]
    fn lucky_shots_convert_each_purchase_die_into_three_uses() {
        let mut character = Character::new("Aventurero", 10);
        character.lucky_shots_dice = 2;

        assert_eq!(character.lucky_shots_total(), 6);
        assert_eq!(character.budget().spent, 2);
    }

    #[test]
    fn double_pump_costs_twice_the_cliche_rank() {
        let mut cliche = Cliche::new("Hechicero");
        cliche.dice = 5;
        cliche.double_pump = true;

        assert_eq!(cliche.creation_cost(), 10);
        assert_eq!(cliche.display_name(), "Hechicero [5]");
    }

    #[test]
    fn double_pump_loses_half_the_pump_rounded_up() {
        let mut cliche = Cliche::new("Hechicero");
        cliche.double_pump = true;

        assert_eq!(cliche.dice_lost_after_pump(6), 3);
        assert_eq!(cliche.dice_lost_after_pump(5), 3);
    }

    #[test]
    fn hooks_and_tale_increase_the_creation_budget() {
        let mut character = Character::new("Aventurero", 10);
        character.hooks.push("Deuda".to_string());
        character.tale = Some("Una biografía".to_string());
        character.creation_budget = 10;

        assert_eq!(character.budget().total, 12);
    }

    #[test]
    fn new_characters_start_with_the_requested_creation_budget() {
        let character = Character::new("Aventurero", 10);

        assert_eq!(character.creation_budget, 10);
        assert_eq!(character.budget().total, 10);
    }

    #[test]
    fn character_creation_budget_is_used_as_the_budget_base() {
        let mut character = Character::new("Aventurero", 10);
        character.creation_budget = 14;

        assert_eq!(character.budget().total, 14);
    }

    #[test]
    fn whitespace_tale_is_normalized_to_none() {
        let mut character = Character::new("Aventurero", 10);
        character.tale = Some("   ".to_string());
        character.normalize();
        assert_eq!(character.tale, None);
    }

    #[test]
    fn old_character_json_keeps_the_legacy_ten_dice_budget() {
        let json = r#"{"id":"00000000-0000-0000-0000-000000000001","schema_version":1,"name":"Aventurero","description":"Descripción anterior","cliches":[],"hooks":[],"tale":null,"lucky_shots_dice":0,"lucky_shots_used":0}"#;
        let character: Character = serde_json::from_str(json).expect("ficha anterior válida");

        assert_eq!(character.creation_budget, 10);
        assert_eq!(character.budget().total, 10);
    }

    #[test]
    fn character_json_round_trips() {
        let mut character = Character::new("Grolfnar Vainsson", 10);
        character.cliches.push(Cliche {
            name: "Vikingo".to_string(),
            dice: 4,
            double_pump: false,
            tools: "Hacha y escudo".to_string(),
        });

        let json = serde_json::to_string(&character).expect("serialización válida");
        let decoded: Character = serde_json::from_str(&json).expect("deserialización válida");

        assert_eq!(decoded, character);
    }
}
