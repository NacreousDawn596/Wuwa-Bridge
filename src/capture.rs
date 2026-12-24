//! Exclusive keyboard/mouse capture and the real-time output loop.
//!
//! Capture only starts when the user explicitly asks for it. Every selected
//! device is opened and grabbed (`EVIOCGRAB`) on the calling thread so errors
//! are reported synchronously; on any failure nothing stays grabbed. The
//! worker thread then polls the devices without blocking, translates input at
//! a fixed tick rate, and writes the virtual gamepad.
//!
//! Emergency release: when the CTRL+ALT+X combination is seen it is consumed
//! *before* translation, every device is ungrabbed, the translator is reset
//! and the gamepad is neutralized. The same cleanup runs on stop, on device
//! loss and on errors. If the process dies, the kernel closes the file
//! descriptors, which releases the grab and destroys the virtual device.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use evdev::{
    AbsoluteAxisCode, Device, EventType, InputEvent, KeyCode, RelativeAxisCode, SynchronizationCode,
};

use crate::config::{MouseButton, Profile};
use crate::devices::{EMERGENCY_KEYS, PAUSE_KEYS};
use crate::gamepad::{GamepadState, VirtualGamepad};
use crate::translate::{InputFrame, Translator};

pub const DEFAULT_TICK_HZ: u32 = 250;
pub const MIN_TICK_HZ: u32 = 50;
pub const MAX_TICK_HZ: u32 = 500;
/// Rate at which live state is published for the GUI (it reads the fields
/// directly, so this is only an upper bound on how fresh the snapshot is).
const PUBLISH_INTERVAL: Duration = Duration::from_millis(8);

/// Touchpads report absolute positions in device units (about 12 units/mm on a
/// typical laptop); this gain brings them close to an 800 DPI mouse's relative
/// counts so the Mouse sensitivity sliders behave the same for both.
const TOUCHPAD_GAIN: f32 = 2.5;

/// Facts about a running (or finished) capture session, safe to read from the UI.
#[derive(Debug, Default)]
pub struct CaptureShared {
    running: AtomicBool,
    emergency: AtomicBool,
    /// True while capture runs with all devices released (pause chord).
    suspended: AtomicBool,
    resume_requested: AtomicBool,
    last_error: Mutex<Option<String>>,
    grabbed: Mutex<Vec<String>>,
    latest_state: Mutex<GamepadState>,
    latest_input: Mutex<InputFrame>,
    ticks: AtomicU64,
    measured_hz: AtomicU32,
}

impl CaptureShared {
    fn new() -> Self {
        Self::default()
    }

    pub fn running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn emergency_triggered(&self) -> bool {
        self.emergency.load(Ordering::SeqCst)
    }

    /// True while the worker is paused: devices released, gamepad neutral.
    pub fn suspended(&self) -> bool {
        self.suspended.load(Ordering::SeqCst)
    }

