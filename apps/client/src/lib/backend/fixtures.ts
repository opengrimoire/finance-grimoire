import { type Backend, pageAddress } from "./backend";
import type { Schema } from "./schema";
import { ANSWERS, type Preferences } from "./types";

/** Where the choices of a test stay when the page loads again. */
const CHOICES = "choices";
/** Where a test finds the last address that a link opened. */
const OPENED = "opened";
/** Where a test puts the state of the list of data that it wants. */
const LIST = "list";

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

/** Answers that the core gave before. They serve tests and screenshots, and are never in a release. */
export const fixtureBackend: Backend = {
  refreshList: () => {
    const wanted = localStorage.getItem(LIST);
    return wanted === null
      ? read("list", ANSWERS.refresh_list)
      : Promise.resolve(ANSWERS.refresh_list(JSON.parse(wanted), LIST));
  },
  companies: () => read("companies", ANSWERS.companies),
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
