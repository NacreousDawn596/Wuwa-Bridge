# Feasibility

This document records what has actually been verified for the WuWa Bridge
pipeline, what is only theoretically possible, and what remains unverified.

The pipeline under test:

```
physical keyboard / mouse
  -> Linux evdev (/dev/input/event*)
  -> Rust input engine
  -> uinput virtual gamepad (Xbox-style)
  -> SDL3 gamepad recognition
  -> scrcpy --gamepad=uhid
  -> Android virtual HID device (UHID)
  -> Wuthering Waves (Android) controller mode
```

Status labels:

- **Confirmed** - verified in source or by a command on this machine.
- **Actually tested** - exercised end-to-end by a test in this repository.
- **Theoretically possible** - supported by documentation/source but not run here.
- **Unverified** - needs hardware or accounts not available here.
- **Blocked** - known environment/permission requirement that must be satisfied
  before the path can work.
- **Fallback** - what to use if the primary path fails on a target machine.

Test environment: NixOS 27.05 pre-release (Axolotl), kernel 7.4.0-cachyos,
GNOME (wayland session), rustc 1.99.1 / cargo 1.99.0, SDL3 3.4.20, scrcpy
3.3.4 in the user profile and scrcpy 5.0.1 + adb 37.0.1 in the Nix dev shell.
The NixOS setup (uinput + udev uaccess rule, `input` group) was applied on
2026-12-24. Phone used for the 2026-12-23 live run: Xiaomi Redmi 23117RA68G
(Android 16), Wuthering Waves global, scrcpy 5.0.1 from the dev shell.

## Quick verdict

| Stage | Status | Evidence |
|---|---|---|
| Header/verification criteria | | |
| uinput virtual gamepad can be created without root | **Actually tested** | `wuwa-probe gamepad-selftest` -> PASS (`/dev/uinput` is writable by the user) |
| Kernel exposes the device with expected identity/capabilities | **Actually tested** | same run: name, 0x1209:0x5757, 13 buttons + 8 abs axes, `ID_INPUT_JOYSTICK=1` |
| SDL3 sees it as a Gamepad (`SDL_IsGamepad` / `SDL_OpenGamepad`) | **Actually tested** | `wuwa-probe sdl selftest` -> PASS, type `standard` |
| SDL axis/button values round-trip correctly | **Actually tested** | `wuwa-probe sdl selftest` -> PASS (all axes to +-1 LSB, all buttons) |
| Explicit SDL mapping string is valid and accepted | **Actually tested** | `wuwa-probe mapping validate` -> PASS |
| scrcpy supports `--gamepad=uhid` (both installed versions) | **Confirmed** | `scrcpy --help` in profile and dev shell |
| scrcpy receives our gamepad through SDL | **Actually tested** | phone run with scrcpy 5.0.1 via the app's `ScrcpySession`: Android `dumpsys input` shows `Microsoft X-Box 360 Pad` (0x045e:0x028e, UHID) and `getevent` sees all 17 outputs |
| Android UHID creates a controller and WuWa recognizes it | **Actually tested** | phone run: WuWa switches to Controller mode and reacts to A/B/triggers/sticks; the mode dialog was confirmed by touch |
| Physical keyboard/mouse/touchpad can be read via evdev by this user | **Confirmed** | the NixOS setup was applied on 2026-12-24; `wuwa-probe devices` shows `read=yes` for event0 (keyboard), event8/9 (mouse) and event10 (touchpad); no ACL was present before the fix |
| Touchpad input (ABS_X/Y → right stick, BTN_TOUCH, tool keys) | **Actually tested** | unit tests + real `CaptureSession` with a synthetic uinput touchpad (peak right stick 0.500, decay after lift, no re-contact jump); physical touchpad confirmed by the user 2026-12-24 |
| Emergency release combo intercepts grabs | **Actually tested** | real `CaptureSession` with synthetic uinput keyboard/mouse and touchpad (see `docs/TESTING.md`): CTRL+ALT+X stops capture, ungrabs and neutralises |
| Pause chord frees input without stopping capture | **Actually tested (synthetic)** | real `CaptureSession` with a synthetic uinput keyboard: CTRL+ALT+P toggles pause — sets `suspended`, ungrabs (`grabbed=[]`) and neutralises while capture keeps running; Space while paused stays off the pad; CTRL+ALT+P again (or `request_resume()`) re-grabs and input works again; physical confirmation by the user 2026-12-24 |

### Update 2026-12-23: where the implementation stands

The feasibility questions above were answered in Milestones 1-2; the rest of
the program was then built against them and, with a phone attached later the
same day, exercised live. Current state:

