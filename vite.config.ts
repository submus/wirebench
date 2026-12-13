import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// Tauri expects a fixed port and its own env vars; the browser build uses relative paths so it can be hosted anywhere.
export default defineConfig({
  plugins: [svelte()],
  base: './',
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  // pdf.js is large but only loads when a PDF is opened.
  build: { target: 'es2022', outDir: 'dist', chunkSizeWarningLimit: 1200 },
});
