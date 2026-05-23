import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri HMR — używamy stałego portu 5173 (zgodnie z tauri.conf.json devUrl).
// strictPort: true → fail jeśli zajęty, zamiast rotować.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    host: "127.0.0.1",
    watch: {
      // Tauri obserwuje src-tauri/ samodzielnie — nie chcemy żeby Vite re-renderował przy zmianie Rust kodu.
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    target: "esnext",
    sourcemap: true,
  },
});
