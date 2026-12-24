import { defineConfig } from "@playwright/test";

/** Another port than development, so both can run at the same time. */
const PORT = 1431;

export default defineConfig({
  testDir: "tests/browser",
  outputDir: "node_modules/.cache/playwright",
  forbidOnly: Boolean(process.env["CI"]),
  workers: 2,
  reporter: "line",
  use: { baseURL: `http://localhost:${String(PORT)}`, browserName: "chromium" },
  projects: [
    { name: "checks", testIgnore: "shots.spec.ts" },
    { name: "shots", testMatch: "shots.spec.ts" },
  ],
  webServer: {
    command: `pnpm exec vite --mode fixtures --port ${String(PORT)}`,
    port: PORT,
    reuseExistingServer: false,
  },
});
