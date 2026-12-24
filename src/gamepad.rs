//! Virtual Xbox-style gamepad exposed to the kernel through Linux uinput.
//!
//! Layout (matches what SDL 3.4 derives for a non-Sony Linux gamepad):
//!
//! | evdev code          | SDL joystick index | SDL gamepad control |
//! |---------------------|--------------------|---------------------|
//! | BTN_SOUTH  (0x130)  | b0                 | a                   |
//! | BTN_EAST   (0x131)  | b1                 | b                   |
//! | BTN_NORTH  (0x133)  | b2                 | x                   |
//! | BTN_WEST   (0x134)  | b3                 | y                   |
//! | BTN_TL     (0x136)  | b4                 | leftshoulder        |
//! | BTN_TR     (0x137)  | b5                 | rightshoulder       |
//! | BTN_TL2    (0x138)  | b6                 | (digital trigger)   |
//! | BTN_TR2    (0x139)  | b7                 | (digital trigger)   |
//! | BTN_SELECT (0x13a)  | b8                 | back                |
//! | BTN_START  (0x13b)  | b9                 | start               |
//! | BTN_MODE   (0x13c)  | b10                | guide               |
//! | BTN_THUMBL (0x13d)  | b11                | leftstick           |
//! | BTN_THUMBR (0x13e)  | b12                | rightstick          |
//! | ABS_X/Y    (0,1)    | a0, a1             | leftx, lefty        |
//! | ABS_Z      (2)      | a2                 | lefttrigger         |
//! | ABS_RX/RY  (3,4)    | a3, a4             | rightx, righty      |
//! | ABS_RZ     (5)      | a5                 | righttrigger        |
//! | ABS_HAT0X/Y         | hat 0              | dpad                |

use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use evdev::uinput::VirtualDevice;
use evdev::{
    AbsInfo, AbsoluteAxisCode, AttributeSet, BusType, EventType, InputEvent, InputId, KeyCode,
    UinputAbsSetup,
};

pub const DEVICE_NAME: &str = "WuWa Bridge Virtual Gamepad";

/// pid.codes vendor id (shared by open-source USB projects) - deliberately not a real
/// controller vendor so SDL never applies an unrelated built-in mapping database entry.
pub const VENDOR_ID: u16 = 0x1209;
pub const PRODUCT_ID: u16 = 0x5757;
pub const VERSION: u16 = 0x0100;
pub const BUS: u16 = 0x0003; // BUS_USB

pub const STICK_MIN: i32 = -32768;
pub const STICK_MAX: i32 = 32767;
pub const TRIGGER_MAX: i32 = 32767;

pub const SDL_MAPPING_ENV: &str = "SDL_GAMECONTROLLERCONFIG";

/// Logical gamepad outputs. Index = bit position inside [`GamepadState::buttons`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Target {
    A,
    B,
    X,
    Y,
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
    Back,
    Start,
    Guide,
    LeftStick,
    RightStick,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
}

impl Target {
    pub const ALL: [Target; 17] = [
        Target::A,
        Target::B,
        Target::X,
        Target::Y,
        Target::LeftBumper,
        Target::RightBumper,
        Target::LeftTrigger,
        Target::RightTrigger,
        Target::Back,
        Target::Start,
        Target::Guide,
        Target::LeftStick,
        Target::RightStick,
        Target::DPadUp,
        Target::DPadDown,
        Target::DPadLeft,
        Target::DPadRight,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn is_trigger(self) -> bool {
        matches!(self, Target::LeftTrigger | Target::RightTrigger)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Target::A => "A",
            Target::B => "B",
            Target::X => "X",
            Target::Y => "Y",
            Target::LeftBumper => "LB",
            Target::RightBumper => "RB",
            Target::LeftTrigger => "LT",
            Target::RightTrigger => "RT",
            Target::Back => "Back",
            Target::Start => "Start",
            Target::Guide => "Guide",
            Target::LeftStick => "L3",
            Target::RightStick => "R3",
            Target::DPadUp => "D-Pad Up",
            Target::DPadDown => "D-Pad Down",
            Target::DPadLeft => "D-Pad Left",
            Target::DPadRight => "D-Pad Right",
        }
    }

