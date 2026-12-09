# Commander

The MTG Commander life tracker from [badams.dev/commander](https://badams.dev/commander), as a Windows desktop app.

Four players, 40 life, commander damage, poison, `-1 others` with undo, per-player history and rotation, saved between launches. Same layout as the website: the table layout in a normal window, the phone layouts when the window is small.

## Install

Needs Rust (stable), Node.js 22+ and WebView2 (built into Windows 11).

```powershell
.\install.ps1
```

This builds `Commander.exe` (about 1 MB), copies it to `%LOCALAPPDATA%\Programs\Commander` and adds a **Commander** Start menu shortcut. Right-click it there to pin it to the taskbar or Start. Run it again after pulling changes.

## Use

- The middle title-bar button (or F11, or double-clicking the title bar) toggles full screen. Esc leaves it. In full screen, push the mouse to the top edge to get the title bar back.
- **Keep Screen On** in the settings menu keeps the display awake while the app is open.
- Window size, position and full screen are remembered.

## How it works

A Rust shell (tao + wry, the same stack as the Hobbit desktop app) opens one frameless window with two WebView2 views: a 32px title bar and the app. The app is a React + Tailwind build (`web/`) of the website's Commander page. `build.rs` builds it and compiles every file into the exe, served from `http://app.localhost/`, so a launch reads nothing from disk or the network apart from WebView2 itself. The window stays hidden until the first frame is painted (fonts included), so it never flashes white.

The game is saved in the WebView's `localStorage` under `%LOCALAPPDATA%\Commander\WebView2`; window placement is in `%APPDATA%\Commander\window.json`.

## Develop

```powershell
cd web
npm install
npm run dev        # the UI in a browser at http://localhost:5199
npm test           # Playwright, desktop and phone layouts
npm run type-check
```

```powershell
cargo run          # debug build, with devtools (right-click > Inspect)
cargo build --release
```

`COMMANDER_TRACE=1` writes launch timings to `%TEMP%\commander-trace.log`.
