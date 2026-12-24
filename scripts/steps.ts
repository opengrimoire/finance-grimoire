import { execFileSync } from "node:child_process";
import path from "node:path";

/** The folder of the repository. */
export const ROOT = path.resolve(import.meta.dirname, "..");
/** The folder of the rules. */
export const RULES = path.join(ROOT, "data");

/** One command of a longer job. */
export interface Step {
  folder: string;
  command: string;
  args: string[];
}

/** Returns a command of the Python pipeline. */
export function pipeline(...args: string[]): Step {
  return {
    folder: path.join(ROOT, "pipeline"),
    command: "uv",
    args: ["run", "--locked", "python", "-I", ...args],
  };
}

/** Returns a command of the maintainer tool. */
export function publish(...args: string[]): Step {
  return {
    folder: ROOT,
    command: "cargo",
    args: ["run", "--release", "--locked", "--quiet", "-p", "fg-publish", "--", ...args],
  };
}

/** Runs a step in this terminal. A failure is an error. The input takes the place of the keyboard. */
export function run(step: Step, input?: string): void {
  execFileSync(step.command, step.args, {
    cwd: step.folder,
    stdio: [input === undefined ? "inherit" : "pipe", "inherit", "inherit"],
    ...(input === undefined ? {} : { input }),
  });
}

/** Asks the pipeline for the folder with the data of this machine. */
export function dataFolder(): string {
  const step = pipeline("run.py", "folder");
  return execFileSync(step.command, step.args, { cwd: step.folder, encoding: "utf8" }).trim();
}
