import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";

// Dev-only bridge for the project-root sticker snapshot. The Vite root is
// `frontend/`, so `/assets/stickers.json` would otherwise hit the SPA fallback
// and return index.html. Production builds use the Tauri `sticker_catalog`
// command instead, keeping this file out of `dist/`.
function stickerCatalogDev(): Plugin {
  const file = fileURLToPath(
    new URL("./assets/stickers.json", import.meta.url),
  );
  return {
    name: "sticker-catalog-dev",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        if (req.url?.split("?", 1)[0] !== "/assets/stickers.json") {
          next();
          return;
        }
        try {
          const body = readFileSync(file);
          res.statusCode = 200;
          res.setHeader("Content-Type", "application/json; charset=utf-8");
          res.setHeader("Cache-Control", "no-cache");
          res.end(body);
        } catch (err) {
          next(err);
        }
      });
    },
  };
}

export default defineConfig({
  root: "frontend",
  plugins: [stickerCatalogDev()],
  esbuild: { jsx: "automatic" },
  json: { stringify: true },
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "es2022",
    // The lazy sticker catalog is local data, loaded only on opening the picker.
    chunkSizeWarningLimit: 1450,
  },
});
