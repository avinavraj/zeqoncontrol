use egui::{Color32, FontId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeId {
    PhosphorEmerald,
    DeepSage,
    SignalLime,
    TungstenAmber,
    PrecisionTeal,
}

impl Default for ThemeId {
    fn default() -> Self {
        Self::PhosphorEmerald
    }
}

impl ThemeId {
    pub const ALL: [ThemeId; 5] = [
        ThemeId::PhosphorEmerald,
        ThemeId::DeepSage,
        ThemeId::SignalLime,
        ThemeId::TungstenAmber,
        ThemeId::PrecisionTeal,
    ];

    pub fn palette(self) -> ThemePalette {
        match self {
            ThemeId::PhosphorEmerald => ThemePalette {
                name: "Phosphor Emerald",
                tagline: "Rich studio green — sharp, calm on matte charcoal.",
                led_core: Color32::from_rgb(0x1F, 0xC7, 0x6E),
                led_peak: Color32::from_rgb(0x7B, 0xF5, 0xAE),
                led_dim: Color32::from_rgb(0x12, 0x38, 0x25),
                led_hex: "#1FC76E",
            },
            ThemeId::DeepSage => ThemePalette {
                name: "Deep Sage / Moss",
                tagline: "Muted heritage synth green — vintage Roland feel.",
                led_core: Color32::from_rgb(0x2F, 0xA8, 0x7C),
                led_peak: Color32::from_rgb(0x8A, 0xE0, 0xBE),
                led_dim: Color32::from_rgb(0x13, 0x30, 0x26),
                led_hex: "#2FA87C",
            },
            ThemeId::SignalLime => ThemePalette {
                name: "Signal Lime",
                tagline: "High-contrast modular-synth punch on brushed dark metal.",
                led_core: Color32::from_rgb(0x96, 0xDB, 0x28),
                led_peak: Color32::from_rgb(0xD4, 0xFA, 0x7A),
                led_dim: Color32::from_rgb(0x2A, 0x3A, 0x12),
                led_hex: "#96DB28",
            },
            ThemeId::TungstenAmber => ThemePalette {
                name: "Tungsten Amber",
                tagline: "Original reference glow — warm analog desk feel.",
                led_core: Color32::from_rgb(0xF2, 0x93, 0x25),
                led_peak: Color32::from_rgb(0xFF, 0xD0, 0x7A),
                led_dim: Color32::from_rgb(0x3B, 0x26, 0x10),
                led_hex: "#F29325",
            },
            ThemeId::PrecisionTeal => ThemePalette {
                name: "Precision Teal",
                tagline: "Cool mastering-rack green-blue meter accent.",
                led_core: Color32::from_rgb(0x1F, 0xB8, 0xB8),
                led_peak: Color32::from_rgb(0x86, 0xF0, 0xEB),
                led_dim: Color32::from_rgb(0x11, 0x33, 0x35),
                led_hex: "#1FB8B8",
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub name: &'static str,
    pub tagline: &'static str,
    pub led_core: Color32,
    pub led_peak: Color32,
    pub led_dim: Color32,
    pub led_hex: &'static str,
}

impl ThemePalette {
    pub const CHASSIS_BG: Color32 = Color32::from_rgb(0x19, 0x1B, 0x1D);
    pub const TILE_BOTTOM: Color32 = Color32::from_rgb(0x20, 0x22, 0x25);
    pub const TILE_BORDER: Color32 = Color32::from_rgb(0x12, 0x13, 0x15);
    pub const TILE_HIGHLIGHT: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 18);
    pub const WELL_BG: Color32 = Color32::from_rgb(0x12, 0x13, 0x15);
    pub const WELL_BORDER: Color32 = Color32::from_rgb(0x0C, 0x0D, 0x0E);
    pub const DISPLAY_BG: Color32 = Color32::from_rgb(0x0F, 0x11, 0x13);
    pub const DISPLAY_GRID: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 10);
    pub const SEGMENT_OFF: Color32 = Color32::from_rgb(0x1F, 0x22, 0x26);
    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xDC, 0xE0, 0xE5);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x8A, 0x90, 0x98);
    pub const TEXT_DIM: Color32 = Color32::from_rgb(0x5E, 0x64, 0x6C);
    pub const BTN_TOP: Color32 = Color32::from_rgb(0x2E, 0x31, 0x36);
    pub const BTN_BOTTOM: Color32 = Color32::from_rgb(0x21, 0x23, 0x26);
    pub const METAL_LIGHT: Color32 = Color32::from_rgb(0x8E, 0x93, 0x9A);
    pub const METAL_MID: Color32 = Color32::from_rgb(0x52, 0x56, 0x5D);

    pub fn glow(self, intensity: f32, alpha: u8) -> Color32 {
        let a = ((alpha as f32) * intensity.clamp(0.0, 1.5)).min(255.0) as u8;
        Color32::from_rgba_unmultiplied(self.led_core.r(), self.led_core.g(), self.led_core.b(), a)
    }

    pub fn warn_color() -> Color32 {
        Color32::from_rgb(0xF0, 0x9C, 0x38)
    }

    pub fn mono(size: f32) -> FontId {
        FontId::monospace(size)
    }

    pub fn label(size: f32) -> FontId {
        FontId::proportional(size)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DeviceEqProfile {
    pub preset_idx: usize,
    pub bands: [f32; 10],
    pub preamp_db: f32,
    pub bass_db: f32,
    pub air_db: f32,
    pub auto_preamp: bool,
}

/// Saved per-device reconnect preferences (preferred codec profile name & volume).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct DevicePreference {
    pub preferred_profile_name: Option<String>,
    pub preferred_volume: Option<f32>,
}

/// One-click multi-device audio routing scene (e.g., VC Split, Solo, Speakers).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RoutingScene {
    pub name: String,
    pub default_output_node: Option<String>,
    pub default_input_node: Option<String>,
    pub bt_lock: bool,
    pub eq_enabled: bool,
    pub eq_preset_idx: usize,
    pub pinned_streams: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: ThemeId,
    pub glow_intensity: f32,
    pub show_screws: bool,
    pub animate_meters: bool,
    pub lock_bt_profile: bool,
    pub pin_default_output: bool,
    pub pin_default_input: bool,
    pub preferred_output_node: Option<String>,
    pub preferred_input_node: Option<String>,
    pub pinned_streams: HashMap<String, String>,
    pub device_eq_profiles: HashMap<String, DeviceEqProfile>,
    pub device_preferences: HashMap<String, DevicePreference>,
    pub routing_scenes: Vec<RoutingScene>,
    pub active_scene_name: Option<String>,
    pub dsp_enabled: bool,
    pub dsp_preset_idx: usize,
    pub dsp_eq_bands: [f32; 10],
    pub dsp_preamp_db: f32,
    pub dsp_bass_db: f32,
    pub dsp_air_db: f32,
    pub dsp_auto_preamp: bool,
    pub rnnoise_enabled: bool,
    pub allow_overdrive: bool,
    pub run_guard_daemon: bool,
    pub show_tray_icon: bool,
    pub balance: f32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeId::PhosphorEmerald,
            glow_intensity: 0.9,
            show_screws: true,
            animate_meters: true,
            lock_bt_profile: true,
            pin_default_output: true,
            pin_default_input: false,
            preferred_output_node: None,
            preferred_input_node: None,
            pinned_streams: HashMap::new(),
            device_eq_profiles: HashMap::new(),
            device_preferences: HashMap::new(),
            routing_scenes: Vec::new(),
            active_scene_name: None,
            dsp_enabled: false,
            dsp_preset_idx: 7,
            dsp_eq_bands: [2.5, 3.0, 1.5, -0.5, -1.0, 0.5, 2.0, 3.0, 2.0, 1.0],
            dsp_preamp_db: 0.0,
            dsp_bass_db: 2.5,
            dsp_air_db: 1.5,
            dsp_auto_preamp: true,
            rnnoise_enabled: false,
            allow_overdrive: false,
            run_guard_daemon: true,
            show_tray_icon: true,
            balance: 0.5,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("zeqoncontrol").join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create config dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| format!("serialize: {e}"))?;
        fs::write(&path, json).map_err(|e| format!("write config: {e}"))
    }
}
