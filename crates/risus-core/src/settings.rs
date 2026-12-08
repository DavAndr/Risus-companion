use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct CreationSettings {
    pub base_creation_dice: u32,
    pub max_cliche_dice: u8,
    pub max_hooks: u32,
    pub gm_mode: bool,
}

impl CreationSettings {
    pub fn is_valid(self) -> bool {
        (1..=6).contains(&self.max_cliche_dice)
    }
}

impl Default for CreationSettings {
    fn default() -> Self {
        Self {
            base_creation_dice: 10,
            max_cliche_dice: 4,
            max_hooks: 2,
            gm_mode: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CreationSettings;

    #[test]
    fn settings_defaults_are_the_game_creation_defaults() {
        let settings = CreationSettings::default();
        assert_eq!(settings.base_creation_dice, 10);
        assert_eq!(settings.max_cliche_dice, 4);
        assert_eq!(settings.max_hooks, 2);
        assert!(!settings.gm_mode);
    }

    #[test]
    fn missing_fields_use_defaults() {
        let settings: CreationSettings =
            serde_json::from_str("{}").expect("ajustes predeterminados");
        assert_eq!(settings, CreationSettings::default());
    }
}
