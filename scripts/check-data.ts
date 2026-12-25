/** Runs the tests that need the original filings or the published files of this machine. */
import path from "node:path";

import { ROOT, dataFolder, pipeline, run } from "./steps.ts";

run(pipeline("-m", "pytest", "-q", "-m", "real"));
process.env["FG_PUBLISHED"] = path.join(dataFolder(), "published");
run({
  folder: ROOT,
  command: "cargo",
  args: [
    "test",
    "--release",
    "--locked",
    "-p",
    "fg-publish",
    "--test",
    "real",
    "--",
    "--ignored",
    // One of the tests measures time, so nothing runs beside it.
    "--test-threads=1",
    "--nocapture",
  ],
});
