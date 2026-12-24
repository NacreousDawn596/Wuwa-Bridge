//! Minimal SDL3 bindings used for device detection and the controller tester.
//!
//! This is the same library scrcpy links against, so "SDL sees the gamepad as an
//! SDL gamepad" is exactly the condition scrcpy's `--gamepad=uhid` needs.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const SDL_INIT_GAMEPAD: u32 = 0x0000_2000;
pub const SDL_INIT_EVENTS: u32 = 0x0000_4000;

pub const AXIS_LEFTX: c_int = 0;
pub const AXIS_LEFTY: c_int = 1;
pub const AXIS_RIGHTX: c_int = 2;
pub const AXIS_RIGHTY: c_int = 3;
pub const AXIS_LEFT_TRIGGER: c_int = 4;
pub const AXIS_RIGHT_TRIGGER: c_int = 5;
pub const AXIS_COUNT: c_int = 6;

pub const BUTTON_SOUTH: c_int = 0;
pub const BUTTON_EAST: c_int = 1;
pub const BUTTON_WEST: c_int = 2;
pub const BUTTON_NORTH: c_int = 3;
pub const BUTTON_BACK: c_int = 4;
pub const BUTTON_GUIDE: c_int = 5;
pub const BUTTON_START: c_int = 6;
pub const BUTTON_LEFT_STICK: c_int = 7;
pub const BUTTON_RIGHT_STICK: c_int = 8;
pub const BUTTON_LEFT_SHOULDER: c_int = 9;
pub const BUTTON_RIGHT_SHOULDER: c_int = 10;
pub const BUTTON_DPAD_UP: c_int = 11;
pub const BUTTON_DPAD_DOWN: c_int = 12;
pub const BUTTON_DPAD_LEFT: c_int = 13;
pub const BUTTON_DPAD_RIGHT: c_int = 14;
pub const BUTTON_COUNT: c_int = 15;

pub const BUTTON_NAMES: [&str; 15] = [
    "A", "B", "X", "Y", "Back", "Guide", "Start", "L3", "R3", "LB", "RB", "D-Up", "D-Down",
    "D-Left", "D-Right",
];
pub const AXIS_NAMES: [&str; 6] = ["LX", "LY", "RX", "RY", "LT", "RT"];

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SdlGuid {
    pub data: [u8; 16],
}

#[repr(C)]
pub struct SdlGamepad {
    _private: [u8; 0],
}

extern "C" {
    fn SDL_SetHint(name: *const c_char, value: *const c_char) -> bool;
    fn SDL_Init(flags: u32) -> bool;
    fn SDL_Quit();
    fn SDL_GetError() -> *const c_char;
    fn SDL_free(ptr: *mut c_void);
    fn SDL_GetJoysticks(count: *mut c_int) -> *mut i32;
    fn SDL_GetJoystickNameForID(id: i32) -> *const c_char;
    fn SDL_GetJoystickGUIDForID(id: i32) -> SdlGuid;
    fn SDL_GetJoystickVendorForID(id: i32) -> u16;
    fn SDL_GetJoystickProductForID(id: i32) -> u16;
    fn SDL_GUIDToString(guid: SdlGuid, buffer: *mut c_char, size: c_int);
    fn SDL_StringToGUID(string: *const c_char) -> SdlGuid;
    fn SDL_IsGamepad(id: i32) -> bool;
    fn SDL_GetGamepadNameForID(id: i32) -> *const c_char;
    fn SDL_GetGamepadTypeForID(id: i32) -> c_int;
    fn SDL_GetGamepadMappingForID(id: i32) -> *mut c_char;
    fn SDL_GetGamepadMappingForGUID(guid: SdlGuid) -> *mut c_char;
    fn SDL_AddGamepadMapping(mapping: *const c_char) -> c_int;
    fn SDL_OpenGamepad(id: i32) -> *mut SdlGamepad;
    fn SDL_CloseGamepad(gamepad: *mut SdlGamepad);
    fn SDL_GetGamepadName(gamepad: *mut SdlGamepad) -> *const c_char;
    fn SDL_GetGamepadType(gamepad: *mut SdlGamepad) -> c_int;
    fn SDL_GetGamepadMapping(gamepad: *mut SdlGamepad) -> *mut c_char;
    fn SDL_GamepadHasAxis(gamepad: *mut SdlGamepad, axis: c_int) -> bool;
    fn SDL_GamepadHasButton(gamepad: *mut SdlGamepad, button: c_int) -> bool;
    fn SDL_GetGamepadAxis(gamepad: *mut SdlGamepad, axis: c_int) -> i16;
    fn SDL_GetGamepadButton(gamepad: *mut SdlGamepad, button: c_int) -> bool;
    fn SDL_UpdateGamepads();
    fn SDL_PumpEvents();
}

