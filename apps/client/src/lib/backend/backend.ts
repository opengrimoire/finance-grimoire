import type {
  CompanyStatus,
  Figure,
  FigureKey,
  Filing,
  ListState,
  PeriodsName,
  Place,
  Preferences,
  ReportedStatement,
  Setting,
  StandardStatement,
  StatementName,
  Summary,
} from "./types";

/** Everything that the interface can ask the core. */
export interface Backend {
  /** Asks the source for a new list of data. The answer also tells why it did not get one. */
  refreshList(): Promise<ListState>;
  /** Calls the function with the companies of the list and of this device, now and after each change. */
  followCompanies(onchange: (companies: readonly CompanyStatus[]) => void): Promise<void>;
  /** Puts a company in the queue. A failure shows in its status. */
  startDownload(company: string): Promise<void>;
  /** Ends a download. The data that was complete before stays. */
  cancelDownload(company: string): Promise<void>;
  /** Removes the files of a company from this device. It can be downloaded again. */
  removeCompany(company: string): Promise<void>;
  /** Names the companies that the user opened, with the last one first. */
  recentCompanies(): Promise<readonly string[]>;
  /** Remembers that the user opened a company now. */
  companyOpened(company: string): Promise<void>;
  /** Returns the last quarter of a company in short, or nothing if it has no periods. */
  summary(company: string): Promise<Summary | null>;
  /** Returns a statement with the same lines for every company. */
  statement(company: string, statement: StatementName, periods: PeriodsName): Promise<StandardStatement>;
  /** Returns a number of a statement with everything that it was calculated from. */
  figure(company: string, key: FigureKey): Promise<Figure | null>;
  /** Lists the filings of a company, with the newest first. */
  filings(company: string): Promise<readonly Filing[]>;
  /** Returns a statement of each filing as the company wrote it, with the newest first. */
  reportedStatements(company: string, statement: StatementName): Promise<readonly ReportedStatement[]>;
  /** Returns the address of the page that shows a number, at the number if its place is known. */
  pageAddress(company: string, place: Place): string;
  /** Fails if the page that shows a number cannot be read. A frame does not tell this. */
  checkPage(company: string, place: Place): Promise<void>;
  preferences(): Promise<Preferences>;
  saveSetting(setting: Setting): Promise<void>;
  /** Shows the window. It is hidden until the interface has the right colors and texts. */
  showWindow(): Promise<void>;
  /** Opens a page of the regulator in the browser of the system. */
  openAddress(address: string): Promise<void>;
}

/** Joins the path of a page to the root of the protocol. */
export function pageAddress(root: string, company: string, place: Place): string {
  const path = [company, place.accession, place.document].map(encodeURIComponent).join("/");
  return root + path + (place.anchor === null ? "" : `#${encodeURIComponent(place.anchor)}`);
}
