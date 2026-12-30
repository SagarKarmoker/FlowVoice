import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// The dev server port is fixed: `tauri.conf.json` points devUrl at it.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1421,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: {
    target: "es2022",
    rollupOptions: {
      input: { main: "index.html", widget: "widget.html" },
    },
  },
});