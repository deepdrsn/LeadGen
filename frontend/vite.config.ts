import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

const backend = "http://127.0.0.1:8080";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  server: {
    port: 5173,
    host: "127.0.0.1",
    proxy: {
      "/health": {
        target: backend,
        changeOrigin: true,
        secure: false,
      },
      "/login": {
        target: backend,
        changeOrigin: true,
        secure: false,
        configure: (proxy, options) => {
          proxy.on("proxyReq", (proxyReq, req, res) => {
            if (req.path === "/login") {
              proxyReq.setHeader("Content-Type", "application/json");
            }
          });
        },
      },
      "/register": {
        target: backend,
        changeOrigin: true,
        secure: false,
        configure: (proxy, options) => {
          proxy.on("proxyReq", (proxyReq, req, res) => {
            if (req.path === "/register") {
              proxyReq.setHeader("Content-Type", "application/json");
            }
          });
        },
      },
      "/auth": {
        target: backend,
        changeOrigin: true,
        secure: false,
      },
      "/stats": {
        target: backend,
        changeOrigin: true,
        secure: false,
      },
      "/leads": {
        target: backend,
        changeOrigin: true,
        secure: false,
      },
      "/clients": {
        target: backend,
        changeOrigin: true,
        secure: false,
      },
      "/contracts": {
        target: backend,
        changeOrigin: true,
        secure: false,
      },
      "/applications": {
        target: backend,
        changeOrigin: true,
        secure: false,
      },
      "/profile": {
        target: backend,
        changeOrigin: true,
        secure: false,
      },
      "/linkedin": {
        target: backend,
        changeOrigin: true,
        secure: false,
      },
      "/settings": {
        target: backend,
        changeOrigin: true,
        secure: false,
      },
      "/scrape": {
        target: backend,
        changeOrigin: true,
        secure: false,
      },
      "/resumes": {
        target: backend,
        changeOrigin: true,
        secure: false,
      },
      "/admin": {
        target: backend,
        changeOrigin: true,
        secure: false,
      },
    },
  },
  test: {
    environment: "jsdom",
    globals: true,
    setupFiles: "./src/test/setup.ts",
    css: false,
  },
});