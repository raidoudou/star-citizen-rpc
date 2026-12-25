import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1430,
    strictPort: true,
    fs: { allow: [".", "../../data"] },
    // Thousands of build files: watching them freezes the server at startup, and the window stays empty.
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: { target: "es2022" },
  test: { include: ["src/**/*.test.ts"] },
});
