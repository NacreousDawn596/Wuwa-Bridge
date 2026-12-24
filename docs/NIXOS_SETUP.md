# NixOS setup

WuWa Bridge needs three things from the system before keyboard, mouse and
touchpad capture can work:

1. **uinput** - to create the virtual Xbox-style gamepad (`/dev/uinput`).
2. **Read access to your keyboard, mouse and touchpad** - to read their events
   (`/dev/input/event*`).
3. **scrcpy and adb** - already provided by the flake's dev shell, or install
   `pkgs.scrcpy` and `pkgs.android-tools` system-wide.

No step requires root at runtime. The snippets below are for your
`configuration.nix`; this repository never edits it and never runs `sudo` or
`nixos-rebuild` for you.

Everything here was checked against the nixpkgs revision pinned in
`flake.lock` on 2026-12-23. NixOS modules change; re-check with
`nixos-option hardware.uinput` if your system is older or newer.

## 1. Enable uinput

```nix
hardware.uinput.enable = true;
```

What that option does in the pinned nixpkgs (`nixos/modules/hardware/uinput.nix`):

```nix
boot.kernelModules = [ "uinput" ];
users.groups.uinput = { };
services.udev.extraRules = ''
  SUBSYSTEM=="misc", KERNEL=="uinput", MODE="0660", GROUP="uinput", OPTIONS+="static_node=uinput"
'';
```

Note what it does **not** do: it does not grant your user access. The rule
gives `/dev/uinput` to `root:uinput` mode `0660`, so you need one of:

**Option A - add yourself to the `uinput` group**

```nix
users.users.<yourname>.extraGroups = [ "uinput" ];
```

Log out and back in (a new terminal is not enough - the session's groups are
fixed by logind).

**Option B - uaccess for the active local session user**

```nix
services.udev.packages = [
  (pkgs.writeTextDir "lib/udev/rules.d/70-wuwa-bridge.rules" ''
    KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"
  '')
];
```

The file must be numbered before systemd's `73-seat-late.rules`, which runs
the `uaccess` builtin for `TAG=="uaccess"`. `services.udev.extraRules`
becomes `99-local.rules`, which is processed *after* `73-seat-late.rules`, so
a `TAG+="uaccess"` added there never gets an ACL. `TAG+="uaccess"` makes
logind set an ACL for the user of the active local seat, so `/dev/uinput`
becomes `crw-rw----+ root:uinput` with your user in the ACL. This is how
Steam's udev rules grant controller write access.

**Do not add Option B blindly if you already use Steam hardware support.**
On the test machine `/etc/udev/rules.d/60-steam-input.rules` already contains:

```
KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"
```

so `/dev/uinput` was already writable for the session user while
`hardware.uinput.enable` supplied the module load and the `uinput` group. Check
before duplicating:

```sh
ls -l /dev/uinput
getfacl /dev/uinput
grep -rn uinput /etc/udev/rules.d
```

### Verify

```sh
./target/debug/wuwa-probe gamepad-selftest
```

This creates the virtual gamepad, checks its sysfs identity and capabilities,
and exits `0` when everything works. The GUI dashboard also shows
"uinput: writable" in its pipeline status card.

## 2. Allow reading the physical keyboard, mouse and touchpad

### Why this is needed

On an unconfigured NixOS machine every physical input node is:

```
crw-rw---- 1 root input 13, 64 /dev/input/event0   # no ACL (+ missing)
```

and the user is usually not in `input`. Systemd's default `70-uaccess.rules`
only tags joysticks with `uaccess`:

```
SUBSYSTEM=="input", ENV{ID_INPUT_JOYSTICK}=="?*", TAG+="uaccess"
```

Keyboards, mice and touchpads do not get an ACL from the default rules, so
opening them fails with `EACCES` (`Permission denied`). The application never
guesses around this: it lists the devices, marks them "not readable", and the
dashboard tells you what is missing.

On this project's reference machine the rule below is applied via
`/etc/nixos/performance-optimizations.nix` (generating
`/etc/udev/rules.d/70-wuwa-bridge.rules`); `wuwa-probe devices` shows the
keyboard (`event0`) and the touchpad (`event10`) as `read=yes`.

### Recommended: a uaccess rule for event devices

```nix
services.udev.packages = [
  (pkgs.writeTextDir "lib/udev/rules.d/70-wuwa-bridge.rules" ''
    SUBSYSTEM=="input", KERNEL=="event*", TAG+="uaccess"
  '')
];
```

The `70-` number matters: systemd's `73-seat-late.rules` is what applies an
ACL for `TAG+="uaccess"`, so the tag must be added by an earlier file.
`services.udev.extraRules` is written to `99-local.rules` (too late), which is
why it is not used here. On a non-NixOS system the same line in
`/etc/udev/rules.d/70-wuwa-bridge.rules` works.

This gives read access to every `/dev/input/event*` node to the user of the
**active local seat** (the same mechanism Steam uses for gamepads). Other
users and remote sessions are not granted access.

To narrow it to specific devices, match on the device name from
`wuwa-probe devices` instead of `KERNEL=="event*"`, for example:

```nix
services.udev.packages = [
  (pkgs.writeTextDir "lib/udev/rules.d/70-wuwa-bridge.rules" ''
    SUBSYSTEM=="input", KERNEL=="event*", ATTRS{name}=="Logitech USB Receiver", TAG+="uaccess"
  '')
];
```

### Alternative: the `input` group

```nix
users.users.<yourname>.extraGroups = [ "input" ];
```

