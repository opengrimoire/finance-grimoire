import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

const VARIABLE = "FG_TRUSTED_ROOT";
const MARK_FILE = "crates/fg-updates/src/test_mark.rs";

/** Reads the name of the entry that marks a root for tests. */
function testMark(): string {
  const mark = /TEST_MARK: &str = "([^"]+)"/u.exec(readFileSync(MARK_FILE, "utf8"))?.[1];
  if (mark === undefined) throw new Error(`${MARK_FILE} has no mark`);
  return mark;
}

/** Starts a release build that has to stop, and returns what it wrote. */
function refusedBuild(root: string): string {
  const { error, status, stderr } = spawnSync(
    "cargo",
    ["check", "--release", "--locked", "--package", "finance-grimoire"],
    { encoding: "utf8", env: { ...process.env, [VARIABLE]: root } },
  );
  if (error) throw error;
  if (status === 0) throw new Error("The release build did not stop");
  return stderr;
}

const folder = mkdtempSync(path.join(tmpdir(), "release-root-"));
try {
  const testRoot = path.join(folder, "root.json");
  writeFileSync(testRoot, JSON.stringify({ signed: { [testMark()]: true }, signatures: [] }));
  const cases: readonly (readonly [root: string, message: string])[] = [
    ["", `a release build needs a trusted root in ${VARIABLE}`],
    [testRoot, "a release build refuses a root that was made for tests"],
  ];
  for (const [root, message] of cases) {
    const output = refusedBuild(root);
    if (!output.includes(message))
      throw new Error(`The release build stopped for another reason:\n${output}`);
  }
  console.log("A release build stops without a root and with a root for tests.");
} finally {
  rmSync(folder, { recursive: true });
}