static INITIALIZED: AtomicBool = AtomicBool::new(false);
static INIT_LOCK: Mutex<()> = Mutex::new(());

fn cstr_to_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

/// Initialize SDL's gamepad subsystem. Safe to call repeatedly.
pub fn init() -> Result<(), String> {
    if INITIALIZED.load(Ordering::SeqCst) {
        return Ok(());
    }
    let _guard = INIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if INITIALIZED.load(Ordering::SeqCst) {
        return Ok(());
    }
    // SDL catches SIGINT/SIGTERM on init to turn them into SDL quit events.
    // This app runs eframe's own event loop, which never sees those events,
    // so the handlers would silently swallow SIGTERM. Keep the default
    // disposition instead.
    let hint = CString::new("SDL_NO_SIGNAL_HANDLERS").expect("static hint name");
    let value = CString::new("1").expect("static hint value");
    unsafe { SDL_SetHint(hint.as_ptr(), value.as_ptr()) };
    let ok = unsafe { SDL_Init(SDL_INIT_GAMEPAD | SDL_INIT_EVENTS) };
    if !ok {
        return Err(format!("SDL_Init failed: {}", last_error()));
    }
    INITIALIZED.store(true, Ordering::SeqCst);
    Ok(())
}

pub fn is_initialized() -> bool {
    INITIALIZED.load(Ordering::SeqCst)
}

/// Shut SDL down again (used when the controller tester is closed).
pub fn shutdown() {
    let _guard = INIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if INITIALIZED.swap(false, Ordering::SeqCst) {
        unsafe { SDL_Quit() };
    }
}

pub fn last_error() -> String {
    unsafe { cstr_to_string(SDL_GetError()) }
}

pub fn guid_to_string(guid: SdlGuid) -> String {
    let mut buf = [0i8; 33];
    unsafe { SDL_GUIDToString(guid, buf.as_mut_ptr() as *mut c_char, buf.len() as c_int) };
    let c = unsafe { CStr::from_ptr(buf.as_ptr() as *const c_char) };
    c.to_string_lossy().into_owned()
}

pub fn string_to_guid(text: &str) -> Option<SdlGuid> {
    let c = CString::new(text).ok()?;
    let guid = unsafe { SDL_StringToGUID(c.as_ptr()) };
    if guid.data.iter().all(|b| *b == 0) {
        None
    } else {
        Some(guid)
    }
}

pub fn add_mapping(mapping: &str) -> Result<(), String> {
    let c = CString::new(mapping).map_err(|_| "mapping contains NUL byte".to_string())?;
    let result = unsafe { SDL_AddGamepadMapping(c.as_ptr()) };
    if result < 0 {
        Err(format!("SDL_AddGamepadMapping failed: {}", last_error()))
    } else {
        Ok(())
    }
}

pub fn mapping_for_guid(guid_hex: &str) -> Option<String> {
    let guid = string_to_guid(guid_hex)?;
    let ptr = unsafe { SDL_GetGamepadMappingForGUID(guid) };
    if ptr.is_null() {
        return None;
    }
    let text = cstr_to_string(ptr);
    unsafe { SDL_free(ptr as *mut c_void) };
    Some(text)
}

pub fn update() {
    unsafe {
        SDL_PumpEvents();
        SDL_UpdateGamepads();
    }
}

