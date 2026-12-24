//! User configuration: tuning values, bindings and whole profiles.
//!
//! Profiles are plain TOML files in `$XDG_CONFIG_HOME/wuwa-bridge/profiles/`.
//! Input sources are written as human-readable strings (`"W"`, `"Space"`,
//! `"LMB"`, `"WheelUp"`, or raw evdev names such as `"KEY_F13"`).

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use evdev::KeyCode;
use serde::de::{self, Deserializer};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};

use crate::gamepad::Target;

pub const DEFAULT_PROFILE_NAME: &str = "Wuthering Waves";
pub const PROFILE_EXTENSION: &str = "toml";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

/// One physical input that can be bound to a gamepad target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InputSource {
    Key(KeyCode),
    MouseButton(MouseButton),
    WheelUp,
    WheelDown,
}

const KEY_NAMES: &[(&str, KeyCode)] = &[
    ("Esc", KeyCode::KEY_ESC),
    ("1", KeyCode::KEY_1),
    ("2", KeyCode::KEY_2),
    ("3", KeyCode::KEY_3),
    ("4", KeyCode::KEY_4),
    ("5", KeyCode::KEY_5),
    ("6", KeyCode::KEY_6),
    ("7", KeyCode::KEY_7),
    ("8", KeyCode::KEY_8),
    ("9", KeyCode::KEY_9),
    ("0", KeyCode::KEY_0),
    ("Minus", KeyCode::KEY_MINUS),
    ("Equal", KeyCode::KEY_EQUAL),
    ("Backspace", KeyCode::KEY_BACKSPACE),
    ("Tab", KeyCode::KEY_TAB),
    ("Q", KeyCode::KEY_Q),
    ("W", KeyCode::KEY_W),
    ("E", KeyCode::KEY_E),
    ("R", KeyCode::KEY_R),
    ("T", KeyCode::KEY_T),
    ("Y", KeyCode::KEY_Y),
    ("U", KeyCode::KEY_U),
    ("I", KeyCode::KEY_I),
    ("O", KeyCode::KEY_O),
    ("P", KeyCode::KEY_P),
    ("LeftBracket", KeyCode::KEY_LEFTBRACE),
    ("RightBracket", KeyCode::KEY_RIGHTBRACE),
    ("Enter", KeyCode::KEY_ENTER),
    ("LeftCtrl", KeyCode::KEY_LEFTCTRL),
    ("A", KeyCode::KEY_A),
    ("S", KeyCode::KEY_S),
    ("D", KeyCode::KEY_D),
    ("F", KeyCode::KEY_F),
    ("G", KeyCode::KEY_G),
    ("H", KeyCode::KEY_H),
    ("J", KeyCode::KEY_J),
    ("K", KeyCode::KEY_K),
    ("L", KeyCode::KEY_L),
    ("Semicolon", KeyCode::KEY_SEMICOLON),
    ("Apostrophe", KeyCode::KEY_APOSTROPHE),
    ("Grave", KeyCode::KEY_GRAVE),
    ("LeftShift", KeyCode::KEY_LEFTSHIFT),
    ("Backslash", KeyCode::KEY_BACKSLASH),
    ("Z", KeyCode::KEY_Z),
    ("X", KeyCode::KEY_X),
    ("C", KeyCode::KEY_C),
    ("V", KeyCode::KEY_V),
    ("B", KeyCode::KEY_B),
    ("N", KeyCode::KEY_N),
    ("M", KeyCode::KEY_M),
    ("Comma", KeyCode::KEY_COMMA),
    ("Dot", KeyCode::KEY_DOT),
    ("Slash", KeyCode::KEY_SLASH),
    ("RightShift", KeyCode::KEY_RIGHTSHIFT),
    ("LeftAlt", KeyCode::KEY_LEFTALT),
    ("Space", KeyCode::KEY_SPACE),
    ("CapsLock", KeyCode::KEY_CAPSLOCK),
    ("F1", KeyCode::KEY_F1),
    ("F2", KeyCode::KEY_F2),
    ("F3", KeyCode::KEY_F3),
    ("F4", KeyCode::KEY_F4),
    ("F5", KeyCode::KEY_F5),
    ("F6", KeyCode::KEY_F6),
    ("F7", KeyCode::KEY_F7),
    ("F8", KeyCode::KEY_F8),
    ("F9", KeyCode::KEY_F9),
    ("F10", KeyCode::KEY_F10),
    ("F11", KeyCode::KEY_F11),
    ("F12", KeyCode::KEY_F12),
    ("RightCtrl", KeyCode::KEY_RIGHTCTRL),
    ("RightAlt", KeyCode::KEY_RIGHTALT),
    ("Home", KeyCode::KEY_HOME),
    ("Up", KeyCode::KEY_UP),
    ("PageUp", KeyCode::KEY_PAGEUP),
    ("Left", KeyCode::KEY_LEFT),
    ("Right", KeyCode::KEY_RIGHT),
    ("End", KeyCode::KEY_END),
    ("Down", KeyCode::KEY_DOWN),
    ("PageDown", KeyCode::KEY_PAGEDOWN),
    ("Insert", KeyCode::KEY_INSERT),
    ("Delete", KeyCode::KEY_DELETE),
    ("NumLock", KeyCode::KEY_NUMLOCK),
    ("ScrollLock", KeyCode::KEY_SCROLLLOCK),
    ("PrintScreen", KeyCode::KEY_SYSRQ),
    ("LeftMeta", KeyCode::KEY_LEFTMETA),
    ("RightMeta", KeyCode::KEY_RIGHTMETA),
    ("Mute", KeyCode::KEY_MUTE),
    ("VolumeDown", KeyCode::KEY_VOLUMEDOWN),
    ("VolumeUp", KeyCode::KEY_VOLUMEUP),
];

