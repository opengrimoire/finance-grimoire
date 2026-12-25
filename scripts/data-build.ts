import path from "node:path";

import { type Step, RULES, dataFolder, pipeline, publish, run } from "./steps.ts";

/** Options of one build. */
export interface BuildOptions {
  /** Companies such as `aapl`. An empty list means all. */
  companies: string[];
  /** Writes the companies again as one new batch. */
  renew: boolean;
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

/** Returns the steps in their order. Each one needs the result of the step before it. */
export function buildSteps({ companies, renew }: BuildOptions, folder: string): Step[] {
  const source = path.join(folder, "companies");
  const published = path.join(folder, "published");
  return [
    pipeline("run.py", "download", ...companies),
    pipeline("run.py", "extract", ...companies),
    pipeline("run.py", "reference", ...companies),
    pipeline("run.py", "prices", ...companies),
    publish("compare", RULES, source, ...companies),
    publish("pack", ...(renew ? ["--renew"] : []), RULES, source, published, ...companies),
  ];
}

if (import.meta.main) {
  const options = readOptions(process.argv.slice(2));
  for (const step of buildSteps(options, dataFolder())) run(step);
}
