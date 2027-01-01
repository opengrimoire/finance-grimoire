/** Kinds of errors that the core has. They match `CommandError` in `src-tauri/src/commands.rs`. */
const KINDS = [
  "unknown_company",
  "no_page",
  "unreadable",
  "damaged",
  "not_removed",
  "user_data",
  "wrong_price",
  "window",
  "address_not_allowed",
  "no_browser",
  "not_saved",
  "no_folder",
] as const;
export type ErrorKind = (typeof KINDS)[number];

/** A command of the core failed. The kind tells what the interface can say about it. */
export class CoreError extends Error {
  override readonly name = "CoreError";

  constructor(
    readonly kind: ErrorKind,
    readonly detail: string,
  ) {
    super(`${kind}: ${detail}`);
  }
}

/** Reads what a command threw. Something that no command throws stays as it is. */
export function readError(thrown: unknown): unknown {
  if (typeof thrown !== "object" || thrown === null || !("kind" in thrown) || !("detail" in thrown))
    return thrown;
  const kind = KINDS.find((known) => known === thrown.kind);
  return kind !== undefined && typeof thrown.detail === "string"
    ? new CoreError(kind, thrown.detail)
    : thrown;
}
