# Commander

The MTG Commander life tracker from [badams.dev/commander](https://badams.dev/commander), as a Windows desktop app.

Four players, 40 life, commander damage, poison, `-1 others` with undo, per-player history and rotation, saved between launches. Same layout as the website: the table layout in a normal window, the phone layouts when the window is small.

![Commander mid-game: four players, one knocked out, commander damage and poison open](docs/screenshots/table.png)

## Install

Download **Commander-Setup.exe** from the [latest release](https://github.com/BigFancyBen/commander-scorekeeper/releases/latest) and run it. It installs for your user only (no admin prompt) and adds Commander to the Start menu; right-click it there to pin it to the taskbar.

The exe isn't code-signed, so Windows SmartScreen may say it "protected your PC" the first time: click **More info → Run anyway**.

Windows 11 has everything it needs. On Windows 10, if it says WebView2 is missing, it offers the download page.

Uninstall from Settings → Apps → Installed apps. That also removes the saved game.

## Updates

A few seconds after launch Commander checks the latest GitHub release. When there is a newer one, a green download arrow appears in the title bar; clicking it installs the update and reopens the app. Nothing downloads until it's clicked.

## Use

- The middle title-bar button (or F11, or double-clicking the title bar) toggles full screen. Esc leaves it. In full screen, push the mouse to the top edge to get the title bar back.
- **Keep Screen On** in the settings menu keeps the display awake while the app is open.
- Window size, position and full screen are remembered.

| History | Settings | Small window |
| --- | --- | --- |
| ![A player's history: life, commander damage and poison changes with times](docs/screenshots/history.png) | ![Game settings: player names, keep screen on, reset](docs/screenshots/settings.png) | ![A narrow window uses the phone layout, with one player flipped to face across the table](docs/screenshots/small-window.png) |

## How it works

A Rust shell (tao + wry, the same stack as the Hobbit desktop app) opens one frameless window with two WebView2 views: a 32px title bar and the app. The app is a React + Tailwind build (`web/`) of the website's Commander page. `build.rs` builds it and compiles every file into the exe, served from `http://app.localhost/`, so a launch reads nothing from disk or the network apart from WebView2 itself. The window stays hidden until the first frame is painted (fonts included), so it never flashes white.

The game is saved in the WebView's `localStorage` under `%LOCALAPPDATA%\Commander\WebView2`; window placement is in `%APPDATA%\Commander\window.json`.

## Develop

Needs Rust (stable) and Node.js 22+.

```powershell
cd web
npm install
npm run dev        # the UI in a browser at http://localhost:5199
npm test           # Playwright, desktop and phone layouts
npm run type-check
```

```powershell
cargo run          # debug build, with devtools (right-click > Inspect); never checks for updates
cargo build --release
.\install.ps1      # build and install this checkout over the installed copy
```

`npm run screenshots` (in `web/`) re-renders the images in `docs/screenshots/` from a seeded game: the real UI under the real title bar.

`COMMANDER_TRACE=1` writes launch timings to `%TEMP%\commander-trace.log`. `COMMANDER_NO_UPDATE=1` skips the update check; `COMMANDER_UPDATE_FEED=<url>` points it at another release JSON (for testing against a local server).

## Release

```powershell
.\scripts
elease.ps1 0.3.0
```

Sets the version in `Cargo.toml`, commits, tags `v0.3.0` and pushes. The tag starts `.github/workflows/release.yml`, which builds the installer (Inno Setup, `installer/commander.iss`) and publishes the release that installed copies update to.
