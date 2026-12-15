import { createLogger, defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react(), allowInlineStylesInDev()],
  // scripts/run-dev-env.sh already labels Vite output as [frontend].
  customLogger: createLogger("info", { prefix: "" }),
  server: {
    port: 3000,
    strictPort: true,
    watch: {
      usePolling: true,
    },
    proxy: {
      "/api": "http://127.0.0.1:8000",
      "/health": "http://127.0.0.1:8000",
    },
  },
});

// The dev server injects CSS as inline <style> tags, which the production CSP blocks.
function allowInlineStylesInDev(): Plugin {
  return {
    name: "allow-inline-styles-in-dev",
    apply: "serve",
    transformIndexHtml(html) {
      return html.replace("style-src 'self'", "style-src 'self' 'unsafe-inline'");
    },
  };
}
