import { expect, it } from "vitest";
import { fixtureBackend } from "$lib/backend/fixtures";
import { originalAddress } from "./address";

it("is the address that the filing itself names", async () => {
  const [filing] = await fixtureBackend.filings("aapl");
  const [statement] = await fixtureBackend.reportedStatements("aapl", "income");
  const figure = statement?.rows.flatMap((row) => row.figures).find(({ state }) => state === "reported");
  if (figure?.state !== "reported") throw new Error("There is no reported number");
  expect(filing?.documents.map(({ url }) => url)).toContain(
    originalAddress(figure.source, figure.source.place),
  );
});