    /// evdev key code used for the 15 digital targets. Triggers and the D-Pad are
    /// emitted as axes instead (see [`VirtualGamepad::diff_events`]).
    pub const fn evdev_button(self) -> Option<KeyCode> {
        Some(match self {
            Target::A => KeyCode::BTN_SOUTH,
            Target::B => KeyCode::BTN_EAST,
            Target::X => KeyCode::BTN_NORTH,
            Target::Y => KeyCode::BTN_WEST,
            Target::LeftBumper => KeyCode::BTN_TL,
            Target::RightBumper => KeyCode::BTN_TR,
            Target::Back => KeyCode::BTN_SELECT,
            Target::Start => KeyCode::BTN_START,
            Target::Guide => KeyCode::BTN_MODE,
            Target::LeftStick => KeyCode::BTN_THUMBL,
            Target::RightStick => KeyCode::BTN_THUMBR,
            Target::LeftTrigger
            | Target::RightTrigger
            | Target::DPadUp
            | Target::DPadDown
            | Target::DPadLeft
            | Target::DPadRight => return None,
        })
    }
}

/// Complete controller state. Stick values are -1.0..=1.0 (Y positive = down, like
/// evdev/SDL), triggers are 0.0..=1.0, buttons is a bitmask over [`Target::index`].
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct GamepadState {
    pub left: [f32; 2],
    pub right: [f32; 2],
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub buttons: u32,
}

impl GamepadState {
    pub const fn neutral() -> Self {
        Self {
            left: [0.0, 0.0],
            right: [0.0, 0.0],
            left_trigger: 0.0,
            right_trigger: 0.0,
            buttons: 0,
        }
    }

    pub fn set(&mut self, target: Target, pressed: bool) {
        match target {
            Target::LeftTrigger => self.left_trigger = if pressed { 1.0 } else { 0.0 },
            Target::RightTrigger => self.right_trigger = if pressed { 1.0 } else { 0.0 },
            _ => {
                let bit = 1u32 << target.index();
                if pressed {
                    self.buttons |= bit;
                } else {
                    self.buttons &= !bit;
                }
            }
        }
    }

    pub fn is_pressed(&self, target: Target) -> bool {
        match target {
            Target::LeftTrigger => self.left_trigger >= 0.5,
            Target::RightTrigger => self.right_trigger >= 0.5,
            _ => self.buttons & (1u32 << target.index()) != 0,
        }
    }

    pub fn clear_buttons(&mut self) {
        self.buttons = 0;
    }

    pub fn sanitize(&mut self) {
        fn axis(value: f32) -> f32 {
            if value.is_finite() {
                value.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        }
        fn trigger(value: f32) -> f32 {
            if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                0.0
            }
        }
        self.left = [axis(self.left[0]), axis(self.left[1])];
        self.right = [axis(self.right[0]), axis(self.right[1])];
        self.left_trigger = trigger(self.left_trigger);
        self.right_trigger = trigger(self.right_trigger);
    }
}

pub fn stick_to_raw(value: f32) -> i32 {
    if !value.is_finite() {
        return 0;
    }
    let value = value.clamp(-1.0, 1.0);
    if value < 0.0 {
        (value * 32768.0).round() as i32
    } else {
        (value * 32767.0).round() as i32
    }
}