| Component | State | Evidence |
|---|---|---|
| Virtual gamepad + SDL3 detection | working, hardware-verified | verdict table above |
| Capture engine (evdev open/grab, worker, pause/resume, emergency release, unplug handling) | implemented, unit-tested, real engine run with synthetic uinput devices | 8 `capture` tests + `docs/TESTING.md` engine runs (including a synthetic touchpad and pause/resume); physical permissions fixed and physical capture/ pause-resume confirmed by the user 2026-12-24 |
| Translation (WASD/mouse/bindings) | implemented, unit-tested, observed in the game | 12 `translate` tests + engine path to phone (W/mouse/A/B/LT) |
| scrcpy manager (probe, args, child, logs) | implemented, unit-tested, real forwarding verified | 7 `scrcpy` tests + phone run: Android registers the pad, all 17 outputs arrive |
| GUI (six pages, bind flow, profiles, live visuals) | implemented, launches under Wayland | window opened and exited cleanly on SIGTERM; no screenshot possible on this desktop |
| Nix package / dev shell | builds | `nix build .#` succeeds; sandboxed check phase runs the test suite |
| Android end-to-end (Milestone 6) | **verified on a real phone** | controller mode, jump, movement, camera, buttons through the virtual pad; "Switch Operation Mode" dialog confirmed by touch in our probes |

Details, commands and observed outputs are in `docs/TESTING.md`.

## Confirmed

- **uinput is usable without root** on this machine. `/dev/uinput` is
  `crw-rw----+ root:root` with a uaccess ACL for the active seat user (a
  pre-existing udev rule, likely from Steam). Creating a device via
  `evdev::uinput::VirtualDevice` succeeds and the resulting
  `/dev/input/eventN` node receives a uaccess ACL for the user after udev
  processes it (a short, asynchronous delay - the probe polls for it).
- **The virtual device identity avoids SDL's built-in database.** We use
  bus `BUS_USB (0x0003)`, vendor `0x1209` (pid.codes), product `0x5757`,
  version `0x0100`. In SDL 3.4.20's `SDL_gamepad_db.h` the only `0x1209`
  entries are DreamPicoPort (product `0x072f`), so no built-in mapping is
  picked by mistake. The Xbox 360 entries at versions `0x0114`/`0x0110`
  would otherwise arrive first and invert Y (`lefty:a1~`) and use
  `lefttrigger:+a2`.
- **SDL 3.4.20 auto-maps our device correctly as a non-Sony Linux gamepad.**
  Confirmed from `src/joystick/linux/SDL_sysjoystick.c` and
  `SDL_gamepad.c`:
  - Linux `SDL_Joystick` button indices: `BTN_JOYSTICK..KEY_MAX` ascending,
    then `0..BTN_JOYSTICK`. For us:
    `SOUTH=0, EAST=1, NORTH=2, WEST=3, TL=4, TR=5, TL2=6, TR2=7,
    SELECT=8, START=9, MODE=10, THUMBL=11, THUMBR=12`.
  - Axis indices: `ABS_X=0, Y=1, Z=2, RX=3, RY=4, RZ=5`; digital hat axes
    are not exposed as joystick axes.
  - The auto mapping requires `BTN_GAMEPAD` (BTN_SOUTH) to exist, so our
    `BTN_SOUTH` capability triggers gamepad classification. The generated
    mapping is:
    `a:b0, b:b1, x:b2, y:b3, back:b8, guide:b10, start:b9,
    leftstick:b11, rightstick:b12, leftshoulder:b4, rightshoulder:b5,
    dpup:h0.1, dpdown:h0.4, dpleft:h0.8, dpright:h0.2,
    leftx:a0, lefty:a1, lefttrigger:a2, rightx:a3, righty:a4,
    righttrigger:a5`.
    This matches our documented layout; Y is not inverted and triggers are
    plain axes (no `+`).
  - Note our `GUID` string is `03000000091200005757000000010000` (CRC field
    zero). SDL reports the device with a CRC-filled GUID
    (`0300c099091200005757000000010000`) because the Linux backend computes
    a CRC over the device ids; mappings added with CRC zero are accepted by
    SDL and match. The explicit mapping string in `src/gamepad.rs` is
    therefore accepted in addition to the auto mapping.
- **scrcpy versions**: the profile `scrcpy 3.3.4` (linked against
  sdl2-compat 2.32.66 -> SDL3) and the dev shell `scrcpy 5.0.1` (SDL3
  3.4.20) both document `--gamepad=uhid` and modes for keyboard/mouse.
  `--keyboard=disabled` and `--mouse=disabled` are available in both, so
  the physical keyboard/mouse will not leak to Android while we translate
  them.
