// Renders the README screenshots into docs/screenshots/:
//   cd web; npm run screenshots
//
// Each shot is the app's own UI (Vite dev server) under the real title bar
// (src/titlebar.html), joined into one window image. The app in the exe is
// the same HTML in WebView2 (Chromium), so this is what the window shows.
// The game is a seeded save, so the shots don't change between runs.

import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';
import { createServer } from 'vite';

const web = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const root = resolve(web, '..');
const out = resolve(root, 'docs', 'screenshots');
const BASE_URL = 'http://localhost:5199';
const TITLEBAR_HEIGHT = 32;
const SCALE = 2;

// Fixed clock so the history times are the same on every run.
const NOW = new Date('2026-12-09T20:41:00').getTime();
const minutesAgo = (m) => NOW - m * 60_000;

const player = (overrides) => ({
  life: 40,
  commanderDamage: [0, 0, 0],
  rotation: 0,
  name: 'Player',
  history: [],
  poison: 0,
  isDead: false,
  ...overrides,
});

const SAVE = {
  timestamp: NOW,
  players: [
    player({
      name: 'Alex',
      life: 31,
      commanderDamage: [0, 0, 6], // slots are the other seats in order: Sam, Jo, Riley
      poison: 2,
      history: [
        { kind: 'life', value: 3, timestamp: minutesAgo(2) },
        { kind: 'commander', value: 6, from: 'Riley', timestamp: minutesAgo(6) },
        { kind: 'poison', value: 2, timestamp: minutesAgo(9) },
        { kind: 'life', value: -1, from: 'Sam', timestamp: minutesAgo(12) },
        { kind: 'life', value: -5, timestamp: minutesAgo(15) },
      ],
    }),
    player({ name: 'Sam', life: 27, history: [{ kind: 'life', value: -13, timestamp: minutesAgo(4) }] }),
    player({ name: 'Jo', life: 0, isDead: true, commanderDamage: [0, 0, 21] }),
    player({ name: 'Riley', life: 38, commanderDamage: [0, 0, 2] }),
  ],
};

async function shoot(browser, name, { width, height, act }) {
  const context = await browser.newContext({
    viewport: { width, height: height - TITLEBAR_HEIGHT },
    deviceScaleFactor: SCALE,
    baseURL: BASE_URL,
  });
  const page = await context.newPage();
  await page.addInitScript(
    ([save, now]) => {
      localStorage.setItem('commander-game-state', save);
      Date.now = () => now;
    },
    [JSON.stringify(SAVE), NOW]
  );
  await page.goto('/');
  await page.waitForSelector('[data-testid="life-total-0"]');
  if (act) await act(page);
  await page.evaluate(() => document.fonts.ready);
  const app = await page.screenshot();

  // The title bar, focused, as the shell draws it.
  const bar = await context.newPage();
  await bar.setViewportSize({ width, height: TITLEBAR_HEIGHT });
  await bar.addInitScript(() => {
    window.ipc = { postMessage() {} };
  });
  await bar.setContent(await readFile(resolve(root, 'src', 'titlebar.html'), 'utf8'));
  await bar.evaluate(() => window.__commanderState(true, false));
  const top = await bar.screenshot();

  // Stack them in a canvas: no image library needed.
  const joined = await bar.evaluate(
    async ([a, b]) => {
      const load = (src) =>
        new Promise((ok) => {
          const img = new Image();
          img.onload = () => ok(img);
          img.src = 'data:image/png;base64,' + src;
        });
      const [barImg, appImg] = await Promise.all([load(a), load(b)]);
      const canvas = document.createElement('canvas');
      canvas.width = appImg.width;
      canvas.height = barImg.height + appImg.height;
      const ctx = canvas.getContext('2d');
      ctx.drawImage(barImg, 0, 0);
      ctx.drawImage(appImg, 0, barImg.height);
      return canvas.toDataURL('image/png').split(',')[1];
    },
    [top.toString('base64'), app.toString('base64')]
  );
  await writeFile(resolve(out, `${name}.png`), Buffer.from(joined, 'base64'));
  await context.close();
  console.log('wrote', `docs/screenshots/${name}.png`);
}

const server = await createServer({ root: web, server: { port: 5199, strictPort: true }, logLevel: 'error' });
await server.listen();
const browser = await chromium.launch();
try {
  await mkdir(out, { recursive: true });
  await shoot(browser, 'table', {
    width: 1280,
    height: 800,
    act: async (page) => {
      await page.getByTestId('player-quadrant-0').getByRole('button', { name: /Cmdr \/ Poison/ }).click();
    },
  });
  await shoot(browser, 'history', {
    width: 1280,
    height: 800,
    act: async (page) => {
      await page.getByTestId('life-total-0').click();
    },
  });
  await shoot(browser, 'settings', {
    width: 1280,
    height: 800,
    act: async (page) => {
      await page.getByTitle('Game Settings').click();
    },
  });
  await shoot(browser, 'small-window', {
    width: 430,
    height: 860,
    act: async (page) => {
      await page.getByTestId('player-quadrant-0').getByTitle('Flip view').click();
      await page.waitForTimeout(400);
    },
  });
} finally {
  await browser.close();
  await server.close();
}