pub fn trigger_to_raw(value: f32) -> i32 {
    if !value.is_finite() {
        return 0;
    }
    (value.clamp(0.0, 1.0) * TRIGGER_MAX as f32).round() as i32
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// SDL joystick GUID of the virtual gamepad, with the CRC field zeroed as SDL
/// expects inside mapping strings (CRC is derived from the device name at runtime).
pub fn guid_string() -> String {
    let mut bytes = [0u8; 16];
    bytes[0..2].copy_from_slice(&BUS.to_le_bytes());
    bytes[4..6].copy_from_slice(&VENDOR_ID.to_le_bytes());
    bytes[8..10].copy_from_slice(&PRODUCT_ID.to_le_bytes());
    bytes[12..14].copy_from_slice(&VERSION.to_le_bytes());
    hex(&bytes)
}

/// Explicit SDL gamepad mapping for the virtual gamepad. Passed to scrcpy through
/// `SDL_GAMECONTROLLERCONFIG` so detection never depends on SDL's heuristics.
pub fn sdl_mapping_string() -> String {
    format!(
        "{guid},{name},a:b0,b:b1,x:b2,y:b3,back:b8,guide:b10,start:b9,leftstick:b11,rightstick:b12,\
         leftshoulder:b4,rightshoulder:b5,dpup:h0.1,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,leftx:a0,\
         lefty:a1,lefttrigger:a2,rightx:a3,righty:a4,righttrigger:a5,",
        guid = guid_string(),
        name = DEVICE_NAME,
    )
}

fn push_abs(events: &mut Vec<InputEvent>, code: AbsoluteAxisCode, previous: i32, next: i32) {
    if previous != next {
        events.push(InputEvent::new(EventType::ABSOLUTE.0, code.0, next));
    }
}

fn push_key(events: &mut Vec<InputEvent>, code: KeyCode, pressed: bool, was_pressed: bool) {
    if pressed != was_pressed {
        events.push(InputEvent::new(
            EventType::KEY.0,
            code.0,
            if pressed { 1 } else { 0 },
        ));
    }
}

fn hat(state: &GamepadState) -> (i32, i32) {
    let pressed = |t| if state.is_pressed(t) { 1 } else { 0 };
    let x = pressed(Target::DPadRight) - pressed(Target::DPadLeft);
    let y = pressed(Target::DPadDown) - pressed(Target::DPadUp);
    (x, y)
}

fn diff_events(previous: &GamepadState, next: &GamepadState) -> Vec<InputEvent> {
    let mut events = Vec::with_capacity(32);

    push_abs(
        &mut events,
        AbsoluteAxisCode::ABS_X,
        stick_to_raw(previous.left[0]),
        stick_to_raw(next.left[0]),
    );
    push_abs(
        &mut events,
        AbsoluteAxisCode::ABS_Y,
        stick_to_raw(previous.left[1]),
        stick_to_raw(next.left[1]),
    );
    push_abs(
        &mut events,
        AbsoluteAxisCode::ABS_RX,
        stick_to_raw(previous.right[0]),
        stick_to_raw(next.right[0]),
    );
    push_abs(
        &mut events,
        AbsoluteAxisCode::ABS_RY,
        stick_to_raw(previous.right[1]),
        stick_to_raw(next.right[1]),
    );
    push_abs(
        &mut events,
        AbsoluteAxisCode::ABS_Z,
        trigger_to_raw(previous.left_trigger),
        trigger_to_raw(next.left_trigger),
    );
    push_abs(
        &mut events,
        AbsoluteAxisCode::ABS_RZ,
        trigger_to_raw(previous.right_trigger),
        trigger_to_raw(next.right_trigger),
    );

    let (prev_hx, prev_hy) = hat(previous);
    let (next_hx, next_hy) = hat(next);
    push_abs(&mut events, AbsoluteAxisCode::ABS_HAT0X, prev_hx, next_hx);
    push_abs(&mut events, AbsoluteAxisCode::ABS_HAT0Y, prev_hy, next_hy);

    for target in Target::ALL {
        if let Some(code) = target.evdev_button() {
            push_key(
                &mut events,
                code,
                next.is_pressed(target),
                previous.is_pressed(target),
            );
        }
    }

    // Digital trigger buttons mirror the analog triggers (pressed at half travel).
    push_key(
        &mut events,
        KeyCode::BTN_TL2,
        next.is_pressed(Target::LeftTrigger),
        previous.is_pressed(Target::LeftTrigger),
    );
    push_key(
        &mut events,
        KeyCode::BTN_TR2,
        next.is_pressed(Target::RightTrigger),
        previous.is_pressed(Target::RightTrigger),
    );

    events
}

/// Owns the uinput device. Dropping it emits a neutral state and destroys the device.
pub struct VirtualGamepad {
    device: VirtualDevice,
    last: GamepadState,
    syspath: PathBuf,
}

impl VirtualGamepad {
    pub fn create() -> io::Result<Self> {
        let mut keys = AttributeSet::<KeyCode>::new();
        for target in Target::ALL {
            if let Some(code) = target.evdev_button() {
                keys.insert(code);
            }
        }
        keys.insert(KeyCode::BTN_TL2);
        keys.insert(KeyCode::BTN_TR2);

        let stick = |code: AbsoluteAxisCode| {
            UinputAbsSetup::new(code, AbsInfo::new(0, STICK_MIN, STICK_MAX, 0, 0, 0))
        };
        let trigger = |code: AbsoluteAxisCode| {
            UinputAbsSetup::new(code, AbsInfo::new(0, 0, TRIGGER_MAX, 0, 0, 0))
        };
        let hat_axis =
            |code: AbsoluteAxisCode| UinputAbsSetup::new(code, AbsInfo::new(0, -1, 1, 0, 0, 0));

        let mut device = VirtualDevice::builder()?
            .name(DEVICE_NAME)
            .input_id(InputId::new(
                BusType::BUS_USB,
                VENDOR_ID,
                PRODUCT_ID,
                VERSION,
            ))
            .with_keys(&keys)?
            .with_absolute_axis(&stick(AbsoluteAxisCode::ABS_X))?
            .with_absolute_axis(&stick(AbsoluteAxisCode::ABS_Y))?
            .with_absolute_axis(&trigger(AbsoluteAxisCode::ABS_Z))?
            .with_absolute_axis(&stick(AbsoluteAxisCode::ABS_RX))?
            .with_absolute_axis(&stick(AbsoluteAxisCode::ABS_RY))?
            .with_absolute_axis(&trigger(AbsoluteAxisCode::ABS_RZ))?
            .with_absolute_axis(&hat_axis(AbsoluteAxisCode::ABS_HAT0X))?
            .with_absolute_axis(&hat_axis(AbsoluteAxisCode::ABS_HAT0Y))?
            .build()?;

        let syspath = device.get_syspath()?;

        Ok(Self {
            device,
            last: GamepadState::neutral(),
            syspath,
        })
    }

    /// `/sys/devices/virtual/input/inputN`
    pub fn syspath(&self) -> &Path {
        &self.syspath
    }

    /// `/dev/input/eventN` belonging to this virtual device, if the kernel has
    /// already created the node.
    pub fn event_path(&self) -> Option<PathBuf> {
        let sysname = self.syspath.file_name()?.to_str()?;
        let class_dir = Path::new("/sys/class/input");
        let entries = std::fs::read_dir(class_dir).ok()?;
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_str()?;
            if !name.starts_with("event") {
                continue;
            }
            let device_link = entry.path().join("device");
            let Ok(target) = std::fs::canonicalize(&device_link) else {
                continue;
            };
            if target.file_name().and_then(|n| n.to_str()) == Some(sysname) {
                return Some(PathBuf::from("/dev/input").join(name));
            }
        }
        None
    }

    /// Push `state` to the kernel. Only changed values are emitted.
    pub fn apply(&mut self, state: &GamepadState) -> io::Result<()> {
        let mut next = *state;
        next.sanitize();
        let events = diff_events(&self.last, &next);
        self.last = next;
        if events.is_empty() {
            return Ok(());
        }
        self.device.emit(&events)
    }

    /// Neutralize every axis and release every button.
    pub fn release_all(&mut self) -> io::Result<()> {
        self.apply(&GamepadState::neutral())
    }

    pub fn last_state(&self) -> &GamepadState {
        &self.last
    }
}

