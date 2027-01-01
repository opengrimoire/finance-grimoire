import type { Backend } from "./backend";

export type { AppWindow, Backend, ExportFile } from "./backend";
export { CoreError } from "./errors";
export type * from "./types";
export { causeOf, COMPARISONS, LANGUAGES, METHODS, PERIODS, SOURCES, STATEMENTS, THEMES } from "./types";

/** Loads the core of this build. The build tool removes the branch that it does not need. */
export async function loadBackend(): Promise<Backend> {
  if (import.meta.env.MODE === "fixtures") return (await import("./fixtures")).fixtureBackend;
  return (await import("./tauri")).tauriBackend;
}
