import { defineConfig } from "@playwright/test";
const executablePath = process.env.CHROMIUM_PATH;
export default defineConfig({
  testDir: "tests",
  workers: 1,
  timeout: 20000,
  use: {
    viewport: { width: 1280, height: 900 },
    launchOptions: executablePath
      ? {
          executablePath,
          args: ["--no-zygote", "--use-gl=angle", "--use-angle=swiftshader"],
        }
      : {},
  },
});
