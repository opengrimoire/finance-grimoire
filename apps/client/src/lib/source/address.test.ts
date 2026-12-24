import { expect, it } from "vitest";
import { reportedExample } from "$lib/backend/examples";
import { fixtureBackend } from "$lib/backend/fixtures";
import { originalAddress } from "./address";

it("is the address that the filing itself names", async () => {
  const [filing] = await fixtureBackend.filings("aapl");
  const [document] = filing?.documents ?? [];
  if (!filing || !document) throw new Error("There is no filing");
  const { source } = reportedExample("1");
  const { cik, accession, form, filed } = filing;
  const address = originalAddress(
    { ...source, filing: { cik, accession, form, filed } },
    { ...source.place, accession, document: document.name },
  );
  expect(address).toBe(document.url);
});
