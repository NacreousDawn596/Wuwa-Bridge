# Windows Setup (Windows 10 / 11, x86_64)

WuWa Bridge runs natively on Windows 10 (1903+) and Windows 11 using:
- **Low-level hooks** (`WH_KEYBOARD_LL`, `WH_MOUSE_LL`) to capture and block keyboard/mouse buttons and wheel.
- **Raw Input** (`WM_INPUT`, `RIDEV_INPUTSINK`) for unaccelerated mouse motion.
- **ViGEmBus** (virtual Xbox 360 controller) so SDL3 and `scrcpy --gamepad=uhid` see a standard XInput gamepad.

## 1. Install ViGEmBus 1.22.0 (one-time, admin)

Download and install the signed **ViGEmBus 1.22.0** installer from the official ViGEmBus GitHub releases (or `winget install ViGEm.ViGEmBus`).

> **Note:** The ViGEmBus project was officially retired in November 2023, but the final signed 1.22.0 release continues to work reliably on Windows 10 and 11. If you previously installed older Nefarius drivers, you can use Nefarius's **Legacinator** tool to remove legacy updaters.

No administrator rights are needed at runtime once ViGEmBus is installed.

## 2. Install scrcpy for Windows

Download **scrcpy** (3.3.4+ or 5.0.1+) from GitHub Releases (or `winget install Genymobile.scrcpy`), unzip it, and ensure it is on your `PATH`. WuWa Bridge automatically finds the `adb.exe` bundled alongside `scrcpy.exe`.

## 3. Connect your Android phone

Enable **USB debugging** on your phone, connect via USB, and accept the RSA debugging prompt so `adb devices` lists it as `device`.

## 4. Launch WuWa Bridge (One-Click Start)

Unzip WuWa Bridge (keeping `SDL3.dll` next to `wuwa-bridge.exe`) and double-click **`wuwa-bridge.exe`**.

1. Wait until all four readiness checks on the Dashboard are green (Virtual gamepad, Input devices, scrcpy + adb, Android phone). **Start Playing** stays disabled if anything is missing so your keyboard and mouse are never grabbed prematurely.
2. Click **Start Playing** — WuWa Bridge creates the virtual Xbox 360 gamepad, starts capturing input, and launches `scrcpy` automatically in one click.
3. Closing the `scrcpy` window automatically stops capture and frees your mouse and keyboard.
4. In Wuthering Waves, switch **Settings -> Controls** to **Controller**.

## Hotkeys

- **Pause / unlock mouse & keyboard:** `Ctrl + Alt + P` (works with Left or Right Ctrl and Left or Right Alt). Press again or click **Resume Playing** to resume.
- **Emergency stop:** `Ctrl + Alt + X` (Left or Right Ctrl/Alt) immediately unblocks input and stops capture.
- `Ctrl + Shift + Esc` (Task Manager) and `Ctrl + Alt + Del` are never blocked.

## Windows-specific notes

- **Class-wide capture:** Low-level hooks cannot distinguish individual physical devices, so capture blocks *all* keyboards or *all* mice/touchpads of the selected class.
- **Emergency release:** Hold **Ctrl + Alt + X** (Left or Right Ctrl/Alt) to stop capture and unblock input immediately. `Ctrl+Shift+Esc` and `Ctrl+Alt+Del` always work as OS escapes.
- **Elevated windows (UIPI):** Input directed to administrator windows cannot be captured or blocked by a non-elevated process.
- **SmartScreen:** Unsigned executables may trigger a Windows SmartScreen warning on first launch.
- **Profiles:** Stored as TOML files in `%APPDATA%\wuwa-bridge\profiles\`.
- **Other controllers:** If a physical Xbox controller is connected, `scrcpy` forwards it too.

## Security notes

- Global input hooks can observe all non-elevated keyboard and mouse input while active.
- WuWa Bridge requires no admin rights at runtime, makes no network connections, collects no telemetry, does not access game memory, and has no macros.
- ADB / USB debugging grants shell access to your phone to any authorized computer; revoke authorization when finished.

## Uninstall

Delete the WuWa Bridge folder and `%APPDATA%\wuwa-bridge`. Optionally uninstall **ViGEm Bus Driver** from Windows Settings → Apps.
