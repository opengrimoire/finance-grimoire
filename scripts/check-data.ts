/** Runs the tests that need the original filings or the published files of this machine. */
import { execFileSync } from "node:child_process";
import path from "node:path";

const ROOT = path.resolve(import.meta.dirname, "..");
const PIPELINE = path.join(ROOT, "pipeline");
const PYTHON = ["run", "--locked", "python", "-I"];

execFileSync("uv", [...PYTHON, "-m", "pytest", "-q", "-m", "real"], { cwd: PIPELINE, stdio: "inherit" });
const data = execFileSync("uv", [...PYTHON, "run.py", "folder"], { cwd: PIPELINE, encoding: "utf8" }).trim();
execFileSync(
  "cargo",
  ["test", "--release", "--locked", "-p", "fg-publish", "--test", "real", "--", "--ignored", "--nocapture"],
  { cwd: ROOT, stdio: "inherit", env: { ...process.env, FG_PUBLISHED: path.join(data, "published") } },
);
