# Claude Code Instructions

Windows desktop build of the MTG Commander life tracker. The web original lives in the badams-homepage repo (`app/commander/`); this repo is a separate copy, not a shared package, so a change there needs a matching change here if it should reach both.

## Layout

- `src/main.rs` — the shell: tao window + two wry/WebView2 child views (title bar, app), IPC, placement, full screen, wake lock (`SetThreadExecutionState`).
- `src/titlebar.html` — the title bar (local HTML; colours copied from `web/src`).
- `build.rs` — runs `npm run build` in `web/` into `OUT_DIR` and writes `assets.rs` (every built file as `include_bytes!`). `cargo build` is the only build command.
- `web/` — Vite + React 19 + Tailwind 4 UI. `src/App.tsx` is the website's `page.tsx`; `components/`, `utils.ts`, `storage.ts`, `types.ts` are copied from it. `src/desktop.ts` is the bridge to the shell (`window.ipc`), a no-op in a browser.
- `install.ps1` — build + install to `%LOCALAPPDATA%\Programs\Commander` with a Start menu shortcut.

## Rules

- Keep the UI the same as the website's: same breakpoints (`useMobileDetection`), same colours, same `data-testid`s. The Playwright tests in `web/e2e` are the website's, pointed at `/`.
- The window is shown only once the app posts `ready` (first paint, fonts loaded) and the title bar has painted, with a 1.5 s cap. Don't show it earlier: it flashes white.
- Both webviews share one WebView2 user-data folder, so they must get identical browser args or the second fails to create.
- The app is served from `http://app.localhost/` (wry custom protocol `app`). Changing that origin loses everyone's saved game (`localStorage`).
- No network at run time: fonts are bundled (`@fontsource-variable/inter`, latin only), no CDN.
- IPC messages: `ready`, `fullscreen`, `escape`, `peek`, `wake:on|off`, `resize:<dir>` from the app; `ready`, `drag`, `minimize`, `close`, `leave`, `fullscreen` from the title bar.

## Check before committing

```powershell
cd web; npm run type-check; npm test
cargo build --release
```
