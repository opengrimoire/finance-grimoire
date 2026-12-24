import type { Backend } from "./backend";

export type { Backend } from "./backend";
export type * from "./types";
export { LANGUAGES, STATEMENTS, THEMES } from "./types";

/** Loads the core of this build. The build tool removes the branch that it does not need. */
export async function loadBackend(): Promise<Backend> {
  if (import.meta.env.MODE === "fixtures") return (await import("./fixtures")).fixtureBackend;
  return (await import("./tauri")).tauriBackend;
}
