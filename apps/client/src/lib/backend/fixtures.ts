import { type Backend, pageAddress } from "./backend";
import type { Schema } from "./schema";
import { ANSWERS, type CompanyStatus, type Preferences } from "./types";

/** Where the choices of a test stay when the page loads again. */
const CHOICES = "choices";
/** Where a test finds the last address that a link opened. */
const OPENED = "opened";
/** Where a test puts the state of the list of data that it wants. */
const LIST = "list";
/** Where a test puts the companies that it wants. An event with this name on the window shows them. */
const COMPANIES = "companies";

const FIRST_START: Preferences = { theme: "system", language: null, panel_share: null, kept: true };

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
  filings: (company) => read(`${company}/filings`, ANSWERS.filings),
  reportedStatements: (company, statement) => read(`${company}/${statement}`, ANSWERS.reported_statements),
  pageAddress: (company, place) => pageAddress("/filing/", company, place),
  checkPage: async (company, place) => {
    const { status } = await fetch(pageAddress("/filing/", company, place));
    if (status !== 200) throw new Error(`The page has the status ${String(status)}`);
  },
  preferences: () => Promise.resolve(choices()),
  saveSetting: ({ name, value }) => {
    localStorage.setItem(CHOICES, JSON.stringify({ ...choices(), [name]: value }));
    return Promise.resolve();
  },
  showWindow: () => Promise.resolve(),
  openAddress: (address) => {
    localStorage.setItem(OPENED, address);
    return Promise.resolve();
  },
};
