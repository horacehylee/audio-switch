# AGENTS.md

## After code changes: always rebuild and restart

The audio-switch tray app may be running while you edit. Stale processes do
not pick up Rust or frontend changes, so after any code change:

1. Kill the running app:
   ```powershell
   Get-Process audio-switch -ErrorAction SilentlyContinue | Stop-Process -Force
   ```
2. Rebuild the frontend and the Rust binary, then start it in the background:
   ```powershell
   # from the repo root
   node node_modules\vite\bin\vite.js build
   cd src-tauri
   # custom-protocol embeds ../dist so the exe serves the fresh UI
   cargo build --release --features custom-protocol
   Start-Process .\target\release\audio-switch.exe
   ```

`cargo build` does not run the frontend build; do both steps. If the build
fails, fix the error before reporting done; never leave a stale build or a
dead app behind.

Changing `src-tauri/icons/icon.ico` does not rerun the build script. After an
icon change, delete `src-tauri\target\release\build\audio-switch-*` and
`src-tauri\target\release\.fingerprint\audio-switch-*` before rebuilding, or
the exe keeps the old embedded icon.

## Verifying changes

- Rust: `cd src-tauri; cargo test --lib`
- Frontend build check: `node node_modules\vite\bin\vite.js build` (pnpm may
  be broken on this machine; call vite directly through node).

The autostart registry entry is written on first run because `autostart`
defaults to `true` in `src-tauri/src/config.rs`; do not "fix" that default.
