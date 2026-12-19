# macshell for Windows

A macOS-style desktop for Windows, written in Rust: menu bar, dock, Spotlight and desktop widgets.
Inspired by [0-ss/MacShell](https://github.com/0-ss/MacShell) (a Linux/Hyprland project).

> **Status:** first version, written without being compiled. If `cargo build` shows an error, fix it or open an issue with the message.

## What is inside

| Part | What it does |
|------|--------------|
| **Menu bar** | Top bar with the active app name, search button, battery and clock. Reserves its space so maximised windows do not cover it. |
| **Dock** | Pinned apps plus running apps, with real icons, a dot under running apps and click to launch or switch. |
| **Spotlight** | `Alt+Space`. Searches Start Menu apps, calculates (`12*(3+4)`) and falls back to a web search. |
| **Widgets** | Now playing (Spotify or any Windows media player), clock and calendar, sitting on the desktop behind your windows. |

## Build

1. Install Rust from <https://rustup.rs>
2. `cargo build --release`
3. Run `target\release\macshell.exe`

No Rust installed? Push this folder to GitHub: the workflow in `.github/workflows/build.yml` builds `macshell.exe` for you (Actions tab, Artifacts).

## Keys and commands

| | |
|--|--|
| `Alt+Space` | Open or close Spotlight (falls back to `Ctrl+Alt+Space` if taken) |
| `Ctrl+Alt+Q` | Quit macshell and restore the taskbar |
| `macshell.exe --reset` | Restore the taskbar and work area if something went wrong |
| `macshell.exe --autostart on` / `off` | Start with Windows |

## Config

`%APPDATA%\macshell\config.json` is created on first run:

```json
{
  "pinned": [{ "name": "Files", "path": "C:\\Windows\\explorer.exe" }],
  "hide_taskbar": true,
  "widgets": true,
  "glass": true,
  "clock_24h": false
}
```

* `pinned`: dock apps, in order (full path to the `.exe`).
* `hide_taskbar`: auto-hides the Windows taskbar so the dock replaces it.
* `glass`: acrylic blur. Turn it off on a weak GPU.

## Known limits

* Arabic text is not shaped by egui, so Arabic song names look broken. English is fine.
* Windows 11 gives the best result (rounded glass). Windows 10 works but with square corners.
* The bar and dock stay on top, including over fullscreen videos.
* Weather, Control Center and window previews are not built yet.
