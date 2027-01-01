import type { Place, Source } from "$lib/backend";

const ARCHIVE = "https://www.sec.gov/Archives/edgar/data";

/**
 * Returns the address of the document at the regulator that shows a number. Only the SEC keeps each document
 * at an address that follows from its filing, so a number of another source has none.
 */
export function originalAddress({ filing }: Source, { accession, document }: Place): string | undefined {
  if (filing.source !== "sec" || filing.cik === null) return undefined;
  const folder = accession.replaceAll("-", "");
  return `${ARCHIVE}/${String(filing.cik)}/${folder}/${encodeURIComponent(document)}`;
}
