use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const CHARACTER_SCHEMA_VERSION: u32 = 1;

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
    pub description: String,
    pub cliches: Vec<Cliche>,
    pub hooks: Vec<String>,
    pub tale: Option<String>,
    pub lucky_shots_dice: u16,
    pub lucky_shots_used: u32,
}

impl Character {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: CharacterId::new(),
            schema_version: CHARACTER_SCHEMA_VERSION,
            name: name.into(),
            description: String::new(),
            cliches: Vec::new(),
            hooks: Vec::new(),
            tale: None,
            lucky_shots_dice: 0,
            lucky_shots_used: 0,
        }
    }

    pub fn lucky_shots_total(&self) -> u32 {
        u32::from(self.lucky_shots_dice) * 3
    }

    pub fn duplicate(&self) -> Self {
        let mut duplicate = self.clone();
        duplicate.id = CharacterId::new();
        duplicate.name = format!("{} (copia)", self.name.trim());
        duplicate.lucky_shots_used = 0;
        duplicate
    }

    pub fn budget(&self, settings: &CreationSettings) -> RuleBudget {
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
        let total = u32::from(settings.base_dice)
            .saturating_add(hooks_bonus)
            .saturating_add(tale_bonus);
        let cliche_cost = self.cliches.iter().fold(0_u32, |spent, cliche| {
            spent.saturating_add(cliche.creation_cost())
        });
        let spent = cliche_cost.saturating_add(u32::from(self.lucky_shots_dice));

        RuleBudget { total, spent }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CreationSettings {
    pub base_dice: u16,
    pub max_cliche_dice: u8,
    pub max_hooks: u16,
    pub gm_mode: bool,
}

impl Default for CreationSettings {
    fn default() -> Self {
        Self {
            base_dice: 10,
            max_cliche_dice: 4,
            max_hooks: 2,
            gm_mode: false,
        }
    }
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
    use super::{Character, Cliche, CreationSettings};

    #[test]
    fn lucky_shots_convert_each_purchase_die_into_three_uses() {
        let mut character = Character::new("Aventurero");
        character.lucky_shots_dice = 2;

        assert_eq!(character.lucky_shots_total(), 6);
        assert_eq!(character.budget(&CreationSettings::default()).spent, 2);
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
        let mut character = Character::new("Aventurero");
        character.hooks.push("Deuda".to_string());
        character.tale = Some("Una biografía".to_string());

        assert_eq!(character.budget(&CreationSettings::default()).total, 12);
    }

    #[test]
    fn character_json_round_trips() {
        let mut character = Character::new("Grolfnar Vainsson");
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
