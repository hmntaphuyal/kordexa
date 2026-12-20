import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

// Tauri sets TAURI_DEV_HOST when developing against a physical mobile device.
// The desktop workflow uses localhost.
const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [react()],
  // Relative asset paths keep the production bundle portable across Tauri's
  // custom protocol on Linux, Windows and macOS.
  base: './',
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: 'ws',
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_*'],
  build: {
    // WebKitGTK on Linux and WKWebView on macOS share modern web standards.
    // Windows WebView2 tracks Chromium.
    target: process.env.TAURI_ENV_PLATFORM === 'windows' ? 'chrome105' : 'safari13',
    sourcemap: Boolean(process.env.TAURI_ENV_DEBUG),
  },
});
