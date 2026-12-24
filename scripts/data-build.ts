import { execFileSync } from "node:child_process";
import path from "node:path";

const ROOT = path.resolve(import.meta.dirname, "..");
const RULES = path.join(ROOT, "data");

/** Options of one build. */
export interface BuildOptions {
  /** Companies such as `aapl`. An empty list means all. */
  companies: string[];
  /** Writes the companies again as one new batch. */
  renew: boolean;
}

/** One command of the build. */
export interface Step {
  folder: string;
  command: string;
  args: string[];
}

/** Reads the arguments of the command line. An unknown option is an error. */
export function readOptions(args: string[]): BuildOptions {
  const companies = args.filter((argument) => !argument.startsWith("--"));
  const options = args.filter((argument) => argument.startsWith("--"));
  const unknown = options.find((option) => option !== "--renew");
  if (unknown !== undefined) throw new Error(`Unknown option ${unknown}. The only one is --renew.`);
  if (options.length > 0 && companies.length === 0) throw new Error("--renew needs the companies to renew.");
  return { companies, renew: options.length > 0 };
}

function pipeline(...args: string[]): Step {
  return {
    folder: path.join(ROOT, "pipeline"),
    command: "uv",
    args: ["run", "--locked", "python", "-I", "run.py", ...args],
  };
}

function publish(...args: string[]): Step {
  return {
    folder: ROOT,
    command: "cargo",
    args: ["run", "--release", "--locked", "--quiet", "-p", "fg-publish", "--", ...args],
  };
}

/** Returns the steps in their order. Each one needs the result of the step before it. */
export function buildSteps({ companies, renew }: BuildOptions, dataFolder: string): Step[] {
  const source = path.join(dataFolder, "companies");
  const published = path.join(dataFolder, "published");
  return [
    pipeline("download", ...companies),
    pipeline("extract", ...companies),
    pipeline("reference", ...companies),
    publish("compare", RULES, source, ...companies),
    publish("pack", ...(renew ? ["--renew"] : []), RULES, source, published, ...companies),
  ];
}

if (import.meta.main) {
  const options = readOptions(process.argv.slice(2));
  const folder = pipeline("folder");
  const dataFolder = execFileSync(folder.command, folder.args, {
    cwd: folder.folder,
    encoding: "utf8",
  }).trim();
  for (const step of buildSteps(options, dataFolder)) {
    execFileSync(step.command, step.args, { cwd: step.folder, stdio: "inherit" });
  }
}
