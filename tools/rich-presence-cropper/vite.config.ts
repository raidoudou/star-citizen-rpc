import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1430, strictPort: true, fs: { allow: [".", "../../data"] } },
  build: { target: "es2022" },
  test: { include: ["src/**/*.test.ts"] },
});