pub fn key_display_name(code: KeyCode) -> String {
    if let Some((name, _)) = KEY_NAMES.iter().find(|(_, c)| *c == code) {
        return (*name).to_string();
    }
    let debug = format!("{code:?}");
    if debug.starts_with("KEY_") {
        debug
    } else {
        format!("Key({})", code.0)
    }
}

impl InputSource {
    pub const MOUSE_LEFT: InputSource = InputSource::MouseButton(MouseButton::Left);
    pub const MOUSE_RIGHT: InputSource = InputSource::MouseButton(MouseButton::Right);
    pub const MOUSE_MIDDLE: InputSource = InputSource::MouseButton(MouseButton::Middle);

    pub fn parse(text: &str) -> Result<Self, String> {
        let trimmed = text.trim();
        match trimmed.to_ascii_lowercase().as_str() {
            "lmb" | "mouseleft" | "mouse_left" | "mouse left" => return Ok(Self::MOUSE_LEFT),
            "rmb" | "mouseright" | "mouse_right" | "mouse right" => return Ok(Self::MOUSE_RIGHT),
            "mmb" | "mousemiddle" | "mouse_middle" | "mouse middle" => {
                return Ok(Self::MOUSE_MIDDLE)
            }
            "wheelup" | "wheel_up" | "wheel up" => return Ok(InputSource::WheelUp),
            "wheeldown" | "wheel_down" | "wheel down" => return Ok(InputSource::WheelDown),
            _ => {}
        }
        if let Some((_, code)) = KEY_NAMES
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(trimmed))
        {
            return Ok(InputSource::Key(*code));
        }
        match KeyCode::from_str(trimmed) {
            Ok(code) => Ok(InputSource::Key(code)),
            Err(_) => Err(format!("unknown input source \"{text}\"")),
        }
    }

    pub fn label(&self) -> String {
        match self {
            InputSource::Key(code) => key_display_name(*code),
            InputSource::MouseButton(MouseButton::Left) => "LMB".to_string(),
            InputSource::MouseButton(MouseButton::Right) => "RMB".to_string(),
            InputSource::MouseButton(MouseButton::Middle) => "MMB".to_string(),
            InputSource::WheelUp => "WheelUp".to_string(),
            InputSource::WheelDown => "WheelDown".to_string(),
        }
    }
}

impl fmt::Display for InputSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label())
    }
}

impl Serialize for InputSource {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.label())
    }
}

