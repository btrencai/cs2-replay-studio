import { defineConfig } from "vite";
export default defineConfig({
  root: "frontend",
  esbuild: { jsx: "automatic" },
  json: { stringify: true },
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "es2022",
    // The lazy sticker catalog is local data, loaded only on opening the picker.
    chunkSizeWarningLimit: 1450,
    rollupOptions: {
      onwarn(warning, warn) {
        if (
          warning.code === "MODULE_LEVEL_DIRECTIVE" &&
          warning.id?.includes("/@heroui/") &&
          warning.message.includes("use client")
        )
          return;
        warn(warning);
      },
    },
  },
});