- **`--help` also documents `--gamepad=disabled|uhid|aoa`** and `--max-fps`.
- **Phone run (2026-12-23).** With a Xiaomi Redmi 23117RA68G (Android 16) and
  Wuthering Waves global attached, scrcpy 5.0.1 started through the app's
  `ScrcpySession` connected, Android registered `Microsoft X-Box 360 Pad`
  (0x045e:0x028e over UHID) and `getevent` saw all 17 outputs. WuWa switched
  to Controller mode and reacted to A, B, triggers, sticks and D-pad. The
  game's "Switch Operation Mode" dialog appeared on first controller input
  and was confirmed by touching Confirm on the phone; our pad's A/D-pad did
  not move its focus in the probes. Stopping scrcpy removed the UHID device
  and WuWa returned to touch mode. Details in `docs/TESTING.md`.

## Actually tested

Run from `nix develop`:

1. `cargo test` -> all 50 unit tests pass: capture (8), config (8),
   devices (5), gamepad (8), logbuf (2), scrcpy (7), translate (12). They
   cover the gamepad layout, mapping completeness, stick/trigger conversion,
   sanitize, diff emission, hat directions, bitmap parsing, device metrics,
   the emergency combo/key tracking/relative-motion frame logic, touchpad
   ABS→relative conversion and capture candidate filtering, scrcpy argument
   construction and adb parsing, and the translation math. The full inventory
   is in `docs/TESTING.md`.
2. `wuwa-probe gamepad-selftest --pattern` -> **PASS**, exit 0. Created
   the virtual device, verified sysfs identity and capabilities, udev
   `ID_INPUT_JOYSTICK=1`, read access for the user, emitted a test pattern
   and released all axes/buttons.
3. `wuwa-probe devices` -> lists sysfs-discovered input devices without
   opening them and reports which are keyboards/mice and readable.
4. `wuwa-probe sdl selftest` -> **PASS**, exit 0, both with the default
   auto-mapping and with `--with-mapping`. SDL reported
   `name="WuWa Bridge Virtual Gamepad"`, `is_gamepad=true`,
   `type=standard`; all 6 axes and 15 buttons were `has=true`; every value
   read back matched the expected raw value; all returned to neutral after
   release.
5. `wuwa-probe mapping validate` -> **PASS**, exit 0. `SDL_StringToGUID`
   round-tripped the GUID, `SDL_AddGamepadMapping` accepted the mapping
   string, and `SDL_GetGamepadMappingForGUID` resolved it.
6. `cargo clippy --all-targets` -> 0 warnings; `nix build .#` -> success
   (the sandboxed check phase runs the 50 tests too). The release package
   installs `result/bin/wuwa-bridge` and `result/bin/wuwa-probe`.
7. The GUI (`cargo run --bin wuwa-bridge`) opened its window on the GNOME
   Wayland session, held `/dev/dri/renderD128`, and exited with status 143 on
   `SIGTERM`. (SDL3 installs SIGTERM handlers by default; `src/sdl.rs` sets
   `SDL_NO_SIGNAL_HANDLERS=1` before `SDL_Init` so the signal reaches
   winit/eframe.) A screenshot could not be taken on this desktop, so the
   layout and widget interactions were not visually inspected.
8. Real phone run (`docs/TESTING.md`): scrcpy 5.0.1 started through
   `ScrcpySession` -> Android lists `Microsoft X-Box 360 Pad` (UHID);
   `getevent` shows every output; WuWa switches to Controller mode (its
   "Switch Operation Mode" dialog confirmed by touch) and reacts to the pad
   (jump, run, camera turn, buttons, triggers, D-pad); stopping scrcpy
   removes the pad and the game returns to touch mode.
9. Real `CaptureSession` on synthetic uinput keyboard + mouse (given
   joystick-range buttons so udev tags them and grants uaccess): translation
   at 250 Hz, emergency release, hot-unplug. With the pad in WuWa controller
   mode the engine-driven W, mouse, Space, Q and LeftShift produced run,
   camera turn, jump, B and LT in the game, and `getevent` confirmed
   `BTN_GAMEPAD` and stick axes on Android.
10. Real `CaptureSession` on a synthetic uinput touchpad (2026-12-24):
   `BTN_TOUCH` + `ABS_X/Y` seeded without a jump, +20-unit steps gave
   `right=[0.500, 0]`, `BTN_LEFT` set the mouse button, `BTN_TOOL_FINGER`
   never entered `keys`, lifting decayed to `[0,0]` in 86 ms and re-touch
   re-seeded with `[0,0]`. The user confirmed the physical touchpad works
   (2026-12-24).
