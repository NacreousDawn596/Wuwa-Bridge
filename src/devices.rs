//! Read-only discovery of `/dev/input/event*` through sysfs.
//!
//! Reading sysfs works without permission on the event node itself, so the UI can
//! always list devices (name, vendor, product, capabilities) and explain when a
//! device cannot be opened for capture.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::gamepad::DEVICE_NAME;

#[derive(Clone, Debug, Default)]
pub struct InputDeviceInfo {
    /// Kernel event node name, e.g. `event4`.
    pub event_node: String,
    /// `/dev/input/event4`
    pub dev_path: PathBuf,
    /// `/sys/devices/.../inputN`
    pub syspath: String,
    pub name: String,
    pub phys: String,
    pub uniq: String,
    pub bus: u16,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
    pub is_keyboard: bool,
    pub is_mouse: bool,
    pub is_gamepad: bool,
    pub is_touchpad: bool,
    /// True when the event node can be opened read-only by this process.
    pub readable: bool,
    /// True for devices created by uinput (in particular our own virtual gamepad).
    pub is_virtual: bool,
    pub key_count: usize,
    pub abs_count: usize,
    pub rel_count: usize,
}

impl InputDeviceInfo {
    pub fn is_our_gamepad(&self) -> bool {
        self.name == DEVICE_NAME
    }

    /// Short label for lists: `event4  AT Translated Set 2 keyboard`.
    pub fn label(&self) -> String {
        format!("{}  {}", self.event_node, self.name)
    }
}

fn read_trim(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn read_u16(path: impl AsRef<Path>) -> u16 {
    read_trim(path)
        .and_then(|s| u16::from_str_radix(s.trim_start_matches("0x"), 16).ok())
        .unwrap_or(0)
}

/// Linux sysfs capability bitmaps are printed as whitespace separated hex words,
/// most significant word first. Returns the indices of every set bit.
pub fn bitmap_set_bits(text: &str) -> Vec<u32> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut bits = Vec::new();
    for (word_index, word) in words.iter().rev().enumerate() {
        let Ok(value) = u64::from_str_radix(word, 16) else {
            continue;
        };
        for bit in 0..64u32 {
            if value & (1u64 << bit) != 0 {
                bits.push(word_index as u32 * 64 + bit);
            }
        }
    }
    bits
}

pub fn bitmap_has(text: &str, bit: u32) -> bool {
    bitmap_set_bits(text).contains(&bit)
}

fn minor_of(rdev: u64) -> u32 {
    ((rdev & 0xff) | ((rdev >> 12) & 0xffff_ff00)) as u32
}

fn udev_props(minor: u32) -> String {
    fs::read_to_string(format!("/run/udev/data/c13:{minor}")).unwrap_or_default()
}

fn prop_is_one(props: &str, key: &str) -> bool {
    let needle = format!("E:{key}=1");
    props.lines().any(|line| line.trim() == needle)
}

const KEY_A: u32 = 30;
const KEY_Z: u32 = 44;
const KEY_LEFTCTRL: u32 = 29;
const REL_X: u32 = 0;
const REL_Y: u32 = 1;
const BTN_LEFT: u32 = 0x110;
const BTN_JOYSTICK: u32 = 0x120;
const BTN_GAMEPAD: u32 = 0x130;
const ABS_X: u32 = 0;
const ABS_Y: u32 = 1;

fn has_gamepad_buttons(keys: &[u32]) -> bool {
    keys.iter().any(|code| {
        (*code >= BTN_JOYSTICK && *code < BTN_GAMEPAD)
            || (*code >= BTN_GAMEPAD && *code <= 0x13f)
            || (*code >= 0x2c0 && *code <= 0x2cf)
    })
}

