/** The whole way of a new user, from an empty profile to work without a connection. */
import { readFile, readdir } from "node:fs/promises";
import path from "node:path";

import type { Hand } from "./hand.ts";
import { type Wanted, enlarge, find, readMark, readText, storedChoices } from "./page.ts";
import { isRecord, until } from "./webdriver.ts";

/** What the steps need to know. */
export interface Place {
  hand: Hand;
  /** The app saves exported files here. */
  exports: string;
  /** Doubles the size of the text. */
  isLarge: boolean;
  /** Saves a picture with this name. */
  picture: (name: string) => Promise<void>;
}

/** One thing that the user does, and how to see that it worked. */
export interface Step {
  name: string;
  run: (place: Place) => Promise<void>;
}

/** Numbers of the original filings. They are the same in the small fixtures and in the real data. */
const BOEING = { revenue: "15,956", revenueInFile: "15956000000" };
const SOURCE: Wanted = { role: "complementary", name: "Source" };
const DOWNLOADS = ["Boeing", "Netflix", "Apple"];

/** Waits for a text on the page. */
const read = (hand: Hand, text: RegExp): Promise<string> =>
  until(`the text ${String(text)}`, async () => text.exec(await hand.session.run(readText))?.[0]);

/** Waits until the filing beside the table shows and marks a number. */
async function readFiling(hand: Hand, number: string): Promise<void> {
  await until(`the filing with ${number}`, async () => {
    const frame = await hand.session.element(() => document.querySelector("iframe"));
    return frame !== null && (await hand.session.inFrame(frame, readMark)) === number;
  });
}

async function openCompany(hand: Hand, name: string): Promise<void> {
  await hand.use({ role: "button", name: "Companies" });
  await hand.use({ role: "button", name });
  await hand.see({ role: "grid" });
}

/** Waits until the page has its final width of text. */
async function start({ hand, isLarge }: Place): Promise<void> {
  await hand.see({ role: "searchbox" });
  if (isLarge) await hand.session.run(enlarge);
}

/** Tells whether the core stored these choices. */
function hasStored(answer: unknown, wanted: Readonly<Record<string, string>>): boolean {
  return isRecord(answer) && Object.entries(wanted).every(([name, value]) => answer[name] === value);
}

/** The first steps: they need the list, a download, the index and the page of a filing. */
export const BASIC: readonly Step[] = [
  {
    name: "start with an empty profile",
    run: async (place: Place): Promise<void> => {
      const { hand } = place;
      await start(place);
      await hand.see({ role: "button", name: "Boeing" });
      await place.picture("start");
    },
  },
  {
    name: "search a company",
    run: async ({ hand }: Place): Promise<void> => {
      await hand.write({ role: "searchbox" }, "boe");
      await hand.miss({ role: "button", name: "Apple" });
      await hand.see({ role: "button", name: "Boeing" });
      await hand.session.press("Backspace");
      await hand.session.press("Backspace");
      await hand.session.press("Backspace");
      await hand.see({ role: "button", name: "Apple" });
    },
  },
  {
    name: "download companies",
    run: async ({ hand }: Place): Promise<void> => {
      for (const company of DOWNLOADS) await hand.use({ role: "button", name: company });
      for (const company of DOWNLOADS) await hand.see({ role: "button", name: `Revenue, ${company}.*` });
    },
  },
  {
    name: "check a reported number",
    run: async (place: Place): Promise<void> => {
      const { hand } = place;
      await openCompany(hand, "Boeing");
      await hand.use({ role: "gridcell", name: `${BOEING.revenue}.*`, row: "Revenue" });
      await hand.see(SOURCE);
      await readFiling(hand, BOEING.revenue);
      await place.picture("reported");
      await hand.session.press("Escape");
      await hand.miss(SOURCE);
    },
  },
];

export const ONLINE: readonly Step[] = [
  ...BASIC,
  {
    name: "check a calculated number",
    run: async (place: Place): Promise<void> => {
      const { hand } = place;
      await hand.use({ role: "tab", name: "Ratios" });
      await hand.use({ role: "gridcell", name: "−20\\.7%.*", row: "Net margin" });
      await hand.see({ role: "list", name: "How it is calculated" });
      await place.picture("calculated");
      // One input of the formula leads to the filing.
      await hand.use({ role: "button", name: ".*[Rr]evenues.*15,956,000,000.*" });
      await readFiling(hand, BOEING.revenue);
      await hand.session.press("Escape");
      await hand.miss(SOURCE);
    },
  },
  {
    name: "check a number of a chart",
    run: async ({ hand }: Place): Promise<void> => {
      await hand.use({ role: "tab", name: "Statements" });
      await hand.see({ role: "grid", name: "Income statement.*" });
      await hand.use({ role: "slider" });
      await hand.see(SOURCE);
      await hand.session.press("Escape");
      await hand.miss(SOURCE);
    },
  },
  {
    name: "export a statement",
    run: async ({ hand, exports }: Place): Promise<void> => {
      await hand.use({ role: "button", name: "Export" });
      await hand.use({ role: "menuitem", name: "This table as CSV" });
      const file = await until("an exported file", async () =>
        (await readdir(exports)).find((name) => name.endsWith(".csv")),
      );
      await read(hand, /^Exported: .*$/mu);
      const lines = (await readFile(path.join(exports, file), "utf8")).split(/\r?\n/u);
      const revenue = lines.find((line) => line.includes("Revenue"));
      if (revenue?.includes(BOEING.revenueInFile) !== true) {
        throw new Error(`${file} does not have the revenue that the table shows: ${String(revenue)}`);
      }
    },
  },
  {
    name: "see a forecast",
    run: async (place: Place): Promise<void> => {
      const { hand } = place;
      await openCompany(hand, "Netflix");
      await hand.use({ role: "tab", name: "Forecast" });
      await hand.see({ role: "table", name: "Next quarters" });
      await hand.see({ role: "table", name: "Methods in past tests" });
      await place.picture("forecast");
    },
  },
  {
    name: "compare companies",
    run: async (place: Place): Promise<void> => {
      const { hand } = place;
      await hand.use({ role: "button", name: "Compare" });
      await hand.see({ role: "grid" });
      for (const company of ["Boeing", "Netflix"]) {
        const isThere = await hand.session.element(find, { role: "rowheader", name: `${company}.*` });
        if (isThere !== null) continue;
        await hand.choose({ role: "combobox", name: "Companies \\(.*" }, company);
        await hand.session.press("Escape");
        await hand.see({ role: "rowheader", name: `${company}.*` });
      }
      await place.picture("compare");
    },
  },
  {
    name: "change the theme and the language",
    run: async (place: Place): Promise<void> => {
      const { hand } = place;
      await hand.use({ role: "button", name: "Settings" });
      await hand.use({ role: "radio", name: "Dark" });
      await hand.use({ role: "radio", name: "Español" });
      await hand.see({ role: "heading", name: "Configuración" });
      // The next start reads the choices from the core, and the page shows them before the core has them.
      await until("the choices in the core", async () =>
        hasStored(await hand.session.wait(storedChoices), { theme: "dark", language: "es" }),
      );
      await place.picture("settings");
    },
  },
];

export const OFFLINE: readonly Step[] = [
  {
    name: "open again without a connection",
    run: async (place: Place): Promise<void> => {
      const { hand } = place;
      await start(place);
      await hand.use({ role: "button", name: "Boeing" });
      await hand.use({ role: "gridcell", name: `${BOEING.revenue}.*`, row: "Ingresos" });
      await readFiling(hand, BOEING.revenue);
      await place.picture("offline");
    },
  },
];
