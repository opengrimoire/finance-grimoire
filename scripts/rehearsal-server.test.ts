import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterEach, beforeEach, expect, test } from "vitest";

import { type Rehearsal, serve } from "./rehearsal-server.ts";

let folder: string;
let server: Rehearsal;

beforeEach(async () => {
  folder = await mkdtemp(path.join(tmpdir(), "fg-rehearsal-"));
  await mkdir(path.join(folder, "page/metadata"), { recursive: true });
  await mkdir(path.join(folder, "published/batch-1"), { recursive: true });
  await writeFile(path.join(folder, "page/metadata/timestamp.json"), "{}");
  await writeFile(path.join(folder, "published/batch-1/aapl-1-facts.parquet"), "0123456789");
  await writeFile(path.join(folder, "secret.pem"), "a key");
  server = await serve({ page: path.join(folder, "page"), published: path.join(folder, "published") }, 0);
});

afterEach(async () => {
  await server.close();
  await rm(folder, { recursive: true });
});

const DATA_FILE = "releases/download/batch-1/aapl-1-facts.parquet";

test("a data file comes from a temporary address on the same port", async () => {
  const first = await fetch(server.address + DATA_FILE, { redirect: "manual" });
  expect(first.status).toBe(302);
  const target = new URL(first.headers.get("location") ?? "");
  expect(target.origin).toBe(new URL(server.address).origin);
  expect(target.pathname).not.toBe(`/${DATA_FILE}`);
  expect(await (await fetch(target)).text()).toBe("0123456789");
});

test("a download can continue", async () => {
  const rest = await fetch(server.address + DATA_FILE, { headers: { range: "bytes=7-" } });
  expect([rest.status, rest.headers.get("content-range"), await rest.text()]).toEqual([
    206,
    "bytes 7-9/10",
    "789",
  ]);
  const nothing = await fetch(server.address + DATA_FILE, { headers: { range: "bytes=10-" } });
  expect(nothing.status).toBe(416);
});

test("only the files of the two folders are public", async () => {
  const status = async (name: string) => (await fetch(server.address + name)).status;
  expect(await status("page/metadata/timestamp.json")).toBe(200);
  for (const name of [
    "page/metadata/2.root.json",
    "page/metadata",
    "page/..%2Fsecret.pem",
    "page/%2e%2e/secret.pem",
    "secret.pem",
    "",
  ]) {
    expect(await status(name), name).toBe(404);
  }
});
