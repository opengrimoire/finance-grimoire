import type { Filing, Place, ReportedStatement, StatementName } from "./types";

/** Everything that the interface can ask the core. */
export interface Backend {
  companies(): Promise<readonly string[]>;
  /** Lists the filings of a company, with the newest first. */
  filings(company: string): Promise<readonly Filing[]>;
  /** Returns a statement of each filing as the company wrote it, with the newest first. */
  reportedStatements(company: string, statement: StatementName): Promise<readonly ReportedStatement[]>;
  /** Returns the address of the page that shows a number, at the number if its place is known. */
  pageAddress(company: string, place: Place): string;
}

/** Joins the path of a page to the root of the protocol. */
export function pageAddress(root: string, company: string, place: Place): string {
  const path = [company, place.accession, place.document].map(encodeURIComponent).join("/");
  return root + path + (place.anchor === null ? "" : `#${encodeURIComponent(place.anchor)}`);
}