impl<'de> Deserialize<'de> for InputSource {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        InputSource::parse(&text).map_err(de::Error::custom)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MovementSettings {
    pub up: InputSource,
    pub down: InputSource,
    pub left: InputSource,
    pub right: InputSource,
    /// Radial deadzone in 0..0.9.
    pub deadzone: f32,
    /// Output scale, 0.1..1.0.
    pub sensitivity: f32,
    /// Response curve exponent applied after the deadzone (1.0 = linear).
    pub curve: f32,
    /// How fast deflection can change: 1.0 = full deflection per second, 0 = instant.
    pub ramp_per_second: f32,
}

impl Default for MovementSettings {
    fn default() -> Self {
        Self {
            up: InputSource::Key(KeyCode::KEY_W),
            down: InputSource::Key(KeyCode::KEY_S),
            left: InputSource::Key(KeyCode::KEY_A),
            right: InputSource::Key(KeyCode::KEY_D),
            deadzone: 0.12,
            sensitivity: 1.0,
            curve: 1.0,
            ramp_per_second: 10.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MouseSettings {
    /// Stick units per mouse count on X.
    pub sensitivity_x: f32,
    /// Stick units per mouse count on Y.
    pub sensitivity_y: f32,
    /// Multiplies both axes.
    pub multiplier: f32,
    pub invert_x: bool,
    pub invert_y: bool,
    /// Exponential moving average factor, 0.05..1.0 (higher = snappier).
    pub smoothing: f32,
    /// Radial deadzone in 0..0.9.
    pub deadzone: f32,
    /// Response curve exponent (1.0 = linear).
    pub curve: f32,
    /// Maximum stick magnitude, 0.1..1.0.
    pub max_speed: f32,
    /// Exponential decay rate (per second) once the mouse stops moving.
    pub decay_per_second: f32,
}

impl Default for MouseSettings {
    fn default() -> Self {
        Self {
            sensitivity_x: 0.01,
            sensitivity_y: 0.01,
            multiplier: 1.0,
            invert_x: false,
            invert_y: false,
            smoothing: 0.4,
            deadzone: 0.1,
            curve: 1.0,
            max_speed: 1.0,
            decay_per_second: 14.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Bindings {
    pub a: InputSource,
    pub b: InputSource,
    pub x: InputSource,
    pub y: InputSource,
    pub left_bumper: InputSource,
    pub right_bumper: InputSource,
    pub left_trigger: InputSource,
    pub right_trigger: InputSource,
    pub back: InputSource,
    pub start: InputSource,
    pub guide: InputSource,
    pub left_stick: InputSource,
    pub right_stick: InputSource,
    pub dpad_up: InputSource,
    pub dpad_down: InputSource,
    pub dpad_left: InputSource,
    pub dpad_right: InputSource,
}

impl Default for Bindings {
    fn default() -> Self {
        Self {
            a: InputSource::Key(KeyCode::KEY_SPACE),
            b: InputSource::Key(KeyCode::KEY_E),
            x: InputSource::Key(KeyCode::KEY_Q),
            y: InputSource::Key(KeyCode::KEY_F),
            left_bumper: InputSource::Key(KeyCode::KEY_1),
            right_bumper: InputSource::Key(KeyCode::KEY_2),
            left_trigger: InputSource::Key(KeyCode::KEY_LEFTSHIFT),
            right_trigger: InputSource::MOUSE_RIGHT,
            back: InputSource::Key(KeyCode::KEY_TAB),
            start: InputSource::Key(KeyCode::KEY_ESC),
            guide: InputSource::Key(KeyCode::KEY_3),
            left_stick: InputSource::Key(KeyCode::KEY_C),
            right_stick: InputSource::Key(KeyCode::KEY_V),
            dpad_up: InputSource::Key(KeyCode::KEY_UP),
            dpad_down: InputSource::Key(KeyCode::KEY_DOWN),
            dpad_left: InputSource::Key(KeyCode::KEY_LEFT),
            dpad_right: InputSource::Key(KeyCode::KEY_RIGHT),
        }
    }
}

impl Bindings {
    pub fn get(&self, target: Target) -> Option<&InputSource> {
        Some(match target {
            Target::A => &self.a,
            Target::B => &self.b,
            Target::X => &self.x,
            Target::Y => &self.y,
            Target::LeftBumper => &self.left_bumper,
            Target::RightBumper => &self.right_bumper,
            Target::LeftTrigger => &self.left_trigger,
            Target::RightTrigger => &self.right_trigger,
            Target::Back => &self.back,
            Target::Start => &self.start,
            Target::Guide => &self.guide,
            Target::LeftStick => &self.left_stick,
            Target::RightStick => &self.right_stick,
            Target::DPadUp => &self.dpad_up,
            Target::DPadDown => &self.dpad_down,
            Target::DPadLeft => &self.dpad_left,
            Target::DPadRight => &self.dpad_right,
        })
    }

    pub fn get_mut(&mut self, target: Target) -> Option<&mut InputSource> {
        Some(match target {
            Target::A => &mut self.a,
            Target::B => &mut self.b,
            Target::X => &mut self.x,
            Target::Y => &mut self.y,
            Target::LeftBumper => &mut self.left_bumper,
            Target::RightBumper => &mut self.right_bumper,
            Target::LeftTrigger => &mut self.left_trigger,
            Target::RightTrigger => &mut self.right_trigger,
            Target::Back => &mut self.back,
            Target::Start => &mut self.start,
            Target::Guide => &mut self.guide,
            Target::LeftStick => &mut self.left_stick,
            Target::RightStick => &mut self.right_stick,
            Target::DPadUp => &mut self.dpad_up,
            Target::DPadDown => &mut self.dpad_down,
            Target::DPadLeft => &mut self.dpad_left,
            Target::DPadRight => &mut self.dpad_right,
        })
    }

    /// Every button/trigger/D-pad binding in display order.
    pub fn all(&self) -> Vec<(Target, &InputSource)> {
        Target::ALL
            .iter()
            .map(|t| (*t, self.get(*t).unwrap()))
            .collect()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub movement: MovementSettings,
    pub mouse: MouseSettings,
    pub bindings: Bindings,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: DEFAULT_PROFILE_NAME.to_string(),
            movement: MovementSettings::default(),
            mouse: MouseSettings::default(),
            bindings: Bindings::default(),
        }
    }
}

impl Profile {
    /// Clamp every tunable into its supported range. Applied after loading and
    /// before saving so a malformed value can never destabilize the engine.
    pub fn sanitize(&mut self) {
        let m = &mut self.movement;
        m.deadzone = clamp_or(m.deadzone, 0.0, 0.9, 0.0);
        m.sensitivity = clamp_or(m.sensitivity, 0.05, 1.0, 1.0);
        m.curve = clamp_or(m.curve, 0.25, 5.0, 1.0);
        m.ramp_per_second = clamp_or(m.ramp_per_second, 0.0, 100.0, 10.0);

        let ms = &mut self.mouse;
        ms.sensitivity_x = clamp_or(ms.sensitivity_x.abs(), 0.0001, 1.0, 0.01);
        ms.sensitivity_y = clamp_or(ms.sensitivity_y.abs(), 0.0001, 1.0, 0.01);
        ms.multiplier = clamp_or(ms.multiplier, 0.05, 10.0, 1.0);
        ms.smoothing = clamp_or(ms.smoothing, 0.05, 1.0, 0.4);
        ms.deadzone = clamp_or(ms.deadzone, 0.0, 0.9, 0.0);
        ms.curve = clamp_or(ms.curve, 0.25, 5.0, 1.0);
        ms.max_speed = clamp_or(ms.max_speed, 0.05, 1.0, 1.0);
        ms.decay_per_second = clamp_or(ms.decay_per_second, 0.0, 100.0, 14.0);
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_toml(text: &str) -> Result<Self, String> {
        let mut profile: Profile = toml::from_str(text).map_err(|e| e.to_string())?;
        profile.sanitize();
        Ok(profile)
    }
}

fn clamp_or(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

/// `$XDG_CONFIG_HOME/wuwa-bridge` (or `~/.config/wuwa-bridge`).
pub fn config_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("wuwa-bridge");
        }
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(".config").join("wuwa-bridge")
}

pub fn profiles_dir() -> PathBuf {
    config_dir().join("profiles")
}

pub fn profile_path(name: &str) -> PathBuf {
    profiles_dir().join(format!("{name}.{PROFILE_EXTENSION}"))
}

fn slugify(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "profile".to_string()
    } else {
        trimmed
    }
}

/// File stem to use for a profile name (ASCII lowercase, dashes).
pub fn profile_file_stem(name: &str) -> String {
    slugify(name)
}

pub fn load_profile(path: &Path) -> Result<Profile, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Profile::from_toml(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn save_profile(path: &Path, profile: &Profile) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let mut clean = profile.clone();
    clean.sanitize();
    let text = toml::to_string_pretty(&clean).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn list_profiles_in(dir: &Path) -> Vec<(PathBuf, Profile)> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some(PROFILE_EXTENSION) {
            continue;
        }
        if let Ok(profile) = load_profile(&path) {
            out.push((path, profile));
        }
    }
    out.sort_by_key(|a| a.1.name.to_lowercase());
    out
}

/// Make sure the default profile exists, then list all profiles.
pub fn ensure_default_profile(dir: &Path) -> Vec<(PathBuf, Profile)> {
    let mut profiles = list_profiles_in(dir);
    if profiles.is_empty() {
        let profile = Profile::default();
        let path = dir.join(format!("{DEFAULT_PROFILE_NAME}.{PROFILE_EXTENSION}"));
        if save_profile(&path, &profile).is_ok() {
            profiles.push((path, profile));
        }
    }
    profiles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile_round_trips_through_toml() {
        let profile = Profile::default();
        let text = profile.to_toml();
        let parsed = Profile::from_toml(&text).unwrap();
        assert_eq!(parsed, profile);
    }

    #[test]
    fn input_source_round_trips_as_string() {
        for source in [
            InputSource::Key(KeyCode::KEY_W),
            InputSource::Key(KeyCode::KEY_SPACE),
            InputSource::Key(KeyCode::KEY_F12),
            InputSource::MOUSE_LEFT,
            InputSource::MOUSE_RIGHT,
            InputSource::MOUSE_MIDDLE,
            InputSource::WheelUp,
            InputSource::WheelDown,
            InputSource::Key(KeyCode::KEY_F13),
        ] {
            let text = source.to_string();
            assert_eq!(InputSource::parse(&text).unwrap(), source, "{text}");
        }
    }

    #[test]
    fn binding_names_are_human_readable() {
        assert_eq!(InputSource::Key(KeyCode::KEY_W).to_string(), "W");
        assert_eq!(InputSource::Key(KeyCode::KEY_SPACE).to_string(), "Space");
        assert_eq!(InputSource::MOUSE_RIGHT.to_string(), "RMB");
        assert_eq!(
            InputSource::parse("mouse_left").unwrap(),
            InputSource::MOUSE_LEFT
        );
        assert_eq!(
            InputSource::parse("KEY_F13").unwrap(),
            InputSource::Key(KeyCode::KEY_F13)
        );
        assert!(InputSource::parse("not-a-key").is_err());
    }

    #[test]
    fn defaults_cover_every_target() {
        let bindings = Bindings::default();
        let all = bindings.all();
        assert_eq!(all.len(), Target::ALL.len());
        assert_eq!(
            *bindings.get(Target::A).unwrap(),
            InputSource::Key(KeyCode::KEY_SPACE)
        );
        assert_eq!(
            *bindings.get(Target::DPadRight).unwrap(),
            InputSource::Key(KeyCode::KEY_RIGHT)
        );
        assert_eq!(
            *bindings.get(Target::LeftTrigger).unwrap(),
            InputSource::Key(KeyCode::KEY_LEFTSHIFT)
        );
        assert_eq!(
            *bindings.get(Target::RightTrigger).unwrap(),
            InputSource::MOUSE_RIGHT
        );
    }

    #[test]
    fn sanitize_clamps_out_of_range_values() {
        let mut profile = Profile::default();
        profile.movement.deadzone = 0.99;
        profile.movement.curve = f32::NAN;
        profile.mouse.smoothing = 0.0;
        profile.mouse.max_speed = 9.0;
        profile.sanitize();
        assert!(profile.movement.deadzone <= 0.9);
        assert_eq!(profile.movement.curve, 1.0);
        assert!(profile.mouse.smoothing >= 0.05);
        assert!(profile.mouse.max_speed <= 1.0);
    }

    #[test]
    fn profile_files_save_and_load() {
        let dir = std::env::temp_dir().join(format!("wuwa-bridge-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut profile = Profile {
            name: "Test Profile".to_string(),
            ..Default::default()
        };
        profile.mouse.sensitivity_x = 0.02;
        let path = dir.join("test-profile.toml");
        save_profile(&path, &profile).unwrap();
        let loaded = load_profile(&path).unwrap();
        assert_eq!(loaded, profile);
        let listed = list_profiles_in(&dir);
        assert_eq!(listed.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ensure_default_profile_creates_one_when_empty() {
        let dir = std::env::temp_dir().join(format!("wuwa-bridge-default-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let profiles = ensure_default_profile(&dir);
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].1.name, DEFAULT_PROFILE_NAME);
        assert!(profiles[0].0.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn profile_stem_is_safe() {
        assert_eq!(profile_file_stem("Wuthering Waves"), "wuthering-waves");
        assert_eq!(profile_file_stem("../../etc/passwd"), "etc-passwd");
        assert_eq!(profile_file_stem("!!!"), "profile");
    }
}
