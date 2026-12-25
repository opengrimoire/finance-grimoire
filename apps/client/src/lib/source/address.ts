import type { Place, Source } from "$lib/backend";

const ARCHIVE = "https://www.sec.gov/Archives/edgar/data";

/** Returns the address of the document at the regulator that shows a number. */
export function originalAddress({ filing }: Source, { accession, document }: Place): string {
  const folder = accession.replaceAll("-", "");
  return `${ARCHIVE}/${String(filing.cik)}/${folder}/${encodeURIComponent(document)}`;
}
