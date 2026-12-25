/**
 * Signs the published files with keys for tests and serves them on this device, in the layout of GitHub.
 *
 * With `--app`, it also starts the app for development, which downloads from this server.
 */
import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { existsSync } from "node:fs";
import { cp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";

import { serve } from "./rehearsal-server.ts";
import { ROOT, RULES, dataFolder, publish, run } from "./steps.ts";

/** The browser tests use the port before this one. */
const PORT = 1432;
const APP_OPTION = "--app";

const options = process.argv.slice(2);
const unknown = options.find((option) => option !== APP_OPTION);
if (unknown !== undefined) throw new Error(`Unknown option ${unknown}. The only one is ${APP_OPTION}.`);

const data = dataFolder();
const published = path.join(data, "published");
const folder = path.join(data, "rehearsal");
const keys = path.join(folder, "keys");
const page = path.join(folder, "page");
const root = path.join(keys, "1.root.json");
/** The keys are worth nothing, so their password can be beside them. */
const passwordFile = path.join(folder, "password.txt");

/** Makes the keys once, so an app that was built before still accepts the next list. */
async function makeKeys(): Promise<void> {
  if (existsSync(path.join(page, "metadata", "1.root.json"))) return;
  await rm(folder, { recursive: true, force: true });
  await mkdir(folder, { recursive: true });
  const password = randomUUID();
  await writeFile(passwordFile, password, { mode: 0o600 });
  run(publish("test-keys", RULES, keys), `${password}\n${password}\n`);
  await cp(root, path.join(page, "metadata", "1.root.json"));
}

console.log("The list is being signed. Start the app only when the server runs.");
await makeKeys();
const password = await readFile(passwordFile, "utf8");
const key = path.join(keys, "test-publishing.pem");
run(
  publish("sign", "--withdraw", RULES, path.join(data, "companies"), published, page, key),
  `${password}\n`,
);

const server = await serve({ page, published }, PORT);
const variables = { FG_TRUSTED_ROOT: root, FG_TEST_SERVER: server.address };

if (options.includes(APP_OPTION)) {
  const app = spawn("pnpm", ["run", "app"], {
    cwd: ROOT,
    stdio: "inherit",
    env: { ...process.env, ...variables },
  });
  app.on("error", (error) => {
    console.error(`The app cannot start: ${error.message}`);
    process.exitCode = 1;
    void server.close();
  });
  app.on("exit", (code) => {
    process.exitCode = code ?? 1;
    void server.close();
  });
} else {
  const words = Object.entries(variables).map(([name, value]) => `${name}="${value}"`);
  console.log(`\nThe server runs until you press Ctrl+C. Start the app in another terminal:\n`);
  console.log(`${words.join(" ")} pnpm run app`);
}
