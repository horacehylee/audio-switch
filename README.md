<div align="center">
  <img src="assets/icon.svg" width="52" alt="Audio Switch logo">
  <h1>Audio Switch</h1>
  <p><strong>Swap your default audio output with one keypress, straight from the tray.</strong></p>
</div>

Headphones when the world is loud, speakers when it isn't. Windows buries that switch in the Settings app, so you pay a small tax every time you move. Audio Switch deletes the trip. Press Scroll Lock, sound moves, done.

<div align="center">
  <table>
    <tr>
      <td align="center" valign="top"><sub><b>Popup</b></sub><br><img src="assets/screenshot-popup.png" width="320" alt="Popup showing the current default output and a swap button"></td>
      <td align="center" valign="top"><sub><b>Settings</b></sub><br><img src="assets/screenshot-settings.png" width="320" alt="Settings screen with hotkey capture and device pickers"></td>
    </tr>
  </table>
</div>

## Why you'll like it

- **One key.** Pin two devices, press Scroll Lock (or any combo you record), and the default flips. No window, no clicks.
- **The icon is the status.** The tray glyph redraws as a speaker or headphones to show where audio is going right now, and it matches a light or dark taskbar.
- **A popup, not a control panel.** Click the tray icon for your current device, the other outputs, and one big swap button. The gear opens the only three settings that exist.
- **Always current.** Plug or unplug a device and the popup and tray icon follow instantly.

## Settings

Open the gear in the popup to:

- Record a new hotkey by pressing it
- Choose which two devices are pinned
- Toggle launch at startup (on by default)

The hotkey works everywhere, including games, because a low-level hook catches it before the OS processes the key. That also means your Scroll Lock LED stays dark when you swap.

## Running it

You need Windows 10 or 11, Rust, Node.js, and pnpm.

```sh
pnpm install
pnpm build:portable
```

The build drops a standalone exe at `src-tauri/target/release/audio-switch.exe`. Run it and it lives in your tray. For development, use `pnpm tauri dev`.

Config lives at `%USERPROFILE%\.config\audio-switch\config.json`.

## Extras

- Start the exe again and it focuses the existing popup instead of running twice.
- `audio-switch.exe --toggle` performs the same swap from a script or shortcut, no tray needed.

## Under the hood

Tauri 2 for the window and tray, Rust and the Windows API for audio endpoints and the keyboard hook, Svelte 5 for the popup UI. Small by design: one config file, no installer, no background service.
