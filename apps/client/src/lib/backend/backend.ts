import type { FileFormat, Workbook } from "$lib/export/workbook";
import type {
  About,
  CompanyStatus,
  Figure,
  FigureKey,
  Filing,
  Language,
  ListState,
  Outlook,
  PeriodsName,
  Place,
  Preferences,
  Quarter,
  ReportedStatement,
  Section,
  Setting,
  StandardStatement,
  StatementName,
  Summary,
  Valuation,
  Worth,
} from "./types";

/** What the title bar of the app does with the window of the system. */
export interface AppWindow {
  minimize(): Promise<void>;
  /** Fills the screen, or goes back to the size before. */
  toggleMaximize(): Promise<void>;
  isMaximized(): Promise<boolean>;
  close(): Promise<void>;
}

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
  /** Returns the ratios of the statements. They have the form of a statement. */
  ratios(company: string, periods: PeriodsName): Promise<StandardStatement>;
  /** Returns the ratios with the price of the shares: the price of each time, and the one that counts now. */
  valuation(company: string, periods: PeriodsName): Promise<Valuation>;
  /** Returns a number of a statement or a ratio with everything that it was calculated from. */
  figure(company: string, key: FigureKey): Promise<Figure | null>;
  /** Returns a ratio with the price that counts now, with everything that it was calculated from. */
  figureNow(company: string, measure: string): Promise<Figure | null>;
  /** Returns many numbers of a company in the order of their keys. Each one has all its inputs. */
  figures(company: string, keys: readonly FigureKey[]): Promise<readonly Figure[]>;
  /** Returns many ratios with the price that counts now, in the order of their names. */
  figuresNow(company: string, measures: readonly string[]): Promise<readonly Figure[]>;
  /** Returns what a company is worth now, with the newest prices of the SEC or the ones that the user typed. */
  worth(company: string): Promise<Worth>;
  /** Returns the forecast of the revenue. The first time takes a second or two. */
  forecast(company: string): Promise<Outlook>;
  /** Returns the forecast that was made on a day for a quarter, with everything that it was made from. */
  forecastFigure(company: string, quarter: Quarter, day: string): Promise<Figure | null>;
  /** Returns the revenue of a quarter as it was known on a day. */
  revenueOn(company: string, quarter: Quarter, day: string): Promise<Figure | null>;
  /**
   * Returns every number of the forecast: first the next quarters, then the forecast and the real number of each
   * past forecast.
   */
  outlookFigures(company: string): Promise<readonly Figure[]>;
  /** Stores the prices of a day that the user typed, one for each symbol. They stay on this device. */
  typePrices(company: string, day: string, values: Readonly<Record<string, string>>): Promise<Worth>;
  /** Forgets the prices that the user typed for a company. */
  removeTypedPrices(company: string): Promise<Worth>;
  /** Lists the filings of a company, with the newest first. */
  filings(company: string): Promise<readonly Filing[]>;
  /**
   * Returns a statement as the company wrote it, or nothing if the filing does not have it. Without a filing,
   * it is the newest one that has the statement.
   */
  reportedStatement(
    company: string,
    statement: StatementName,
    accession?: string,
  ): Promise<ReportedStatement | null>;
  /**
   * Finds the part of a page that shows a number, and returns its address. The address ends at the number if
   * its place is known. This fails if the page cannot be read, because a frame does not tell it.
   */
  pageAddress(company: string, place: Place, language: Language): Promise<PageAddress>;
  /** Finds the sections of a document in its table of contents. Not every document has one. */
  pageSections(company: string, accession: string, document: string): Promise<readonly Section[]>;
  preferences(): Promise<Preferences>;
  /** Tells the version of the app and where its data comes from. */
  about(): Promise<About>;
  saveSetting(setting: Setting): Promise<void>;
  /** Shows the window. It is hidden until the interface has the right colors and texts. */
  showWindow(): Promise<void>;
  readonly window: AppWindow;
  /** Opens a page of the regulator in the browser of the system. */
  openAddress(address: string): Promise<void>;
  /** Asks the user for a place and writes a file. Returns its name, or nothing if the user closed the dialog. */
  saveExport(file: ExportFile): Promise<string | null>;
  /** Shows the last saved file in its folder. */
  openExportFolder(): Promise<void>;
}

/** A file to write. */
export interface ExportFile {
  readonly workbook: Workbook;
  readonly format: FileFormat;
  /** A name to start with, without the ending. The core makes it valid. */
  readonly name: string;
  /** Title of the dialog. */
  readonly title: string;
}

/** The part of a page that the frame shows. */
export interface PagePart {
  /** Number of the part, from 1. */
  readonly part: number;
  /** Language of the links to the other parts. */
  readonly language: Language;
}

/** A page that the frame can show. */
export interface PageAddress {
  readonly address: string;
  /** The page does not have the place, so it opens at its start. */
  readonly lost: boolean;
}

/** Joins the path of a part of a page to the root of the protocol. */
export function pageAddress(
  root: string,
  company: string,
  place: Place,
  { part, language }: PagePart,
): string {
  const path = [company, place.accession, place.document].map(encodeURIComponent).join("/");
  const anchor = place.anchor === null ? "" : `#${encodeURIComponent(place.anchor)}`;
  return `${root}${path}?part=${String(part)}&language=${language}${anchor}`;
}
