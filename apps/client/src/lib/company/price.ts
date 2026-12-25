import type { Decimal } from "$lib/format/decimal";

const DAY = 24 * 60 * 60 * 1000;
/** Decimals that the core keeps of a price. */
const MOST_DECIMALS = 8;
/** The core refuses a price above this, because it can only be a mistake. */
const HIGHEST = 100_000_000;

/** Digits with an optional sign of dollars and commas between the thousands. */
const PRICE = /^\$?\s*(\d+|[1-9]\d{0,2}(?:,\d{3})+)(?:\.(\d+))?$/u;

/** Reads a price that a user typed, or returns nothing if it is not one. */
export function readPrice(text: string): Decimal | undefined {
  const [, whole, decimals = ""] = PRICE.exec(text.trim()) ?? [];
  if (whole === undefined || decimals.length > MOST_DECIMALS) return undefined;
  const digits = whole.replaceAll(",", "").replace(/^0+(?=\d)/u, "");
  const value = decimals === "" ? digits : `${digits}.${decimals}`;
  return Number(value) > 0 && Number(value) <= HIGHEST ? value : undefined;
}

/** Returns the day that the clock of the device shows. */
export function dayOf(moment: Date): string {
  const parts = [moment.getFullYear(), moment.getMonth() + 1, moment.getDate()];
  return parts.map((part) => String(part).padStart(2, "0")).join("-");
}

/**
 * Lists the days that a user can type a price for, with the newest first. They are weekdays, because the
 * exchanges are closed on the others.
 *
 * @param after - Day of the newest price that the app has, if there is one.
 * @param today - Last day of the list.
 * @param most - Largest number of days.
 */
export function daysToType(after: string | null, today: string, most: number): string[] {
  const days: string[] = [];
  for (let time = Date.parse(today); days.length < most; time -= DAY) {
    const day = new Date(time);
    const name = day.toISOString().slice(0, 10);
    if (after !== null && name <= after) break;
    if (day.getUTCDay() % 6 !== 0) days.push(name);
  }
  return days;
}

/** Returns the day of today, as the device has it, as an ISO date. */
export const today = (): string => dayOf(new Date());
