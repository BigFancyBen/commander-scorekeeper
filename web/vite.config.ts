import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

// The build is embedded in the Rust exe (see ../build.rs) and served from
// http://app.localhost/, so asset paths stay relative to the root.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  build: {
    target: 'chrome120',
    outDir: 'dist',
    emptyOutDir: true,
    // One small JS file and one CSS file: nothing to gain from splitting.
    modulePreload: false,
    assetsInlineLimit: 0,
    reportCompressedSize: false,
  },
  server: { port: 5199, strictPort: true },
});
