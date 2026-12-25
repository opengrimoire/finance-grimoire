import { type Backend, pageAddress } from "./backend";
import { CoreError } from "./errors";
import type { Schema } from "./schema";
import {
  type About,
  ANSWERS,
  type CompanyStatus,
  type Figure,
  type Preferences,
  type Quarter,
  type Span,
} from "./types";

/** Where the choices of a test stay when the page loads again. */
const CHOICES = "choices";
/** Where a test finds the last address that a link opened. */
const OPENED = "opened";
/** Where a test finds what the title bar did with the window. */
const WINDOW = "window";
/** Where a test puts the state of the list of data that it wants. */
const LIST = "list";
/** Where a test puts the companies that it wants. An event with this name on the window shows them. */
const COMPANIES = "companies";
/** Where the companies stay that a test opened. */
const RECENT = "recent";
/** Where a test says what happens in the dialog that saves a file, `closed` or `failed`. Else the file is saved. */
const SAVING = "saving";
/** The event on the window that has a saved file. */
const SAVED = "saved";
/** Where the companies stay that have typed prices. */
const TYPED = "typed";
/** These must match the routes in `vite.fixtures.ts`. */
const NUMBERS = "/numbers/";
const FORECASTS = "/forecasts/";
const PAGES = "/filing/";
const PARTS = "/parts/";

/** The measure of the forecast. */
const REVENUE = "revenue";

/** Bytes to download again after a company was removed. */
const REMOVED_SIZE = 5_300_000;

/** The app without its own server. */
const ABOUT: About = {
  version: "0.1.0",
  source: {
    address: "https://opengrimoire.github.io/finance-grimoire-data/",
    hosts: ["opengrimoire.github.io", "github.com", "githubusercontent.com"],
  },
};
const FIRST_START: Preferences = {
  theme: "system",
  language: null,
  panel_share: null,
  chart_band: null,
  kept: true,
};

const answers = import.meta.glob<unknown>("../../../fixtures/answers/**/*.json", { import: "default" });

async function read<T>(name: string, schema: Schema<T>): Promise<T> {
  const load = answers[`../../../fixtures/answers/${name}.json`];
  if (!load) throw new Error(`There is no recorded answer for ${name}`);
  return schema(await load(), name);
}

function choices(): Preferences {
  const stored = localStorage.getItem(CHOICES);
  return stored === null ? FIRST_START : ANSWERS.preferences(JSON.parse(stored), CHOICES);
}

async function companies(): Promise<readonly CompanyStatus[]> {
  const wanted = localStorage.getItem(COMPANIES);
  return wanted === null
    ? read("companies", ANSWERS.companies)
    : ANSWERS.companies(JSON.parse(wanted), COMPANIES);
}

/** Changes a company as the core does it, and tells the interface. */
async function change(id: string, to: Partial<CompanyStatus>): Promise<void> {
  const changed = (await companies()).map((company) => (company.id === id ? { ...company, ...to } : company));
  localStorage.setItem(COMPANIES, JSON.stringify(changed));
  dispatchEvent(new Event(COMPANIES));
}

function recent(): readonly string[] {
  const stored = localStorage.getItem(RECENT);
  return stored === null ? [] : ANSWERS.recent_companies(JSON.parse(stored), RECENT);
}

/** The large recorded answers that a test asked for, by their address. */
const files = new Map<string, Promise<unknown>>();

/** Finds a part of a large recorded answer by its names. */
async function findIn(route: string, company: string, ...names: readonly string[]): Promise<unknown> {
  const { ready } = (await companies()).find(({ id }) => id === company) ?? { ready: false };
  if (!ready) throw new CoreError("unknown_company", company);
  const address = route + company;
  let file = files.get(address);
  if (file === undefined) {
    file = fetch(address).then((answer): Promise<unknown> => {
      if (!answer.ok) throw new Error(`There is no recorded answer at ${address}`);
      return answer.json();
    });
    files.set(address, file);
  }
  return names.reduce<unknown>(
    (part, name) => (typeof part === "object" && part !== null ? Reflect.get(part, name) : undefined),
    await file,
  );
}

