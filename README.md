# AI TITANS Robot (Rust Portable Edition)

Cross-platform, single-binary desktop robot companion rewritten in Rust from `AI_TITANS_BOT.py`, targeting **Linux (Arch / Wayland / Hyprland / X11)** and **Windows**.

## Features

- **Portable Single-Binary (`embed-assets`):** All 47 animations (2,089 PNG frames) are packed into `assets/sprites.pak` (Zstd-compressed `TPAK` archive) and embedded at compile time with an on-demand 200 MB LRU RGBA cache.
- **60 FPS Transparent Overlay:**
  - **Linux Wayland (Hyprland/wlroots):** `iced_exwlshell` (`zwlr_layer_shell_v1`) with dynamic `InputRegion` click-through, `KeyboardInteractivity::OnDemand` for input dialogs, and non-blocking Hyprland IPC `cursorpos` tracking.
  - **Linux X11 & Windows:** Frameless, transparent, always-on-top floating window with `x11rb` / Win32 `GetCursorPos`.
- **Procedural Audio & Dual TTS:** 56 pure-Rust synthesized SFX (`22050 Hz` in RAM via `rodio`, zero temp `.wav` files) + `msedge-tts` (`ar-EG-ShakirNeural` / `en-US-GuyNeural`) with in-memory MP3 playback and automatic offline TTS fallback.
- **Arabic RTL & Emoji UI:** Built with `iced` + `cosmic-text` (`Shaping::Advanced`) for Assistant commands, Tasks & Reminders, Open-Meteo Weather, Wikipedia summaries, and safe math (`meval`).
- **Cross-Platform Select-to-Speak:**
  - **Linux Wayland:** Passive `PRIMARY` selection via `zwlr_data_control_manager_v1` (no clipboard overwrite).
  - **Linux X11:** Passive `PRIMARY` selection via `x11rb` + `XFixes`.
  - **Windows:** `GetCursorInfo` (`IBEAM`) + `SendInput` + full clipboard backup/restore.

## Build & Run

```bash
cargo test --workspace
cargo build --release -p titan-app
./target/release/titan-app
```

Quick headless verification:

```bash
./target/release/titan-app --check
```

## Portable Storage Mode

By default, tasks (`tasks.json`), settings (`settings.json`), and profile (`user.json`) are stored in the OS data directory (`~/.local/share/titan-bot` on Linux, `%LOCALAPPDATA%\aititans\titan-bot` on Windows).

To run in **portable mode**, create an empty `portable.txt` file or a `data/` folder next to the executable (`titan-app` / `titan-bot.exe`); all JSON files will then be stored in `./data/` alongside the binary.

## Arch Linux Packaging

```bash
cd packaging/arch
makepkg -si
```

## Windows Build

Static CRT linking (`+crt-static`) is pre-configured in `.cargo/config.toml` for `x86_64-pc-windows-msvc`:

```powershell
cargo build --release -p titan-app
```
