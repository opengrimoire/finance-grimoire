import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import { fixturePages } from "./vite.fixtures.ts";

/** Must match `devUrl` in `src-tauri/tauri.conf.json`. */
const DEV_PORT = 1430;

export default defineConfig({
  plugins: [tailwindcss(), svelte(), fixturePages()],
  clearScreen: false,
  resolve: { alias: { $lib: fileURLToPath(new URL("./src/lib", import.meta.url)) } },
  server: { port: DEV_PORT, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  // WebKitGTK 2.42 and WebView2 are the oldest targets.
  build: { target: ["safari17", "chrome120"], assetsInlineLimit: 0 },
});