/** Finds a recorded answer by its names. The numbers of a company are one large file. */
const find = (company: string, ...names: readonly string[]): Promise<unknown> =>
  findIn(NUMBERS, company, ...names);

/** Finds an answer that depends on the typed price of the company, if it has one. */
const findPriced = (company: string, ...names: readonly string[]): Promise<unknown> =>
  localStorage.getItem(TYPED) === company ? find(company, "typed", ...names) : find(company, ...names);

/** `span_name` in `src-tauri/src/commands.rs` makes the same names. */
const nameOf = (span: Span): string =>
  span.kind === "year" ? span.kind : `${span.kind}-${String(span.quarter)}`;

/** The recorded forecasts use these names. */
const nameOfQuarter = ({ year, quarter }: Quarter): string => `${String(year)}-${String(quarter)}`;

/** Every question comes from a table, so one without a number is a mistake. */
const all = <T>(asked: readonly T[], ask: (one: T) => Promise<Figure | null>): Promise<Figure[]> =>
  Promise.all(
    asked.map(async (one) => {
      const figure = await ask(one);
      if (figure === null) throw new CoreError("unreadable", `no answer for ${JSON.stringify(one)}`);
      return figure;
    }),
  );

const isMaximized = (): boolean => localStorage.getItem(WINDOW) === "maximized";

/** Remembers what happened to the window. The page learns about a new size as in the app. */
function changeWindow(state: "normal" | "minimized" | "maximized" | "closed"): Promise<void> {
  localStorage.setItem(WINDOW, state);
  dispatchEvent(new Event("resize"));
  return Promise.resolve();
}