pub fn list_input_devices() -> Vec<InputDeviceInfo> {
    let mut devices = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/input") else {
        return devices;
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(event_node) = file_name.to_str().map(str::to_string) else {
            continue;
        };
        if !event_node.starts_with("event") {
            continue;
        }
        let event_dir = entry.path();
        let device_dir = event_dir.join("device");
        let syspath = fs::canonicalize(&device_dir)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();

        let name = read_trim(device_dir.join("name")).unwrap_or_default();
        let phys = read_trim(device_dir.join("phys")).unwrap_or_default();
        let uniq = read_trim(device_dir.join("uniq")).unwrap_or_default();
        let id_dir = device_dir.join("id");
        let bus = read_u16(id_dir.join("bustype"));
        let vendor = read_u16(id_dir.join("vendor"));
        let product = read_u16(id_dir.join("product"));
        let version = read_u16(id_dir.join("version"));

        let caps_key = read_trim(device_dir.join("capabilities/key")).unwrap_or_default();
        let caps_abs = read_trim(device_dir.join("capabilities/abs")).unwrap_or_default();
        let caps_rel = read_trim(device_dir.join("capabilities/rel")).unwrap_or_default();
        let keys = bitmap_set_bits(&caps_key);
        let abs = bitmap_set_bits(&caps_abs);
        let rel = bitmap_set_bits(&caps_rel);

        let dev_path = PathBuf::from("/dev/input").join(&event_node);
        let (readable, minor) = match fs::metadata(&dev_path) {
            Ok(meta) => (fs::File::open(&dev_path).is_ok(), minor_of(meta.rdev())),
            Err(_) => (false, 0),
        };
        let props = udev_props(minor);

        let is_gamepad = if props.contains("ID_INPUT_JOYSTICK") {
            prop_is_one(&props, "ID_INPUT_JOYSTICK")
        } else {
            has_gamepad_buttons(&keys) && abs.contains(&ABS_X) && abs.contains(&ABS_Y)
        };
        let is_mouse = if props.contains("ID_INPUT_MOUSE") {
            prop_is_one(&props, "ID_INPUT_MOUSE")
        } else {
            rel.contains(&REL_X) && rel.contains(&REL_Y) && keys.contains(&BTN_LEFT)
        };
        let is_keyboard = if props.contains("ID_INPUT_KEYBOARD") {
            prop_is_one(&props, "ID_INPUT_KEYBOARD")
        } else {
            keys.contains(&KEY_A) && keys.contains(&KEY_Z)
        };
        let is_touchpad = prop_is_one(&props, "ID_INPUT_TOUCHPAD");

        let is_virtual = syspath.contains("/devices/virtual/input/") || name == DEVICE_NAME;

        devices.push(InputDeviceInfo {
            event_node,
            dev_path,
            syspath,
            name,
            phys,
            uniq,
            bus,
            vendor,
            product,
            version,
            is_keyboard,
            is_mouse,
            is_gamepad,
            is_touchpad,
            readable,
            is_virtual,
            key_count: keys.len(),
            abs_count: abs.len(),
            rel_count: rel.len(),
        });
    }
    devices.sort_by_key(|a| event_sort_key(&a.event_node));
    devices
}

fn event_sort_key(node: &str) -> u32 {
    node.trim_start_matches("event").parse().unwrap_or(u32::MAX)
}

/// Devices that are useful as keyboard, mouse or touchpad input sources.
/// Virtual devices and our own gamepad are never offered.
pub fn capture_candidates(devices: &[InputDeviceInfo]) -> Vec<&InputDeviceInfo> {
    devices
        .iter()
        .filter(|d| {
            !d.is_virtual && !d.is_our_gamepad() && (d.is_keyboard || d.is_mouse || d.is_touchpad)
        })
        .collect()
}

/// Keys that must not be used as a capture source shortcut (kept for docs/UI hints).
/// Letter chords (not F-keys) so they never trigger a VT/TTY switch or a
/// desktop function-key shortcut.
pub const EMERGENCY_COMBO_LABEL: &str = "CTRL+ALT+X";
const KEY_RIGHTALT: u32 = 100;
const KEY_P: u32 = 25;
const KEY_X: u32 = 45;
pub const EMERGENCY_KEYS: [u16; 3] = [KEY_LEFTCTRL as u16, KEY_RIGHTALT as u16, KEY_X as u16];

/// Toggles pause: releases the grabs so the desktop works while capture stays
/// alive (virtual gamepad neutral, scrcpy keeps its pad); press again or use
/// the UI resume button to re-grab.
pub const PAUSE_COMBO_LABEL: &str = "CTRL+ALT+P";
pub const PAUSE_KEYS: [u16; 3] = [KEY_LEFTCTRL as u16, KEY_RIGHTALT as u16, KEY_P as u16];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_word_bitmap() {
        // bits 1 and 2
        assert_eq!(bitmap_set_bits("6"), vec![1, 2]);
        assert!(bitmap_has("6", 1));
        assert!(!bitmap_has("6", 3));
    }

    #[test]
    fn parses_multi_word_bitmap_high_word_first() {
        // high word = 1 -> bit 64, low word = 0x6 -> bits 1 and 2
        let bits = bitmap_set_bits("1 6");
        assert_eq!(bits, vec![1, 2, 64]);
        assert!(bitmap_has("1 6", 64));
        assert!(!bitmap_has("1 6", 65));
    }

    #[test]
    fn empty_bitmap() {
        assert!(bitmap_set_bits("").is_empty());
        assert!(bitmap_set_bits("0").is_empty());
    }

    #[test]
    fn minor_decoding() {
        // event0 is char 13:64
        assert_eq!(minor_of(64), 64);
        // (13 << 8) | 64
        assert_eq!(minor_of((13 << 8) | 64), 64);
    }

    #[test]
    fn capture_candidates_include_touchpads_and_skip_virtual_devices() {
        let keyboard = InputDeviceInfo {
            event_node: "event0".to_string(),
            is_keyboard: true,
            ..Default::default()
        };
        let mouse = InputDeviceInfo {
            event_node: "event1".to_string(),
            is_mouse: true,
            ..Default::default()
        };
        let touchpad = InputDeviceInfo {
            event_node: "event2".to_string(),
            is_touchpad: true,
            ..Default::default()
        };
        let virtual_touchpad = InputDeviceInfo {
            event_node: "event3".to_string(),
            is_touchpad: true,
            is_virtual: true,
            ..Default::default()
        };
        let devices = vec![keyboard, mouse, touchpad, virtual_touchpad];
        let nodes: Vec<&str> = capture_candidates(&devices)
            .into_iter()
            .map(|d| d.event_node.as_str())
            .collect();
        assert_eq!(nodes, vec!["event0", "event1", "event2"]);
    }
}
