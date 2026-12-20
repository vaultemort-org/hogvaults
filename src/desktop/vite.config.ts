import { fileURLToPath } from "node:url";
import { mergeConfig, type Plugin } from "vite";
import frontendConfig from "../frontend/vite.config";

const frontendRoot = fileURLToPath(new URL("../frontend", import.meta.url));
const frontendFeatures = fileURLToPath(new URL("../frontend/src/features.ts", import.meta.url));
const desktopFeatures = fileURLToPath(new URL("web/features.ts", import.meta.url));

export default mergeConfig(frontendConfig, {
  root: frontendRoot,
  plugins: [useDesktopFeatures()],
  server: {
    fs: {
      allow: [fileURLToPath(new URL("..", import.meta.url))],
    },
  },
  build: {
    outDir: fileURLToPath(new URL("dist", import.meta.url)),
    emptyOutDir: true,
  },
});

// The frontend reads its features from src/features.ts, so the desktop build swaps in its own module.
function useDesktopFeatures(): Plugin {
  return {
    name: "use-desktop-features",
    enforce: "pre",
    async resolveId(source, importer, options) {
      if (importer === desktopFeatures) {
        return null;
      }

      const resolved = await this.resolve(source, importer, { ...options, skipSelf: true });
      if (resolved?.id === frontendFeatures) {
        return desktopFeatures;
      }

      return null;
    },
    transformIndexHtml(html) {
      return html.replace("connect-src 'self'", "connect-src 'self' ipc:");
    },
  };
}
