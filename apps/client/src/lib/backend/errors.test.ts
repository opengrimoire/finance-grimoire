import { expect, it } from "vitest";
import { CoreError, readError } from "./errors";

it("an error of the core keeps its kind, and anything else stays as it is", () => {
  const error = readError({ kind: "damaged", detail: "aapl" });
  expect(error).toBeInstanceOf(CoreError);
  expect(error).toMatchObject({ kind: "damaged", detail: "aapl" });
  for (const other of [{ kind: "new_kind", detail: "" }, { kind: "damaged" }, "text", null])
    expect(readError(other)).toBe(other);
});
