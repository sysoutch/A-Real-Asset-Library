import path from "node:path";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { "@": path.resolve(import.meta.dirname, "src") } },
  clearScreen: false,
  // Bundled ahead of time, three.js does not find its decoders for packed models.
  optimizeDeps: { exclude: ["three"] },
  worker: { format: "es" },
  // Tauri expects this port, see src-tauri/tauri.conf.json.
  server: { port: 1437, strictPort: true, watch: { ignored: ["**/target/**", "**/src-tauri/**"] } },
  build: { target: "chrome120", chunkSizeWarningLimit: 900 },
});
