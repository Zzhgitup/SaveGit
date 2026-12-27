import { defineConfig } from "@playwright/test";
export default defineConfig({
  testDir: "tests",
  timeout: 30000,
  workers: 2,
  fullyParallel: true,
  webServer: {
    command: "npm run preview -- --port 5176 --strictPort",
    url: "http://localhost:5176",
  },
  use: {
    baseURL: "http://localhost:5176",
    launchOptions: { executablePath: process.env.CHROMIUM_BIN || undefined },
    viewport: { width: 1180, height: 790 },
    locale: "zh-CN",
    timezoneId: "Asia/Shanghai",
  },
});
