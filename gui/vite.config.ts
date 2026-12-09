import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Tauri's dev window loads from this fixed port (tauri.conf.json devUrl).
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  // fs.allow: the welcome dialog bundles ../.github/release-notes, outside gui/.
  server: { port: 1420, strictPort: true, fs: { allow: [".."] } },
  test: { include: ["src/**/*.test.ts"] },
});
