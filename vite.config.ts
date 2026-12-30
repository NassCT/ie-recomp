import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { localeMetadataPlugin } from "./scripts/locale-metadata.mjs";

// Settings recommended by Tauri: fixed port, no screen clearing.
export default defineConfig({
  plugins: [react(), localeMetadataPlugin()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: { target: "es2022", sourcemap: false },
});
