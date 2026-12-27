import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

const backend = "http://127.0.0.1:8080";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  server: {
    port: 5173,
    host: "127.0.0.1",
    proxy: {
      "/health": backend,
      "/login": backend,
      "/register": backend,
      "/auth": backend,
      "/stats": backend,
      "/leads": backend,
      "/clients": backend,
      "/contracts": backend,
      "/applications": backend,
      "/profile": backend,
      "/linkedin": backend,
      "/settings": backend,
      "/scrape": backend,
      "/resumes": backend,
      "/admin": backend,
    },
  },
  test: {
    environment: "jsdom",
    globals: true,
    setupFiles: "./src/test/setup.ts",
    css: false,
  },
});