Log out and back in. This is broader: the user can read **all** input devices
in every session, including other keyboards. It is simple and standard, but
the udev rule above is the narrower choice.

### Verify

```sh
ls -l /dev/input/event*
getfacl /dev/input/event0
./target/debug/wuwa-probe devices
```

`wuwa-probe devices` prints one row per event node with a `read` column
(`yes`/`no`), a `touch` column for touchpads, and then a "capture candidates"
list with `readable=yes` for the keyboards, mice and touchpads the app can
use. In the GUI, the Dashboard "Input devices" card shows a permission hint
and a "not readable" tooltip for locked devices.

After adding a udev rule you can apply it without rebooting:

```sh
sudo udevadm control --reload
sudo udevadm trigger --subsystem-match=input
```

or simply reboot / re-login.

### What is never needed

- Running the app as root, or with `sudo`.
- `CAP_SYS_ADMIN`, `input` group for the virtual gamepad, or any service.
- Disabling your desktop's input handling: the app only grabs a device while
  capture is running, and releases it on pause (`CTRL+ALT+P`), on stop, on
  the emergency combo, on device disconnect and when the process exits.

## Complete example

```nix
{ config, pkgs, ... }:
{
  # Virtual gamepad: loads the uinput module and creates the uinput group.
  hardware.uinput.enable = true;

  # Rules must live in a file numbered before systemd's 73-seat-late.rules,
  # which applies TAG+="uaccess". services.udev.extraRules is 99-local.rules
  # and runs too late, so use services.udev.packages with an explicit name.
  services.udev.packages = [
    (pkgs.writeTextDir "lib/udev/rules.d/70-wuwa-bridge.rules" ''
      # Let the active seat user write /dev/uinput (skip if Steam's
      # 60-steam-input.rules already has this line).
      KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"

      # Let the active seat user read keyboard, mouse and touchpad nodes.
      SUBSYSTEM=="input", KERNEL=="event*", TAG+="uaccess"
    '')
  ];

  environment.systemPackages = with pkgs; [ scrcpy android-tools ];
}
```

Apply it yourself with your normal workflow (`sudo nixos-rebuild switch`), then
log out and back in — or reload udev without rebooting:
`sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=input`.
Do not copy the `uinput` rule
if `grep -rn uinput /etc/udev/rules.d` already shows a rule with
`TAG+="uaccess"` - duplicate rules are harmless but unnecessary.

## 3. Android phone and adb

- On the phone: enable **Developer options** and **USB debugging**, then plug
  it in over USB and accept the RSA fingerprint prompt.
- `adb devices` must list the phone with state `device` (not `unauthorized`,
  not `offline`). `wuwa-probe scrcpy probe` prints the same list.
- If adb cannot see the phone at all (empty list while the phone shows the
  debugging prompt): find the vendor ID with `lsusb` and grant your user
  access to the USB device, for example:

  ```nix
  users.groups.adbusers = { };
  users.users.<yourname>.extraGroups = [ "adbusers" ];
  services.udev.extraRules = ''
    SUBSYSTEM=="usb", ATTR{idVendor}=="<vendor-id-from-lsusb>", MODE="0660", GROUP="adbusers", TAG+="uaccess"
  '';
  ```

  (This is the same class of rule that distributions ship as
  `android-udev-rules`; this nixpkgs revision has no such package, so the rule
  above is given explicitly.)
- The app does not need `adb` to mirror the screen: scrcpy talks to the phone
  itself. `adb` is only used for listing devices in the dashboard.

## 4. Build and run

From the repository root:

```sh
nix develop                  # rustc, cargo, rustfmt, clippy, SDL3, scrcpy, adb, ...
cargo build                  # builds target/debug/wuwa-bridge and wuwa-probe
cargo test                   # unit tests; no device access needed
cargo clippy --all-targets
cargo run --bin wuwa-bridge  # start the GUI
./target/debug/wuwa-probe --help
```

Release build with Nix (reproducible, wrapped with the runtime libraries):

```sh
nix build .#                 # -> ./result/bin/wuwa-bridge, ./result/bin/wuwa-probe
./result/bin/wuwa-bridge
```

or run it without building the repository's default package:

```sh
nix run .#
```

Or a plain release build inside the dev shell:

```sh
cargo build --release        # target/release/wuwa-bridge
```

The package does not bundle scrcpy; the app searches `PATH`. Either use the
dev shell (scrcpy 5.0.1 there) or install `scrcpy` system-wide
(`environment.systemPackages = [ pkgs.scrcpy pkgs.android-tools ];`). Both
scrcpy 3.3.4 and 5.0.1 support `--gamepad=uhid` and work with the versions the
app checks for; the dashboard reports which scrcpy was found and which flags
it supports.

## 5. Runtime environment

- **Wayland session required.** The eframe/egui window uses the Wayland
  backend only (no X11/XWayland backend is compiled in). GNOME, KDE, Hyprland
  and others are fine; a pure X11 session is not supported.
- Audio is not used. Network is not used.
- The controller tester and the scanner use SDL3 (the same library scrcpy
  uses) but only for reading the virtual gamepad; the input engine itself
  never goes through SDL.

## 6. Uninstall / disable

- Remove the two snippets above from `configuration.nix` and run your normal
  rebuild. The app writes nothing outside `$XDG_CONFIG_HOME/wuwa-bridge`
  (default `~/.config/wuwa-bridge`).
- Saved profiles live in `~/.config/wuwa-bridge/profiles/*.toml`; delete them
  if you want a clean start (the default "Wuthering Waves" profile is
  recreated on next launch).
