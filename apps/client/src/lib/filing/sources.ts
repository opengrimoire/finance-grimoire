import type { SourceName } from "$lib/backend";

/** What the app can do with the filings of a source. */
interface Traits {
  /** The app shows the documents as pages. Without pages, it has only their numbers. */
  readonly hasPages: boolean;
  /** The address of a document opens in a browser at any time, without a search at the regulator first. */
  readonly opens: boolean;
  /** People know the forms by their codes, such as 10-K. */
  readonly namesByCode: boolean;
}

/** The sources of filings with what each one allows. */
export const TRAITS: Readonly<Record<SourceName, Traits>> = {
  sec: { hasPages: true, opens: true, namesByCode: true },
  cnbv: { hasPages: false, opens: false, namesByCode: false },
};