    /// Ask a suspended worker to grab the devices again. Returns false when
    /// capture is not paused.
    pub fn request_resume(&self) -> bool {
        if self.suspended.load(Ordering::SeqCst) {
            self.resume_requested.store(true, Ordering::SeqCst);
            true
        } else {
            false
        }
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn grabbed_devices(&self) -> Vec<String> {
        self.grabbed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn latest_state(&self) -> GamepadState {
        *self.latest_state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn latest_input(&self) -> InputFrame {
        self.latest_input
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn ticks(&self) -> u64 {
        self.ticks.load(Ordering::Relaxed)
    }

    pub fn measured_hz(&self) -> u32 {
        self.measured_hz.load(Ordering::Relaxed)
    }

    fn set_error(&self, message: String) {
        *self.last_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(message);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Grab the devices, translate input and drive the virtual gamepad.
    Output,
    /// Only observe events (no grab, no gamepad). Used for click-to-bind.
    Listen,
}

struct BoundDevice {
    device: Device,
    path: PathBuf,
    label: String,
    grabbed: bool,
}

impl BoundDevice {
    fn label_for(device: &Device, path: &Path) -> String {
        let name = device.name().unwrap_or("unknown input device");
        let node = path.file_name().and_then(|n| n.to_str()).unwrap_or("?");
        format!("{node} ({name})")
    }
}

/// An exclusive capture session. Dropping it stops the worker and releases
/// every grab.
pub struct CaptureSession {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    shared: Arc<CaptureShared>,
}

impl CaptureSession {
    /// Open and grab `device_paths`, create the virtual gamepad and start the
    /// output thread. Fails without leaving any device grabbed.
    pub fn start(
        device_paths: &[PathBuf],
        profile: Arc<Mutex<Profile>>,
        tick_hz: u32,
    ) -> Result<Self, String> {
        if device_paths.is_empty() {
            return Err("no input devices selected".to_string());
        }
        let tick_hz = tick_hz.clamp(MIN_TICK_HZ, MAX_TICK_HZ);

        // Open everything first (no grab yet) so a missing or unreadable
        // device is reported before any kernel object is created.
        let mut devices: Vec<BoundDevice> = Vec::with_capacity(device_paths.len());
        for path in device_paths {
            let device = Device::open(path).map_err(|e| {
                format!(
                    "cannot open {}: {e}. If this is a permission error see docs/NIXOS_SETUP.md \
                     (input device permissions).",
                    path.display()
                )
            })?;
            let label = BoundDevice::label_for(&device, path);
            devices.push(BoundDevice {
                device,
                path: path.clone(),
                label,
                grabbed: false,
            });
        }

        let gamepad = VirtualGamepad::create()
            .map_err(|e| format!("cannot create virtual gamepad (/dev/uinput): {e}"))?;

        for index in 0..devices.len() {
            if let Err(err) = devices[index].device.grab() {
                for previous in devices.iter_mut() {
                    if previous.grabbed {
                        let _ = previous.device.ungrab();
                    }
                }
                return Err(format!(
                    "cannot grab {} ({}): {err}",
                    devices[index].label,
                    devices[index].path.display()
                ));
            }
            devices[index].grabbed = true;
        }

        let stop = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(CaptureShared::new());
        let stop_thread = Arc::clone(&stop);
        let shared_thread = Arc::clone(&shared);

        let join = thread::Builder::new()
            .name("wuwa-engine".to_string())
            .spawn(move || {
                run_engine(
                    devices,
                    Some(profile),
                    tick_hz,
                    Some(gamepad),
                    Mode::Output,
                    stop_thread,
                    shared_thread,
                );
            })
            .map_err(|e| format!("cannot start capture thread: {e}"))?;

        Ok(Self {
            stop,
            join: Some(join),
            shared,
        })
    }

    /// Open devices read-only (no grab, no gamepad) just to observe events,
    /// for example while the user picks a key binding. Fails with a clear
    /// message when the input nodes are not readable by this user.
    pub fn start_listen(device_paths: &[PathBuf]) -> Result<Self, String> {
        if device_paths.is_empty() {
            return Err("no input devices selected".to_string());
        }

        let mut devices: Vec<BoundDevice> = Vec::with_capacity(device_paths.len());
        for path in device_paths {
            let device = Device::open(path).map_err(|e| {
                format!(
                    "cannot open {}: {e}. If this is a permission error see docs/NIXOS_SETUP.md                      (input device permissions).",
                    path.display()
                )
            })?;
            let label = BoundDevice::label_for(&device, path);
            devices.push(BoundDevice {
                device,
                path: path.clone(),
                label,
                grabbed: false,
            });
        }

        let stop = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(CaptureShared::new());
        let stop_thread = Arc::clone(&stop);
        let shared_thread = Arc::clone(&shared);

        let join = thread::Builder::new()
            .name("wuwa-listen".to_string())
            .spawn(move || {
                run_engine(
                    devices,
                    None,
                    60,
                    None,
                    Mode::Listen,
                    stop_thread,
                    shared_thread,
                );
            })
            .map_err(|e| format!("cannot start listener thread: {e}"))?;

        Ok(Self {
            stop,
            join: Some(join),
            shared,
        })
    }

    pub fn shared(&self) -> &Arc<CaptureShared> {
        &self.shared
    }

    /// Ask the worker to stop, ungrab everything and neutralize the gamepad.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for CaptureSession {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Apply one evdev event to the current input frame.
///
/// Mouse buttons are kept apart from keyboard keys so a mouse binding can
/// never be satisfied by a key with the same numeric code.
pub fn ingest_event(frame: &mut InputFrame, event: &InputEvent) {
    match event.event_type() {
        EventType::KEY => {
            let code = KeyCode::new(event.code());
            let pressed = match event.value() {
                0 => false,
                1 => true,
                // 2 is autorepeat; nothing changes.
                _ => return,
            };
            if code == KeyCode::BTN_TOUCH {
                frame.touch_active = pressed;
                if !pressed {
                    frame.touch_prev = None;
                }
            } else if is_pointer_tool_key(code) {
                // Finger-count tool keys are not bindable buttons.
            } else if let Some(button) = mouse_button_for(code) {
                if pressed {
                    frame.mouse_buttons.insert(button);
                } else {
                    frame.mouse_buttons.remove(&button);
                }
            } else if pressed {
                frame.keys.insert(code);
            } else {
                frame.keys.remove(&code);
            }
        }
        EventType::RELATIVE => match event.code() {
            code if code == RelativeAxisCode::REL_X.0 => {
                frame.mouse_delta[0] += event.value() as f32;
            }
            code if code == RelativeAxisCode::REL_Y.0 => {
                frame.mouse_delta[1] += event.value() as f32;
            }
            code if code == RelativeAxisCode::REL_WHEEL.0 => {
                frame.wheel += event.value();
            }
            _ => {}
        },
        EventType::ABSOLUTE => match event.code() {
            code if code == AbsoluteAxisCode::ABS_X.0 => {
                frame.touch_pos[0] = event.value() as f32;
                frame.touch_seen[0] = true;
            }
            code if code == AbsoluteAxisCode::ABS_Y.0 => {
                frame.touch_pos[1] = event.value() as f32;
                frame.touch_seen[1] = true;
            }
            _ => {}
        },
        EventType::SYNCHRONIZATION if event.code() == SynchronizationCode::SYN_REPORT.0 => {
            flush_touchpad(frame);
        }
        _ => {}
    }
}

fn is_pointer_tool_key(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::BTN_TOOL_FINGER
            | KeyCode::BTN_TOOL_DOUBLETAP
            | KeyCode::BTN_TOOL_TRIPLETAP
            | KeyCode::BTN_TOOL_QUADTAP
            | KeyCode::BTN_TOOL_QUINTTAP
    )
}

/// Turn the latest absolute touchpad position into a relative delta once per
/// `SYN_REPORT`. The first report of a touch only records the starting point,
/// so placing a finger elsewhere on the pad never jumps the camera.
fn flush_touchpad(frame: &mut InputFrame) {
    if frame.touch_active {
        if let Some(prev) = frame.touch_prev {
            let dx = (frame.touch_pos[0] - prev[0]) * TOUCHPAD_GAIN;
            let dy = (frame.touch_pos[1] - prev[1]) * TOUCHPAD_GAIN;
            if dx.is_finite() {
                frame.mouse_delta[0] += dx;
            }
            if dy.is_finite() {
                frame.mouse_delta[1] += dy;
            }
            frame.touch_prev = Some(frame.touch_pos);
        } else if frame.touch_seen[0] && frame.touch_seen[1] {
            frame.touch_prev = Some(frame.touch_pos);
        }
    } else {
        frame.touch_prev = None;
    }
    frame.touch_seen = [false, false];
}

pub fn mouse_button_for(code: KeyCode) -> Option<MouseButton> {
    if code == KeyCode::BTN_LEFT {
        Some(MouseButton::Left)
    } else if code == KeyCode::BTN_RIGHT {
        Some(MouseButton::Right)
    } else if code == KeyCode::BTN_MIDDLE {
        Some(MouseButton::Middle)
    } else {
        None
    }
}

/// True when the emergency release combination is currently held.
pub fn emergency_pressed(frame: &InputFrame) -> bool {
    EMERGENCY_KEYS
        .iter()
        .all(|code| frame.keys.contains(&KeyCode::new(*code)))
}

/// True when the pause/resume combination is currently held (ungrabs in
/// output mode without stopping capture, or re-grabs while paused).
pub fn pause_pressed(frame: &InputFrame) -> bool {
    PAUSE_KEYS
        .iter()
        .all(|code| frame.keys.contains(&KeyCode::new(*code)))
}

fn run_engine(
    mut devices: Vec<BoundDevice>,
    profile: Option<Arc<Mutex<Profile>>>,
    tick_hz: u32,
    mut gamepad: Option<VirtualGamepad>,
    mode: Mode,
    stop: Arc<AtomicBool>,
    shared: Arc<CaptureShared>,
) {
    shared.running.store(true, Ordering::SeqCst);
    {
        let labels: Vec<String> = devices.iter().map(|d| d.label.clone()).collect();
        *shared.grabbed.lock().unwrap_or_else(|e| e.into_inner()) = labels;
    }

    for device in &devices {
        if let Err(err) = device.device.set_nonblocking(true) {
            shared.set_error(format!("cannot set {} nonblocking: {err}", device.label));
        }
    }

    let period = Duration::from_secs_f64(1.0 / tick_hz as f64);
    let mut frame = InputFrame::default();
    let mut translator = Translator::new();
    let mut last_tick = Instant::now();
    let mut next_tick = last_tick + period;
    let mut last_publish = Instant::now();
    let mut hz_window_start = last_tick;
    let mut hz_ticks: u32 = 0;
    // Pause state: while true the devices are released and the gamepad stays
    // neutral, but the worker and virtual gamepad keep running so scrcpy
    // does not lose the pad. Resuming re-grabs every device.
    let mut suspended = false;

    'main: loop {
        if stop.load(Ordering::SeqCst) {
            break;
        }

        if suspended && shared.resume_requested.swap(false, Ordering::SeqCst) {
            let mut grab_error = None;
            for device in &mut devices {
                if device.grabbed {
                    continue;
                }
                if let Err(err) = device.device.grab() {
                    grab_error = Some(format!(
                        "cannot grab {} ({}): {err}",
                        device.label,
                        device.path.display()
                    ));
                    break;
                }
                device.grabbed = true;
            }
            if let Some(err) = grab_error {
                shared.set_error(err);
                break 'main;
            }
            suspended = false;
            shared.suspended.store(false, Ordering::SeqCst);
            frame = InputFrame::default();
            translator.reset();
            let labels: Vec<String> = devices.iter().map(|d| d.label.clone()).collect();
            *shared.grabbed.lock().unwrap_or_else(|e| e.into_inner()) = labels;
            if let Some(gamepad) = &mut gamepad {
                let _ = gamepad.apply(&GamepadState::neutral());
            }
        }

        // Drain everything the kernel has queued on every device.
        let mut saw_events = false;
        let mut index = 0;
        while index < devices.len() {
            let mut batch: Vec<InputEvent> = Vec::new();
            let mut fetch_error = None;
            match devices[index].device.fetch_events() {
                Ok(events) => batch.extend(events),
                Err(err) if err.kind() == io::ErrorKind::WouldBlock => {}
                Err(err) => fetch_error = Some(err),
            }
            let lost = fetch_error.is_some();
            if let Some(err) = fetch_error {
                // Device unplugged or otherwise gone: drop it and clear state
                // so a key held at unplug time cannot stick.
                shared.set_error(format!(
                    "capture device {} disconnected: {err}",
                    devices[index].label
                ));
            }

            saw_events |= !batch.is_empty();
            for event in &batch {
                ingest_event(&mut frame, event);
                if emergency_pressed(&frame) {
                    shared.emergency.store(true, Ordering::SeqCst);
                    break 'main;
                }
                if mode == Mode::Output && pause_pressed(&frame) {
                    if suspended {
                        shared.resume_requested.store(true, Ordering::SeqCst);
                    } else {
                        suspended = true;
                        shared.suspended.store(true, Ordering::SeqCst);
                        translator.reset();
                        if let Some(gamepad) = gamepad.as_mut() {
                            let _ = gamepad.apply(&GamepadState::neutral());
                        }
                        for device in &mut devices {
                            if device.grabbed {
                                let _ = device.device.ungrab();
                                device.grabbed = false;
                            }
                        }
                        *shared.grabbed.lock().unwrap_or_else(|e| e.into_inner()) = Vec::new();
                        *shared
                            .latest_state
                            .lock()
                            .unwrap_or_else(|e| e.into_inner()) = GamepadState::neutral();
                    }
                    frame = InputFrame::default();
                }
            }

            if lost {
                let removed = devices.remove(index);
                if removed.grabbed {
                    let mut removed = removed;
                    let _ = removed.device.ungrab();
                }
                frame = InputFrame::default();
                {
                    let labels: Vec<String> = devices.iter().map(|d| d.label.clone()).collect();
                    *shared.grabbed.lock().unwrap_or_else(|e| e.into_inner()) = labels;
                }
                if devices.is_empty() {
                    shared.set_error("all capture devices disconnected".to_string());
                    break 'main;
                }
            } else {
                index += 1;
            }
        }

        let now = Instant::now();
        if now < next_tick {
            let wait = (next_tick - now).min(Duration::from_millis(2));
            thread::sleep(wait);
            continue;
        }

        let dt = now.duration_since(last_tick).as_secs_f32();
        last_tick = now;
        next_tick += period;
        if next_tick <= now {
            // We fell behind (scheduling hiccup); skip missed ticks instead of
            // bursting to catch up.
            next_tick = now + period;
        }

        if mode == Mode::Output {
            if suspended {
                // Paused: input belongs to the desktop; keep the live input
                // snapshot fresh for click-to-bind, leave the pad neutral.
                if now.duration_since(last_publish) >= PUBLISH_INTERVAL {
                    last_publish = now;
                    *shared
                        .latest_input
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = frame.clone();
                }
            } else if let (Some(gamepad), Some(profile)) = (gamepad.as_mut(), profile.as_ref()) {
                let state = {
                    let profile = profile.lock().unwrap_or_else(|e| e.into_inner());
                    translator.update(&frame, &profile, dt)
                };

                if let Err(err) = gamepad.apply(&state) {
                    shared.set_error(format!("virtual gamepad write failed: {err}"));
                    break;
                }

                if now.duration_since(last_publish) >= PUBLISH_INTERVAL {
                    last_publish = now;
                    *shared
                        .latest_state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = state;
                    *shared
                        .latest_input
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = frame.clone();
                }
                shared.ticks.fetch_add(1, Ordering::Relaxed);
                hz_ticks += 1;
                let window = now.duration_since(hz_window_start);
                if window >= Duration::from_millis(500) {
                    let hz = hz_ticks as f32 / window.as_secs_f32();
                    shared
                        .measured_hz
                        .store(hz.round().clamp(0.0, 100_000.0) as u32, Ordering::Relaxed);
                    hz_window_start = now;
                    hz_ticks = 0;
                }
            }
        } else {
            // Listen mode: publish input as it arrives so the UI can pick
            // up bindings immediately.
            if (saw_events && now.duration_since(last_publish) >= Duration::from_millis(20))
                || now.duration_since(last_publish) >= Duration::from_millis(200)
            {
                last_publish = now;
                *shared
                    .latest_input
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = frame.clone();
                shared.ticks.fetch_add(1, Ordering::Relaxed);
            }
        }

        // Wheel and relative motion belong to exactly one tick.
        frame.wheel = 0;
        frame.mouse_delta = [0.0, 0.0];
    }

    // Cleanup: neutralize, release every grab, publish the final state.
    translator.reset();
    if let Some(gamepad) = &mut gamepad {
        let _ = gamepad.apply(&GamepadState::neutral());
    }
    for device in &mut devices {
        if device.grabbed {
            let _ = device.device.ungrab();
            device.grabbed = false;
        }
    }
    *shared.grabbed.lock().unwrap_or_else(|e| e.into_inner()) = Vec::new();
    *shared
        .latest_state
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = GamepadState::neutral();
    *shared
        .latest_input
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = InputFrame::default();
    shared.suspended.store(false, Ordering::SeqCst);
    shared.resume_requested.store(false, Ordering::SeqCst);
    shared.running.store(false, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key_event(code: KeyCode, value: i32) -> InputEvent {
        InputEvent::new(EventType::KEY.0, code.0, value)
    }

    fn rel_event(code: RelativeAxisCode, value: i32) -> InputEvent {
        InputEvent::new(EventType::RELATIVE.0, code.0, value)
    }

    fn abs_event(code: AbsoluteAxisCode, value: i32) -> InputEvent {
        InputEvent::new(EventType::ABSOLUTE.0, code.0, value)
    }

    fn syn_event() -> InputEvent {
        InputEvent::new(
            EventType::SYNCHRONIZATION.0,
            SynchronizationCode::SYN_REPORT.0,
            0,
        )
    }

    #[test]
    fn key_press_release_and_repeat() {
        let mut frame = InputFrame::default();
        ingest_event(&mut frame, &key_event(KeyCode::KEY_W, 1));
        assert!(frame.keys.contains(&KeyCode::KEY_W));
        ingest_event(&mut frame, &key_event(KeyCode::KEY_W, 2)); // repeat
        assert!(frame.keys.contains(&KeyCode::KEY_W));
        ingest_event(&mut frame, &key_event(KeyCode::KEY_W, 0));
        assert!(!frame.keys.contains(&KeyCode::KEY_W));
    }

    #[test]
    fn mouse_buttons_are_not_keyboard_keys() {
        let mut frame = InputFrame::default();
        ingest_event(&mut frame, &key_event(KeyCode::BTN_RIGHT, 1));
        assert!(frame.mouse_buttons.contains(&MouseButton::Right));
        assert!(!frame.keys.contains(&KeyCode::BTN_RIGHT));
        ingest_event(&mut frame, &key_event(KeyCode::BTN_RIGHT, 0));
        assert!(frame.mouse_buttons.is_empty());
    }

    #[test]
    fn relative_motion_accumulates_and_wheel_counts() {
        let mut frame = InputFrame::default();
        ingest_event(&mut frame, &rel_event(RelativeAxisCode::REL_X, 5));
        ingest_event(&mut frame, &rel_event(RelativeAxisCode::REL_X, -2));
        ingest_event(&mut frame, &rel_event(RelativeAxisCode::REL_Y, 7));
        assert_eq!(frame.mouse_delta, [3.0, 7.0]);
        ingest_event(&mut frame, &rel_event(RelativeAxisCode::REL_WHEEL, 1));
        assert_eq!(frame.wheel, 1);
        ingest_event(&mut frame, &rel_event(RelativeAxisCode::REL_WHEEL, -1));
        assert_eq!(frame.wheel, 0);
        // High-resolution wheel reports are ignored so they cannot double count.
        ingest_event(
            &mut frame,
            &rel_event(RelativeAxisCode::REL_WHEEL_HI_RES, 120),
        );
        assert_eq!(frame.wheel, 0);
    }

    #[test]
    fn touchpad_absolute_motion_becomes_relative_delta() {
        let mut frame = InputFrame::default();
        // Touch down at (100, 200): the first report only sets the origin.
        ingest_event(&mut frame, &key_event(KeyCode::BTN_TOUCH, 1));
        ingest_event(&mut frame, &abs_event(AbsoluteAxisCode::ABS_X, 100));
        ingest_event(&mut frame, &abs_event(AbsoluteAxisCode::ABS_Y, 200));
        ingest_event(&mut frame, &syn_event());
        assert_eq!(frame.mouse_delta, [0.0, 0.0]);

        // Move 20 right and 10 up (ABS_Y grows downward, so 190 is up).
        ingest_event(&mut frame, &abs_event(AbsoluteAxisCode::ABS_X, 120));
        ingest_event(&mut frame, &abs_event(AbsoluteAxisCode::ABS_Y, 190));
        ingest_event(&mut frame, &syn_event());
        assert_eq!(
            frame.mouse_delta,
            [20.0 * TOUCHPAD_GAIN, -10.0 * TOUCHPAD_GAIN]
        );

        // A report changing only one axis still produces that axis' delta.
        ingest_event(&mut frame, &abs_event(AbsoluteAxisCode::ABS_X, 130));
        ingest_event(&mut frame, &syn_event());
        assert_eq!(
            frame.mouse_delta,
            [30.0 * TOUCHPAD_GAIN, -10.0 * TOUCHPAD_GAIN]
        );

        // Lifting and touching down elsewhere does not jump.
        ingest_event(&mut frame, &key_event(KeyCode::BTN_TOUCH, 0));
        ingest_event(&mut frame, &syn_event());
        frame.mouse_delta = [0.0, 0.0];
        ingest_event(&mut frame, &key_event(KeyCode::BTN_TOUCH, 1));
        ingest_event(&mut frame, &abs_event(AbsoluteAxisCode::ABS_X, 900));
        ingest_event(&mut frame, &abs_event(AbsoluteAxisCode::ABS_Y, 600));
        ingest_event(&mut frame, &syn_event());
        assert_eq!(frame.mouse_delta, [0.0, 0.0]);

        // Finger-count tool keys never end up as keyboard keys or mouse buttons.
        ingest_event(&mut frame, &key_event(KeyCode::BTN_TOOL_FINGER, 1));
        ingest_event(&mut frame, &key_event(KeyCode::BTN_TOOL_DOUBLETAP, 1));
        assert!(frame.keys.is_empty());
        assert!(frame.mouse_buttons.is_empty());
    }

    #[test]
    fn emergency_combo_needs_all_three_keys() {
        let mut frame = InputFrame::default();
        ingest_event(&mut frame, &key_event(KeyCode::KEY_LEFTCTRL, 1));
        ingest_event(&mut frame, &key_event(KeyCode::KEY_RIGHTALT, 1));
        assert!(!emergency_pressed(&frame));
        ingest_event(&mut frame, &key_event(KeyCode::KEY_X, 1));
        assert!(emergency_pressed(&frame));
        ingest_event(&mut frame, &key_event(KeyCode::KEY_X, 0));
        assert!(!emergency_pressed(&frame));
    }

    #[test]
    fn pause_combo_is_p_not_emergency() {
        let mut frame = InputFrame::default();
        ingest_event(&mut frame, &key_event(KeyCode::KEY_LEFTCTRL, 1));
        ingest_event(&mut frame, &key_event(KeyCode::KEY_RIGHTALT, 1));
        assert!(!pause_pressed(&frame));
        ingest_event(&mut frame, &key_event(KeyCode::KEY_P, 1));
        assert!(pause_pressed(&frame));
        assert!(!emergency_pressed(&frame));
        ingest_event(&mut frame, &key_event(KeyCode::KEY_P, 0));
        assert!(!pause_pressed(&frame));
        ingest_event(&mut frame, &key_event(KeyCode::KEY_X, 1));
        assert!(emergency_pressed(&frame));
        assert!(!pause_pressed(&frame));
    }

    #[test]
    fn starting_without_devices_is_an_error() {
        let profile = Arc::new(Mutex::new(Profile::default()));
        let result = CaptureSession::start(&[], profile, DEFAULT_TICK_HZ);
        assert!(result.is_err());
    }

    #[test]
    fn starting_with_unopenable_device_reports_it() {
        let profile = Arc::new(Mutex::new(Profile::default()));
        let missing = PathBuf::from("/dev/input/event-does-not-exist");
        let result = CaptureSession::start(&[missing], profile, DEFAULT_TICK_HZ);
        match result {
            Err(message) => assert!(message.contains("cannot open"), "{message}"),
            Ok(_) => panic!("unexpectedly started capture on a missing device"),
        }
    }
}
