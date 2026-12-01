import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Vitest reads this file too and runs the tests in Node (its default).
export default defineConfig({
  plugins: [react()],
  // The bundled example project lives in ../examples.
  server: { fs: { allow: [".."] } },
});
