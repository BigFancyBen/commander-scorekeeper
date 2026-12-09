// The bridge to the Rust shell. In the desktop app WebView2 provides
// window.ipc; in a plain browser (dev server, tests) every call is a no-op.

type Ipc = { postMessage: (message: string) => void };

const ipc = (): Ipc | undefined => (window as unknown as { ipc?: Ipc }).ipc;

export const isDesktop = () => ipc() !== undefined;

export const send = (message: string) => {
  try {
    ipc()?.postMessage(message);
  } catch {
    // The shell is gone (closing); nothing to do.
  }
};

// Tell the shell the first frame is painted, fonts included, so the window
// appears fully formed instead of flashing blank.
export function signalReady() {
  if (!isDesktop()) return;
  document.fonts.ready.then(() =>
    requestAnimationFrame(() => requestAnimationFrame(() => send('ready')))
  );
}

// F11 toggles full screen, as in a browser, and Esc leaves it.
if (isDesktop()) {
  addEventListener('keydown', (e) => {
    if (e.key === 'F11') {
      e.preventDefault();
      send('fullscreen');
    } else if (e.key === 'Escape') {
      send('escape');
    }
  });
}