/** Answers that the core gave before. They serve tests and screenshots, and are never in a release. */
export const fixtureBackend: Backend = {
  refreshList: () => {
    const wanted = localStorage.getItem(LIST);
    return wanted === null
      ? read("list", ANSWERS.refresh_list)
      : Promise.resolve(ANSWERS.refresh_list(JSON.parse(wanted), LIST));
  },
  followCompanies: async (onchange) => {
    addEventListener(COMPANIES, () => void companies().then(onchange));
    onchange(await companies());
  },
  startDownload: (company) => change(company, { step: { name: "waiting" } }),
  cancelDownload: (company) => change(company, { step: { name: "idle" }, done: 0 }),
  removeCompany: (company) =>
    change(company, { ready: false, size: REMOVED_SIZE, done: 0, used: 0, step: { name: "idle" } }),
  recentCompanies: () => Promise.resolve(recent()),
  companyOpened: (company) => {
    const others = recent().filter((id) => id !== company);
    localStorage.setItem(RECENT, JSON.stringify([company, ...others]));
    return Promise.resolve();
  },
  summary: async (company) => ANSWERS.summary(await find(company, "summary"), "summary"),
  statement: async (company, statement, periods) =>
    ANSWERS.statement(await find(company, "statements", `${statement}-${periods}`), statement),
  ratios: async (company, periods) =>
    ANSWERS.ratios(await find(company, "statements", `ratios-${periods}`), "ratios"),
  valuation: async (company, periods) =>
    ANSWERS.valuation(await findPriced(company, "valuation", "tables", periods), "valuation"),
  figure: async (company, { year, span, measure }) => {
    const found = await find(company, "figures", `${String(year)}-${nameOf(span)}`, measure);
    // The history of the forecast is longer than the statements that a test has.
    if (found === undefined && measure === REVENUE && span.kind === "quarter") {
      const name = nameOfQuarter({ year, quarter: span.quarter });
      return ANSWERS.figure((await findIn(FORECASTS, company, "history", name)) ?? null, name);
    }
    return ANSWERS.figure(found ?? null, measure);
  },
  figureNow: async (company, measure) =>
    ANSWERS.figure_now((await findPriced(company, "valuation", "now", measure)) ?? null, measure),
  figures: (company, keys) => all(keys, (key) => fixtureBackend.figure(company, key)),
  figuresNow: (company, measures) => all(measures, (measure) => fixtureBackend.figureNow(company, measure)),
  worth: async (company) => ANSWERS.worth(await findPriced(company, "worth"), "worth"),
  forecast: async (company) => ANSWERS.forecast(await findIn(FORECASTS, company, "outlook"), "forecast"),
  forecastFigure: async (company, quarter, day) => {
    const found = await findIn(FORECASTS, company, "forecasts", day, nameOfQuarter(quarter));
    return ANSWERS.forecast_figure(found ?? null, "forecast");
  },
  revenueOn: async (company, quarter, day) => {
    const found = await findIn(FORECASTS, company, "revenue", day, nameOfQuarter(quarter));
    return ANSWERS.revenue_on(found ?? null, REVENUE);
  },
  outlookFigures: async (company) => {
    const outlook = await fixtureBackend.forecast(company);
    if (outlook.state !== "ready") throw new CoreError("unreadable", "no forecast");
    const { day, ahead, tests } = outlook;
    const next = await all(ahead, ({ quarter }) => fixtureBackend.forecastFigure(company, quarter, day));
    const past = await Promise.all(
      tests.map((test) =>
        all([test.day, test.published], (known) =>
          known === test.day
            ? fixtureBackend.forecastFigure(company, test.quarter, known)
            : fixtureBackend.revenueOn(company, test.quarter, known),
        ),
      ),
    );
    return [...next, ...past.flat()];
  },
  typePrices: async (company, day, values) => {
    // There is an answer only for the prices of the test.
    const known = [await find(company, "typed", "day"), await find(company, "typed", "values")];
    if (JSON.stringify(known) !== JSON.stringify([day, values]))
      throw new CoreError("wrong_price", JSON.stringify({ day, values }));
    localStorage.setItem(TYPED, company);
    return ANSWERS.worth(await findPriced(company, "worth"), "worth");
  },
  removeTypedPrices: async (company) => {
    localStorage.removeItem(TYPED);
    return ANSWERS.worth(await find(company, "worth"), "worth");
  },
  filings: (company) => read(`${company}/filings`, ANSWERS.filings),
  reportedStatement: async (company, statement, accession) => {
    const filings = await read(`${company}/filings`, ANSWERS.filings);
    for (const filing of filings) {
      if (accession !== undefined && filing.accession !== accession) continue;
      const found = await find(company, "reported", filing.accession, statement);
      if (found !== undefined) return ANSWERS.reported_statement(found, `${filing.accession} ${statement}`);
    }
    return null;
  },
  pageAddress: async (company, place, language) => {
    const { accession, document, anchor } = place;
    const answer = await fetch(`${PARTS}${company}/${accession}/${document}?${anchor ?? ""}`);
    if (!answer.ok) throw new Error(`The page has the status ${String(answer.status)}`);
    const { part, lost } = ANSWERS.page_part(await answer.json(), document);
    return { address: pageAddress(PAGES, company, place, { part, language }), lost };
  },
  pageSections: async (company, accession, document) => {
    const name = `${accession}/${document}`;
    const all = await read(`${company}/sections`, (value) => value);
    const found = typeof all === "object" && all !== null ? (Reflect.get(all, name) as unknown) : undefined;
    return ANSWERS.page_sections(found, name);
  },
  preferences: () => Promise.resolve(choices()),
  about: () => Promise.resolve(ABOUT),
  saveSetting: ({ name, value }) => {
    localStorage.setItem(CHOICES, JSON.stringify({ ...choices(), [name]: value }));
    return Promise.resolve();
  },
  showWindow: () => Promise.resolve(),
  window: {
    minimize: () => changeWindow("minimized"),
    toggleMaximize: () => changeWindow(isMaximized() ? "normal" : "maximized"),
    isMaximized: () => Promise.resolve(isMaximized()),
    close: () => changeWindow("closed"),
  },
  openAddress: (address) => {
    localStorage.setItem(OPENED, address);
    return Promise.resolve();
  },
  saveExport: (file) => {
    const saving = localStorage.getItem(SAVING);
    if (saving === "closed") return Promise.resolve(null);
    if (saving === "failed") return Promise.reject(new CoreError("not_saved", file.name));
    dispatchEvent(new CustomEvent(SAVED, { detail: file }));
    return Promise.resolve(`${file.name}.${file.format === "csv" ? "csv" : "xlsx"}`);
  },
  openExportFolder: () => {
    localStorage.setItem(OPENED, "folder");
    return Promise.resolve();
  },
};
