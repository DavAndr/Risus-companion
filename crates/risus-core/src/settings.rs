use serde::{Deserialize, Serialize};

use crate::CreationSettings;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct AppSettings {
    pub base_creation_dice: u16,
    pub max_cliche_dice: u8,
    pub max_hooks: u16,
    pub gm_mode: bool,
    pub dark_theme: bool,
}

impl AppSettings {
    pub fn creation_rules(self) -> CreationSettings {
        CreationSettings {
            max_cliche_dice: self.max_cliche_dice,
            max_hooks: self.max_hooks,
            gm_mode: self.gm_mode,
        }
    }

    pub fn is_valid(self) -> bool {
        (1..=6).contains(&self.max_cliche_dice)
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            base_creation_dice: 10,
            max_cliche_dice: 4,
            max_hooks: 2,
            gm_mode: false,
            dark_theme: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AppSettings;

    #[test]
    fn settings_defaults_are_the_game_creation_defaults() {
        let settings = AppSettings::default();

        assert_eq!(settings.base_creation_dice, 10);
        assert_eq!(settings.max_cliche_dice, 4);
        assert_eq!(settings.max_hooks, 2);
        assert!(!settings.gm_mode);
    }

    #[test]
    fn missing_fields_in_old_settings_use_defaults() {
        let settings: AppSettings = serde_json::from_str("{}").expect("ajustes predeterminados");

        assert_eq!(settings, AppSettings::default());
    }
}
