import { defineConfig } from "vite";
import { viteSingleFile } from "vite-plugin-singlefile";
export default defineConfig(({ mode }) => ({
  base: "./",
  plugins: mode === "preview" ? [viteSingleFile()] : [],
  build: { target: "es2021", outDir: mode === "preview" ? "preview" : "dist" },
  esbuild: { jsx: "automatic" },
}));
