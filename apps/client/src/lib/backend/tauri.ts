import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { type Backend, pageAddress } from "./backend";
import type { Schema } from "./schema";
import { ANSWERS } from "./types";

/** Must match `PROTOCOL` in `src-tauri/src/filing_pages.rs` and `frame-src` in `tauri.conf.json`. */
const PROTOCOL = "filing";

async function ask<T>(command: string, schema: Schema<T>, input?: Record<string, string>): Promise<T> {
  return schema(await invoke<unknown>(command, input), command);
}

/** The core inside the desktop app. */
export const tauriBackend: Backend = {
  companies: () => ask("companies", ANSWERS.companies),
  filings: (company) => ask("filings", ANSWERS.filings, { company }),
  reportedStatements: (company, statement) =>
    ask("reported_statements", ANSWERS.reported_statements, { company, statement }),
  // Linux uses `filing://localhost/` and Windows `http://filing.localhost/`.
  pageAddress: (company, place) => pageAddress(convertFileSrc("", PROTOCOL), company, place),
};
