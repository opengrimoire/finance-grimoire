/**
 * Uses the installed app as a new user does, on this system and with its own web view.
 *
 * It needs a build with the root of `--site`, a folder that `fixture_site` or a rehearsal made. The variable
 * `WEBVIEW_DRIVER` names the driver of the web view when it is not in the path.
 */
import { type ChildProcess, spawn } from "node:child_process";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:net";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import path from "node:path";
import { parseArgs } from "node:util";

import { serve } from "../../../../scripts/rehearsal-server.ts";
import { Hand, type HandKind } from "./hand.ts";
import { describeFocus } from "./page.ts";
import { BASIC, OFFLINE, ONLINE, type Place, type Step } from "./path.ts";
import { Session, command, until } from "./webdriver.ts";

const IS_WINDOWS = process.platform === "win32";
const DRIVER = process.env["WEBVIEW_DRIVER"] ?? (IS_WINDOWS ? "msedgedriver" : "WebKitWebDriver");
const HOST = "127.0.0.1";
/** The driver of a Windows runner is newer than its web view, and refuses the pair without this option. */
const DRIVER_OPTIONS = IS_WINDOWS ? ["--disable-build-check"] : [];

/** One way to use the app from the start to the end. */
interface Run {
  name: string;
  kind: HandKind;
  isLarge: boolean;
  online: readonly Step[];
  offline: readonly Step[];
}

const WHOLE = { online: ONLINE, offline: OFFLINE };
/** The runs of a test without `--run`. */
const USUAL_RUNS: readonly Run[] = [
  { name: "pointer", kind: "pointer", isLarge: false, ...WHOLE },
  { name: "keyboard", kind: "keyboard", isLarge: false, ...WHOLE },
  { name: "large-text", kind: "pointer", isLarge: true, ...WHOLE },
];
/** Shows that a second package of the same build starts, gets data and shows a filing. */
const START: Run = { name: "start", kind: "pointer", isLarge: false, online: BASIC, offline: [] };
const RUNS: readonly Run[] = [...USUAL_RUNS, START];

const { values } = parseArgs({
  options: {
    app: { type: "string" },
    site: { type: "string" },
    pictures: { type: "string" },
    run: { type: "string", multiple: true },
  },
});
const app = path.resolve(required("app"));
const site = path.resolve(required("site"));
const pictures = path.resolve(required("pictures"));
const wanted = values.run ?? USUAL_RUNS.map(({ name }) => name);

function required(name: "app" | "site" | "pictures"): string {
  const value = values[name];
  if (value === undefined) throw new Error(`Name the ${name} with --${name}.`);
  return value;
}

/** Finds a port that nothing uses. */
async function freePort(): Promise<number> {
  const server = createServer();
  await new Promise<void>((resolve) => server.listen(0, HOST, resolve));
  const { port } = server.address() as AddressInfo;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

/** Starts the driver. The app inherits its variables. */
async function startDriver(
  variables: Record<string, string>,
): Promise<{ address: string; driver: ChildProcess }> {
  const port = await freePort();
  const driver = spawn(DRIVER, [`--port=${String(port)}`, ...DRIVER_OPTIONS], {
    stdio: ["ignore", "inherit", "inherit"],
    env: { ...process.env, ...variables },
  });
  const failure = new Promise<never>((_, reject) => {
    driver.on("error", (error) => {
      reject(new Error(`${DRIVER} does not start`, { cause: error }));
    });
  });
  const address = `http://${HOST}:${String(port)}`;
  const ready = until("a driver that is ready", async () => {
    await command(address, "GET", "/status");
    return true;
  });
  await Promise.race([ready, failure]);
  return { address, driver };
}

const capabilities = IS_WINDOWS
  ? { browserName: "webview2", "ms:edgeOptions": { binary: app, args: [] } }
  : { "webkitgtk:browserOptions": { binary: app, args: [] } };

/** Opens the app, does the steps and closes it. */
async function use(address: string, run: Run, exports: string, steps: readonly Step[]): Promise<void> {
  const session = await Session.open(address, capabilities);
  const picture = async (name: string): Promise<void> => {
    await writeFile(path.join(pictures, `${run.name}-${name}.png`), await session.picture());
  };
  const place: Place = { hand: new Hand(session, run.kind), exports, isLarge: run.isLarge, picture };
  try {
    for (const step of steps) {
      const start = performance.now();
      try {
        await step.run(place);
      } catch (error) {
        await picture("failed");
        const focus = await session.run(describeFocus);
        throw new Error(`${run.name}: cannot ${step.name}. The focus is on ${focus}.`, { cause: error });
      }
      console.log(`${run.name}: ${step.name}, ${((performance.now() - start) / 1000).toFixed(1)} s`);
    }
  } finally {
    await session.close();
  }
}

await mkdir(pictures, { recursive: true });
const unknown = wanted.filter((name) => RUNS.every((run) => run.name !== name));
if (unknown.length > 0) throw new Error(`There is no run with the name ${unknown.join(", ")}.`);
for (const run of RUNS.filter(({ name }) => wanted.includes(name))) {
  const folder = await mkdtemp(path.join(tmpdir(), "finance-grimoire-"));
  const exports = path.join(folder, "exports");
  await mkdir(exports);
  const server = await serve({ page: path.join(site, "page"), published: path.join(site, "published") }, 0);
  const { address, driver } = await startDriver({
    FG_APP_DATA: path.join(folder, "profile"),
    FG_EXPORT_FOLDER: exports,
    FG_TEST_SERVER: server.address,
    TAURI_WEBVIEW_AUTOMATION: "true",
  });
  try {
    await use(address, run, exports, run.online);
    await server.close();
    if (run.offline.length > 0) await use(address, run, exports, run.offline);
  } finally {
    driver.kill();
    // The second time, it is closed already.
    await server.close().catch(() => undefined);
    await rm(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
}