pub fn gamepad_type_name(kind: c_int) -> &'static str {
    match kind {
        0 => "unknown",
        1 => "standard",
        2 => "xbox360",
        3 => "xboxone",
        4 => "ps3",
        5 => "ps4",
        6 => "ps5",
        7 => "switch-pro",
        8 => "joycon-left",
        9 => "joycon-right",
        10 => "joycon-pair",
        11 => "gamecube",
        12 => "steam",
        _ => "?",
    }
}

#[derive(Clone, Debug)]
pub struct JoystickInfo {
    pub id: i32,
    pub name: String,
    pub guid: String,
    pub vendor: u16,
    pub product: u16,
    pub is_gamepad: bool,
    pub gamepad_name: String,
    pub gamepad_type: &'static str,
    pub mapping: Option<String>,
}

pub fn list_joysticks() -> Vec<JoystickInfo> {
    let mut out = Vec::new();
    if init().is_err() {
        return out;
    }
    let mut count: c_int = 0;
    let ids = unsafe { SDL_GetJoysticks(&mut count) };
    if ids.is_null() {
        return out;
    }
    for i in 0..count.max(0) as usize {
        let id = unsafe { *ids.add(i) };
        let is_gamepad = unsafe { SDL_IsGamepad(id) };
        let mapping = if is_gamepad {
            let ptr = unsafe { SDL_GetGamepadMappingForID(id) };
            if ptr.is_null() {
                None
            } else {
                let text = cstr_to_string(ptr);
                unsafe { SDL_free(ptr as *mut c_void) };
                Some(text)
            }
        } else {
            None
        };
        out.push(JoystickInfo {
            id,
            name: unsafe { cstr_to_string(SDL_GetJoystickNameForID(id)) },
            guid: guid_to_string(unsafe { SDL_GetJoystickGUIDForID(id) }),
            vendor: unsafe { SDL_GetJoystickVendorForID(id) },
            product: unsafe { SDL_GetJoystickProductForID(id) },
            is_gamepad,
            gamepad_name: unsafe { cstr_to_string(SDL_GetGamepadNameForID(id)) },
            gamepad_type: gamepad_type_name(unsafe { SDL_GetGamepadTypeForID(id) }),
            mapping,
        });
    }
    if !ids.is_null() {
        unsafe { SDL_free(ids as *mut c_void) };
    }
    out
}

/// An opened SDL gamepad. Closed on drop.
pub struct Gamepad {
    raw: *mut SdlGamepad,
    pub id: i32,
}

impl Gamepad {
    pub fn open(id: i32) -> Result<Self, String> {
        init()?;
        let raw = unsafe { SDL_OpenGamepad(id) };
        if raw.is_null() {
            Err(format!("SDL_OpenGamepad({id}) failed: {}", last_error()))
        } else {
            Ok(Self { raw, id })
        }
    }

    pub fn name(&self) -> String {
        unsafe { cstr_to_string(SDL_GetGamepadName(self.raw)) }
    }

    pub fn gamepad_type(&self) -> &'static str {
        gamepad_type_name(unsafe { SDL_GetGamepadType(self.raw) })
    }

    pub fn mapping(&self) -> String {
        let ptr = unsafe { SDL_GetGamepadMapping(self.raw) };
        if ptr.is_null() {
            return String::new();
        }
        let text = cstr_to_string(ptr);
        unsafe { SDL_free(ptr as *mut c_void) };
        text
    }

    pub fn has_axis(&self, axis: c_int) -> bool {
        unsafe { SDL_GamepadHasAxis(self.raw, axis) }
    }

    pub fn axis(&self, axis: c_int) -> i16 {
        unsafe { SDL_GetGamepadAxis(self.raw, axis) }
    }

    pub fn has_button(&self, button: c_int) -> bool {
        unsafe { SDL_GamepadHasButton(self.raw, button) }
    }

    pub fn button(&self, button: c_int) -> bool {
        unsafe { SDL_GetGamepadButton(self.raw, button) }
    }
}

impl Drop for Gamepad {
    fn drop(&mut self) {
        unsafe { SDL_CloseGamepad(self.raw) };
    }
}