11. Real `CaptureSession` pause/resume (2026-12-24, synthetic uinput
   keyboard): Space set/cleared a gamepad button; Left Ctrl + Right Alt + P
   set `suspended=true`, released the grab (`grabbed=[]`), neutralised the pad
   and left capture running (no emergency); Space while paused stayed off the
   pad; Left Ctrl + Right Alt + P again cleared `suspended`, re-grabbed and
   Space worked again (toggle); pausing again and calling `request_resume()`
   (the Resume capture button path) also re-grabbed and restored input; Left
   Ctrl + Right Alt + X still triggered emergency release. Run under `sudo`
   because the newly created synthetic node's ACL was not applied yet; the
   user confirmed physical pause/resume works (2026-12-24).

Raw capture of these outputs should be reproduced with the commands above;
they are not stored in the repository.

## Physical input device permissions (resolved on 2026-12-24)

Before the setup, physical `/dev/input/event*` nodes were `root:input 0660`
with **no** uaccess ACL and the user was not in the `input` group, so evdev
capture failed with `EACCES`. Two things were then applied on the reference
machine:

1. `hardware.uinput.enable = true` in `/etc/nixos/configuration.nix`.
2. `services.udev.packages = [ (pkgs.writeTextDir
   "lib/udev/rules.d/70-wuwa-bridge.rules" ''SUBSYSTEM=="input",
   KERNEL=="event*", TAG+="uaccess"'') ];` in
   `/etc/nixos/performance-optimizations.nix`, plus the user in the `input`
   group for future logins. The file must be numbered before systemd's
   `73-seat-late.rules` (which applies the `uaccess` builtin);
   `services.udev.extraRules` becomes `99-local.rules` and is too late, so its
   `TAG+="uaccess"` produced no ACL.

After `nixos-rebuild switch` and a udev reload, `wuwa-probe devices` shows
`read=yes` for event0 (keyboard), event8/9 (HID mouse nodes) and event10 (the
Synaptics touchpad), and `EVIOCGRAB` succeeded and released on event0 and
event8. The unreadable-state UI path (disabled devices, permission hint,
error on Start capture) still exists for unconfigured machines.

## Not yet verified here

- **Live physical keyboard/touchpad capture in the GUI.** `EVIOCGRAB` on
  physical nodes worked after the permission fix, and the engine path was
  exercised with synthetic uinput devices (including a synthetic touchpad),
  but a human interactive capture pass on the real keyboard and touchpad has
  not been recorded yet. Steps are in `docs/TESTING.md`.
- **scrcpy 3.3.4 (profile build, SDL2-compat) forwarding.** The live phone
  run used scrcpy 5.0.1 from the dev shell. The profile 3.3.4 was only
  probed for flags, not launched at a phone. The app can select the dev shell
  scrcpy from `PATH` if the profile one is too old; see
  `docs/NIXOS_SETUP.md`.
- **Sustained 250-500 Hz output.** The engine ran at a measured 250 Hz
  through the phone run; higher rates and long-run timing were not
  benchmarked.
- **GUI layout and interaction.** Launches and exits cleanly, but no
  screenshot was possible on this desktop.
- **WuWa's "Switch Operation Mode" dialog via controller only.** In our
  probes it appeared on first controller input but did not react to the
  pad's A or D-pad; touching Confirm on the phone (or Settings -> Controls)
  works. Whether a physical gamepad can confirm it was not tested.

## Fallback architecture

If one of the untested stages fails on a real system, keep the boundaries
clean so the rest still works:

- **If SDL auto-mapping fails on the target SDL version**: supply the
  explicit mapping via `SDL_AddGamepadMapping` inside our process and via
  `SDL_GAMECONTROLLERCONFIG` for the scrcpy child process. The mapping
  string is already validated against SDL3.
- **If UHID gamepad is not recognized by the game**: fall back to
  `--gamepad=aoa` (USB OTG/AOA mode; requires an AOA-capable cable/setup)
  or map keyboard events to Android key events via scrcpy's
  `--keyboard=sdk` for menus, while keeping the virtual gamepad for
  testing. This requires re-testing on hardware.
- **If evdev capture is blocked by permissions**: the app still starts,
  the dashboard shows the blocker with exact instructions, and the
  controller tester works fully (it only needs the virtual gamepad).
- **If the virtual gamepad is unavailable** (no `/dev/uinput`): disable
  capture and show the kernel/udev requirement; scrcpy can still mirror the
  screen.
- **If scrcpy is missing or too old**: detect via `PATH`, report the
  version and the missing flag (`--gamepad=uhid` requires scrcpy >= 2.x,
  and SDL gamepad support requires the SDL-enabled build), and show the
  `nix develop` / flake package install hint.
