//! Persisted settings, stored as JSON in the user's config directory.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::gear;
use crate::protocol::ride::RideButton;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShiftStyle {
    #[default]
    Sequential,
    ShimanoA,
    ShimanoB,
    Sram,
}

impl ShiftStyle {
    pub const ALL: [ShiftStyle; 4] = [
        ShiftStyle::Sequential,
        ShiftStyle::ShimanoA,
        ShiftStyle::ShimanoB,
        ShiftStyle::Sram,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ShiftStyle::Sequential => "Sequential",
            ShiftStyle::ShimanoA => "Shimano Style A",
            ShiftStyle::ShimanoB => "Shimano Style B",
            ShiftStyle::Sram => "SRAM Style",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrainerMode {
    #[default]
    Auto,
    NativeZwift,
    Ftms,
}

impl TrainerMode {
    pub const ALL: [TrainerMode; 3] = [
        TrainerMode::Auto,
        TrainerMode::NativeZwift,
        TrainerMode::Ftms,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TrainerMode::Auto => "Auto",
            TrainerMode::NativeZwift => "Native Zwift",
            TrainerMode::Ftms => "FTMS",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ButtonAction {
    #[default]
    None,
    ShiftEasier,
    ShiftHarder,
    FrontToggle,
    RangeNext,
    RangePrev,
    TrimDown,
    TrimUp,
    LearnBrake,
    ToggleDiagnostics,
    OpenSettings,
    Select,
    Back,
    NavigateUp,
    NavigateDown,
    NavigateLeft,
    NavigateRight,
}

impl ButtonAction {
    pub const ALL: [ButtonAction; 17] = [
        ButtonAction::None,
        ButtonAction::ShiftEasier,
        ButtonAction::ShiftHarder,
        ButtonAction::FrontToggle,
        ButtonAction::RangeNext,
        ButtonAction::RangePrev,
        ButtonAction::TrimDown,
        ButtonAction::TrimUp,
        ButtonAction::LearnBrake,
        ButtonAction::ToggleDiagnostics,
        ButtonAction::OpenSettings,
        ButtonAction::Select,
        ButtonAction::Back,
        ButtonAction::NavigateUp,
        ButtonAction::NavigateDown,
        ButtonAction::NavigateLeft,
        ButtonAction::NavigateRight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ButtonAction::None => "No action",
            ButtonAction::ShiftEasier => "Shift easier",
            ButtonAction::ShiftHarder => "Shift harder",
            ButtonAction::FrontToggle => "Toggle chainring",
            ButtonAction::RangeNext => "Next gear range",
            ButtonAction::RangePrev => "Previous gear range",
            ButtonAction::TrimDown => "Trim down",
            ButtonAction::TrimUp => "Trim up",
            ButtonAction::LearnBrake => "Learn brake polarity",
            ButtonAction::ToggleDiagnostics => "Toggle diagnostics",
            ButtonAction::OpenSettings => "Open settings",
            ButtonAction::Select => "Select",
            ButtonAction::Back => "Back",
            ButtonAction::NavigateUp => "Navigate up",
            ButtonAction::NavigateDown => "Navigate down",
            ButtonAction::NavigateLeft => "Navigate left",
            ButtonAction::NavigateRight => "Navigate right",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ButtonBinding {
    pub button: RideButton,
    pub action: ButtonAction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    #[serde(alias = "trainer_id")]
    pub trainer_id: Option<String>,
    #[serde(alias = "trainer_name")]
    pub trainer_name: Option<String>,
    #[serde(alias = "ride_id", alias = "ride_left_id")]
    pub ride_left_id: Option<String>,
    #[serde(alias = "ride_name", alias = "ride_left_name")]
    pub ride_left_name: Option<String>,
    #[serde(alias = "ride_right_id")]
    pub ride_right_id: Option<String>,
    #[serde(alias = "ride_right_name")]
    pub ride_right_name: Option<String>,
    #[serde(alias = "gearset", alias = "shift_range")]
    pub shift_range: String,
    #[serde(alias = "custom_rings")]
    pub custom_rings: Vec<u32>,
    #[serde(alias = "custom_cogs")]
    pub custom_cogs: Vec<u32>,
    #[serde(alias = "rider_kg")]
    pub rider_kg: f32,
    #[serde(alias = "bike_kg")]
    pub bike_kg: f32,
    #[serde(alias = "brake_strength_pct")]
    pub brake_strength_pct: f32,
    #[serde(alias = "invert_left")]
    pub invert_left: bool,
    #[serde(alias = "invert_right")]
    pub invert_right: bool,
    pub trim: f32,
    #[serde(alias = "shift_style")]
    pub shift_style: ShiftStyle,
    #[serde(alias = "auto_connect_rides")]
    pub auto_connect_rides: bool,
    #[serde(alias = "shift_repeat")]
    pub shift_repeat: bool,
    #[serde(alias = "brake_analog")]
    pub brake_analog: bool,
    #[serde(alias = "trainer_mode")]
    pub trainer_mode: TrainerMode,
    #[serde(alias = "ftms_base_pct")]
    pub ftms_base_pct: f32,
    #[serde(alias = "ftms_span_pct")]
    pub ftms_span_pct: f32,
    #[serde(alias = "button_map")]
    pub button_map: Vec<ButtonBinding>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            trainer_id: None,
            trainer_name: None,
            ride_left_id: None,
            ride_left_name: None,
            ride_right_id: None,
            ride_right_name: None,
            shift_range: gear::RANGE_MIXED.to_string(),
            custom_rings: vec![50, 34],
            custom_cogs: vec![11, 12, 13, 14, 15, 17, 19, 21, 24, 27, 30],
            rider_kg: 75.0,
            bike_kg: 8.0,
            brake_strength_pct: 10.0,
            invert_left: false,
            invert_right: true,
            trim: 1.0,
            shift_style: ShiftStyle::Sequential,
            auto_connect_rides: true,
            shift_repeat: false,
            brake_analog: false,
            trainer_mode: TrainerMode::Auto,
            ftms_base_pct: 8.0,
            ftms_span_pct: 72.0,
            button_map: default_button_map(),
        }
    }
}

fn default_button_map() -> Vec<ButtonBinding> {
    let binding = |button, action| ButtonBinding { button, action };
    vec![
        binding(RideButton::A, ButtonAction::Select),
        binding(RideButton::B, ButtonAction::Back),
        binding(RideButton::Left, ButtonAction::NavigateLeft),
        binding(RideButton::Up, ButtonAction::NavigateUp),
        binding(RideButton::Right, ButtonAction::NavigateRight),
        binding(RideButton::Down, ButtonAction::NavigateDown),
        binding(RideButton::Y, ButtonAction::None),
        binding(RideButton::Z, ButtonAction::None),
        binding(RideButton::PowerUpL, ButtonAction::None),
        binding(RideButton::PowerUpR, ButtonAction::None),
        binding(RideButton::OnOffL, ButtonAction::None),
        binding(RideButton::OnOffR, ButtonAction::None),
    ]
}

impl Config {
    pub fn path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("RideBridge")
            .join("config.json")
    }

    fn legacy_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("ZwiftVirtualShifter")
            .join("config.json")
    }

    pub fn load() -> Self {
        for path in [Self::path(), Self::legacy_path()] {
            if let Some(config) = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
            {
                return config;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            if let Err(error) = std::fs::write(&path, text) {
                tracing::warn!("could not save config to {}: {error}", path.display());
            }
        }
    }

    pub fn action_for(&self, button: RideButton) -> ButtonAction {
        self.button_map
            .iter()
            .find(|binding| binding.button == button)
            .map(|binding| binding.action)
            .unwrap_or(ButtonAction::None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_usable() {
        let config = Config::default();
        assert!(
            gear::ranges(&config.custom_rings, &config.custom_cogs)
                .iter()
                .any(|range| range.name == config.shift_range)
        );
        assert!(config.rider_kg > 0.0);
        assert!(config.brake_strength_pct > 0.0);
        assert!(config.auto_connect_rides);
        assert_eq!(config.action_for(RideButton::A), ButtonAction::Select);
        assert_eq!(config.action_for(RideButton::B), ButtonAction::Back);
        assert_eq!(
            config.action_for(RideButton::Left),
            ButtonAction::NavigateLeft
        );
        assert_eq!(config.action_for(RideButton::Up), ButtonAction::NavigateUp);
        assert_eq!(
            config.action_for(RideButton::Right),
            ButtonAction::NavigateRight
        );
        assert_eq!(
            config.action_for(RideButton::Down),
            ButtonAction::NavigateDown
        );
        for button in [
            RideButton::Y,
            RideButton::Z,
            RideButton::PowerUpL,
            RideButton::PowerUpR,
            RideButton::OnOffL,
            RideButton::OnOffR,
        ] {
            assert_eq!(config.action_for(button), ButtonAction::None, "{button:?}");
        }
    }

    #[test]
    fn round_trips_through_json() {
        let mut config = Config::default();
        config.shift_range = gear::RANGE_CUSTOM.to_string();
        config.invert_left = true;
        config.trim = 1.25;
        config.ride_right_id = Some("right".to_string());
        config.shift_style = ShiftStyle::Sram;
        config.trainer_mode = TrainerMode::Ftms;
        let text = serde_json::to_string(&config).unwrap();
        let back: Config = serde_json::from_str(&text).unwrap();
        assert_eq!(config, back);
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let config: Config = serde_json::from_str(r#"{"rider_kg": 81.5}"#).unwrap();
        assert_eq!(config.rider_kg, 81.5);
        assert_eq!(config.shift_range, Config::default().shift_range);
        assert_eq!(config.trainer_mode, TrainerMode::Auto);
    }

    #[test]
    fn legacy_single_ride_id_and_gearset_migrate() {
        let config: Config = serde_json::from_str(
            r#"{"ride_id": "abc", "ride_name": "Zwift SF2", "gearset": "Flat 53/39 10-28"}"#,
        )
        .unwrap();
        assert_eq!(config.ride_left_id.as_deref(), Some("abc"));
        assert_eq!(config.ride_left_name.as_deref(), Some("Zwift SF2"));
        assert!(config.ride_right_id.is_none());
        assert_eq!(config.shift_range, "Flat 53/39 10-28");
    }
}