impl Drop for VirtualGamepad {
    fn drop(&mut self) {
        let _ = self.release_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_matches_documented_layout() {
        assert_eq!(guid_string(), "03000000091200005757000000010000");
        assert_eq!(guid_string().len(), 32);
    }

    #[test]
    fn mapping_references_every_axis_and_button() {
        let mapping = sdl_mapping_string();
        assert!(mapping.starts_with(&guid_string()));
        assert!(mapping.contains(DEVICE_NAME));
        for field in [
            "a:b0",
            "b:b1",
            "x:b2",
            "y:b3",
            "back:b8",
            "guide:b10",
            "start:b9",
            "leftstick:b11",
            "rightstick:b12",
            "leftshoulder:b4",
            "rightshoulder:b5",
            "dpup:h0.1",
            "dpdown:h0.4",
            "dpleft:h0.8",
            "dpright:h0.2",
            "leftx:a0",
            "lefty:a1",
            "lefttrigger:a2",
            "rightx:a3",
            "righty:a4",
            "righttrigger:a5",
        ] {
            assert!(mapping.contains(field), "missing {field}");
        }
    }

    #[test]
    fn target_indices_are_stable() {
        for (i, t) in Target::ALL.iter().enumerate() {
            assert_eq!(t.index(), i);
        }
        assert_eq!(Target::A.index(), 0);
        assert_eq!(Target::DPadRight.index(), 16);
    }

    #[test]
    fn trigger_targets_use_analog_fields() {
        let mut s = GamepadState::neutral();
        s.set(Target::LeftTrigger, true);
        assert_eq!(s.left_trigger, 1.0);
        assert!(s.is_pressed(Target::LeftTrigger));
        assert_eq!(s.buttons, 0);
        s.set(Target::LeftTrigger, false);
        assert_eq!(s.left_trigger, 0.0);
        assert!(!s.is_pressed(Target::LeftTrigger));
    }

    #[test]
    fn raw_conversion_endpoints() {
        assert_eq!(stick_to_raw(-1.0), STICK_MIN);
        assert_eq!(stick_to_raw(0.0), 0);
        assert_eq!(stick_to_raw(1.0), STICK_MAX);
        assert_eq!(trigger_to_raw(0.0), 0);
        assert_eq!(trigger_to_raw(1.0), TRIGGER_MAX);
        assert_eq!(trigger_to_raw(0.5), 16384);
        assert_eq!(stick_to_raw(f32::NAN), 0);
        assert_eq!(stick_to_raw(7.0), STICK_MAX);
    }

    #[test]
    fn sanitize_clamps_and_drops_non_finite() {
        let mut s = GamepadState::neutral();
        s.left = [2.0, f32::NAN];
        s.right = [-3.0, f32::INFINITY];
        s.left_trigger = 9.0;
        s.right_trigger = -1.0;
        s.sanitize();
        assert_eq!(s.left, [1.0, 0.0]);
        assert_eq!(s.right, [-1.0, 0.0]);
        assert_eq!(s.left_trigger, 1.0);
        assert_eq!(s.right_trigger, 0.0);
    }

    #[test]
    fn diff_emits_only_changes_and_covers_all_capabilities() {
        let a = GamepadState::neutral();
        let mut b = GamepadState::neutral();
        b.left = [0.5, -0.5];
        b.right = [-1.0, 1.0];
        b.left_trigger = 1.0;
        b.right_trigger = 0.25;
        for t in Target::ALL {
            b.set(t, true);
        }
        // Opposing D-pad directions cancel in the hat, so release down/left.
        b.set(Target::DPadDown, false);
        b.set(Target::DPadLeft, false);
        let events = diff_events(&a, &b);

        let abs_codes: Vec<u16> = events
            .iter()
            .filter(|e| e.event_type() == EventType::ABSOLUTE)
            .map(|e| e.code())
            .collect();
        let key_codes: Vec<u16> = events
            .iter()
            .filter(|e| e.event_type() == EventType::KEY)
            .map(|e| e.code())
            .collect();

        for code in [
            AbsoluteAxisCode::ABS_X,
            AbsoluteAxisCode::ABS_Y,
            AbsoluteAxisCode::ABS_Z,
            AbsoluteAxisCode::ABS_RX,
            AbsoluteAxisCode::ABS_RY,
            AbsoluteAxisCode::ABS_RZ,
            AbsoluteAxisCode::ABS_HAT0X,
            AbsoluteAxisCode::ABS_HAT0Y,
        ] {
            assert!(abs_codes.contains(&code.0), "missing abs {}", code.0);
        }
        for code in [
            KeyCode::BTN_SOUTH,
            KeyCode::BTN_EAST,
            KeyCode::BTN_NORTH,
            KeyCode::BTN_WEST,
            KeyCode::BTN_TL,
            KeyCode::BTN_TR,
            KeyCode::BTN_TL2,
            KeyCode::BTN_TR2,
            KeyCode::BTN_SELECT,
            KeyCode::BTN_START,
            KeyCode::BTN_MODE,
            KeyCode::BTN_THUMBL,
            KeyCode::BTN_THUMBR,
        ] {
            assert!(key_codes.contains(&code.0), "missing key {}", code.0);
        }

        // No change -> no events at all.
        assert!(diff_events(&b, &b).is_empty());
    }

    #[test]
    fn dpad_hat_directions() {
        let mut s = GamepadState::neutral();
        s.set(Target::DPadUp, true);
        assert_eq!(hat(&s), (0, -1));
        s.set(Target::DPadUp, false);
        s.set(Target::DPadRight, true);
        s.set(Target::DPadDown, true);
        assert_eq!(hat(&s), (1, 1));
        // Opposing directions cancel.
        s.set(Target::DPadLeft, true);
        assert_eq!(hat(&s), (0, 1));
    }
}
