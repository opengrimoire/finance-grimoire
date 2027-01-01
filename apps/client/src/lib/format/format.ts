import { causeOf, type Figure, type Period, type Quarter, type Showable } from "$lib/backend";
import type { Texts } from "$lib/texts/en";
import { type Decimal, isZero, shift, wholeDigits } from "./decimal";

/** A minus sign as wide as a plus sign. */
const MINUS = "\u2212";
/** A dash for a value that is missing. */
const DASH = "\u2013";
const DAY = 24 * 60 * 60 * 1000;
/** Unit of a number of units of trade, as the core writes it. */
export const UNITS = "units";
/** End of the unit of an amount for each unit of trade. */
const PER_UNIT = "/units";

/** Tells whether a unit is an amount for each unit of trade, such as `MXN/units`. */
export const isPerUnit = (unit: string): boolean => unit.endsWith(PER_UNIT);
/** More digits than any number of the core has. */
const MOST_DECIMALS = 28;
/** Most decimals of a complete number. A division can have many more, and nobody reads them. */
const READABLE_DECIMALS = 6;
const READABLE_RATIO_DECIMALS: Partial<Record<Measure, number>> = { ratio: 4, days: 2, index: 2 };

/**
 * What a unit measures. It decides the decimals and whether the scale of the table applies. A unit of trade has
 * several shares that are only traded together, so it counts as shares and its price as an amount per share.
 */
export type Measure = "money" | "per_share" | "shares" | "percent" | "ratio" | "days" | "index";

const OWN_UNITS: Readonly<Record<string, Measure>> = {
  shares: "shares",
  [UNITS]: "shares",
  pure: "ratio",
  ratio: "ratio",
  percent: "percent",
  days: "days",
  // A number whose first period counts as 100.
  index: "index",
};
const DECIMALS: Readonly<Record<Measure, number>> = {
  money: 0,
  per_share: 2,
  shares: 0,
  percent: 1,
  ratio: 2,
  days: 0,
  index: 1,
};

/** Returns what a unit such as `USD`, `USD/shares`, `MXN/units` or `percent` measures. */
export function measureOf(unit: string): Measure {
  return OWN_UNITS[unit] ?? (unit.endsWith("/shares") || isPerUnit(unit) ? "per_share" : "money");
}

/** Returns the currency of a unit such as `USD` or `USD/shares`, or nothing when the unit is not money. */
export function currencyOf(unit: string): string | undefined {
  const measure = measureOf(unit);
  return measure === "money" || measure === "per_share" ? unit.split("/", 1)[0] : undefined;
}

/** How the numbers of a row are written. */
export interface Style {
  /** Power of ten that money and shares are divided by. */
  readonly scale: number;
  /** Decimals of the row, or none for the usual ones of the unit. */
  readonly decimals?: number | undefined;
}

/** Length of a period. The days decide, because fiscal labels of filings contain errors. */
export type Length = "moment" | "quarter" | "half" | "nineMonths" | "year" | "other";

export function lengthOf({ start, end }: Period): Length {
  if (start === null) return "moment";
  const days = (Date.parse(end) - Date.parse(start)) / DAY + 1;
  const ranges = [
    ["quarter", 80, 100],
    ["half", 170, 195],
    ["nineMonths", 260, 285],
    ["year", 350, 380],
  ] as const;
  return ranges.find(([, least, most]) => days >= least && days <= most)?.[0] ?? "other";
}

const valueOf = (figure: Showable): { value: Decimal; measure: Measure } | undefined =>
  "value" in figure ? { value: figure.value, measure: measureOf(figure.unit) } : undefined;

const isScaled = (measure: Measure): boolean => measure === "money" || measure === "shares";

/** Returns the power of ten that turns a value into the number that a table shows. */
export function powerOf(unit: string, scale: number): number {
  const measure = measureOf(unit);
  if (measure === "percent") return 2;
  return isScaled(measure) ? -scale : 0;
}

/**
 * Returns the power of ten in which a document writes most of its money: 0, 3 or 6. The precision of
 * the reported numbers tells it.
 */
export function scaleOf(figures: readonly Figure[]): number {
  const counts = new Map<number, number>();
  for (const figure of figures) {
    if (figure.state !== "reported" || measureOf(figure.unit) !== "money" || figure.decimals === null)
      continue;
    const scale = Math.min(6, Math.max(0, Math.floor(-figure.decimals / 3) * 3));
    counts.set(scale, (counts.get(scale) ?? 0) + 1);
  }
  return [...counts].sort((a, b) => b[1] - a[1])[0]?.[0] ?? 0;
}

/** Returns the power of ten that suits the largest amount of money: 0, 3 or 6. */
export function sizeOf(figures: readonly Showable[]): number {
  const digits = figures.flatMap((figure) => {
    const found = valueOf(figure);
    return found?.measure === "money" ? [wholeDigits(found.value)] : [];
  });
  const most = Math.max(0, ...digits);
  if (most > 8) return 6;
  return most > 5 ? 3 : 0;
}

/** Powers of ten with a word, from the largest one. */
const LARGE = [12, 9, 6] as const;
/** Digits that count in a number of a chart. The table and the source have all of them. */
const BRIEF_DIGITS = 4;

/** Returns the power of ten that suits the axis of a chart, or zero when its numbers are not large. */
export function chartScale(figures: readonly Showable[]): number {
  const digits = figures.flatMap((figure) => {
    const found = valueOf(figure);
    return found && isScaled(found.measure) ? [wholeDigits(found.value)] : [];
  });
  const most = Math.max(0, ...digits);
  return LARGE.find((power) => most > power) ?? 0;
}

/** Returns how many decimals a number needs until its first digit shows. */
function decimalsToShow(value: Decimal): number {
  const size = Math.abs(Number(value));
  let decimals = 0;
  // Half of the last place rounds up to one.
  while (decimals < MOST_DECIMALS && size * 10 ** decimals < 0.5) decimals += 1;
  return decimals;
}

/**
 * Returns the style of a row, so that all its numbers have the same decimals. A small amount of money gets
 * enough decimals not to look like zero, and a value per share keeps all that the company reported.
 */
export function rowStyle(figures: readonly Showable[], scale: number): Style {
  let most = 0;
  let isPerShare = false;
  for (const figure of figures) {
    const found = valueOf(figure);
    if (!found || isZero(found.value)) continue;
    if (isScaled(found.measure)) most = Math.max(most, decimalsToShow(shift(found.value, -scale)));
    if (found.measure !== "per_share") continue;
    isPerShare = true;
    const reported = figure.state === "reported" ? (found.value.split(".")[1]?.length ?? 0) : 0;
    most = Math.max(most, reported, decimalsToShow(found.value));
  }
  const usual = isPerShare ? DECIMALS.per_share : DECIMALS.money;
  return most <= usual ? { scale } : { scale, decimals: most };
}

/** Writes every number, unit, period and date in one language. */
export class Format {
  readonly #texts: Texts;
  readonly #locale: string;
  readonly #numbers = new Map<number, Intl.NumberFormat>();
  readonly #month: Intl.DateTimeFormat;
  readonly #monthName: Intl.DateTimeFormat;

  constructor(locale: string, texts: Texts) {
    this.#locale = locale;
    this.#texts = texts;
    this.#month = new Intl.DateTimeFormat(locale, { month: "short", timeZone: "UTC" });
    this.#monthName = new Intl.DateTimeFormat(locale, { month: "long", timeZone: "UTC" });
  }

  /** Writes a number with a fixed count of decimals. The digits never pass through floating point. */
  number(value: Decimal, decimals: number): string {
    let format = this.#numbers.get(decimals);
    if (!format) {
      format = new Intl.NumberFormat(this.#locale, {
        minimumFractionDigits: decimals,
        maximumFractionDigits: decimals,
        useGrouping: "always",
        signDisplay: "negative",
      });
      this.#numbers.set(decimals, format);
    }
    return format.format(value as `${number}`).replace("-", MINUS);
  }

  /** Writes the value of a figure as a table shows it, or the sign for its state. */
  figure(figure: Showable, style: Style): string {
    if (!("value" in figure)) {
      const { state } = causeOf(figure);
      if (state === "missing") return DASH;
      return state === "meaningless" ? this.#texts.states.meaningless : this.#texts.states.notApplicable;
    }
    return this.amount(figure.value, figure.unit, style);
  }

  /** Writes a value as a table shows it. */
  amount(value: Decimal, unit: string, style: Style): string {
    const measure = measureOf(unit);
    const digits = this.number(shift(value, powerOf(unit, style.scale)), style.decimals ?? DECIMALS[measure]);
    return measure === "percent" ? `${digits}%` : digits;
  }

  /** Writes a figure for a spreadsheet: no groups, and the plain hyphen as the minus sign. */
  plain(figure: Showable, style: Style): string {
    if (!("value" in figure)) return "";
    return this.figure(figure, style).replaceAll(",", "").replace(MINUS, "-");
  }

  /** Writes a number completely, with its unit. */
  exact(value: Decimal, unit: string): string {
    const measure = measureOf(unit);
    if (measure === "percent") return `${this.number(shift(value, 2), 2)}%`;
    if (measure === "index") return this.number(value, this.#exactDecimals(value, unit));
    return `${this.number(value, this.#exactDecimals(value, unit))} ${this.unit(unit)}`.trim();
  }

  /** Returns the style that writes a figure completely, without its unit. */
  exactStyle(figure: Showable): Style {
    if (!("value" in figure)) return { scale: 0 };
    const isPercent = measureOf(figure.unit) === "percent";
    return { scale: 0, decimals: isPercent ? 2 : this.#exactDecimals(figure.value, figure.unit) };
  }

  #exactDecimals(value: Decimal, unit: string): number {
    const measure = measureOf(unit);
    const decimals = value.split(".")[1]?.length ?? 0;
    // A ratio is seldom a whole number. If it is, it counts something, such as new shares.
    if (measure === "ratio" && decimals === 0) return 0;
    const most = READABLE_RATIO_DECIMALS[measure] ?? READABLE_DECIMALS;
    return Math.max(Math.min(decimals, most), DECIMALS[measure]);
  }

  /**
   * Writes a large number with words, for a sentence or a chart: "391.0 billion".
   *
   * @param digits - Digits that count, or none for one decimal.
   */
  large(value: Decimal, digits?: number): string {
    const whole = wholeDigits(value);
    const power = LARGE.find((candidate) => whole > candidate);
    if (power === undefined) return this.number(value, 0);
    const decimals = digits === undefined ? 1 : Math.max(0, digits - (whole - power));
    return `${this.number(shift(value, -power), decimals)} ${this.#texts.large[power]}`;
  }

  /** Writes a value for a chart. Large amounts have words, because a chart has no line with the unit of a table. */
  briefAmount(value: Decimal, unit: string, style: Style): string {
    return isScaled(measureOf(unit)) ? this.large(value, BRIEF_DIGITS) : this.amount(value, unit, style);
  }

  /** Writes a figure for a chart, or the sign for its state. */
  brief(figure: Showable, style: Style): string {
    return "value" in figure
      ? this.briefAmount(figure.value, figure.unit, style)
      : this.figure(figure, style);
  }

  /** Writes in what the numbers of a chart or a table are, when all have one unit. A percent says it at each number. */
  scaledUnit(unit: string, scale: number): string {
    const measure = measureOf(unit);
    if (measure === "percent") return "";
    const name = this.unit(unit);
    if (isScaled(measure) && scale > 0)
      return this.#texts.units.table(scale, [name], { shares: false, perShare: false });
    return name.charAt(0).toUpperCase() + name.slice(1);
  }

  /** Writes the size of files: "5.3 MB". Something small is never zero. */
  size(bytes: number): string {
    const megabytes = Math.max(bytes === 0 ? 0 : 0.1, bytes / 1e6);
    return `${this.number(megabytes.toFixed(1), 1)} MB`;
  }

  /** Names a unit, for example "US dollars per share". */
  unit(unit: string): string {
    const { units, currencies } = this.#texts;
    const measure = measureOf(unit);
    if (measure === "shares") return unit === UNITS ? units.units : units.shares;
    if (measure === "days") return units.days;
    if (measure === "ratio") return units.times;
    if (measure === "percent") return "%";
    if (measure === "index") return units.index;
    const code = unit.split("/", 1)[0] ?? unit;
    const currency = currencies[code] ?? code;
    if (measure !== "per_share") return currency;
    return isPerUnit(unit) ? units.perUnit(currency) : units.perShare(currency);
  }

  /** Writes the line above a table that says in what its numbers are. It names every currency of the table. */
  tableUnit(figures: readonly Showable[], scale: number): string {
    const units = new Set(figures.flatMap((figure) => ("value" in figure ? [figure.unit] : [])));
    const money = [...units].filter((unit) => measureOf(unit) === "money");
    if (money.length === 0) return "";
    const has = (measure: Measure): boolean => [...units].some((unit) => measureOf(unit) === measure);
    const names = money.map((unit) => this.unit(unit));
    return this.#texts.units.table(scale, names, {
      shares: has("shares"),
      perShare: has("per_share"),
    });
  }

  /** Writes a day as "26 Sep 2026". The order is the same in both languages. */
  date(day: string): string {
    const [year = "", , date = ""] = day.split("-");
    const month = this.#month.format(Date.parse(day)).replace(".", "").slice(0, 3);
    return `${String(Number(date))} ${month} ${year}`;
  }

  /** Names a month, from 1 to 12, for a sentence. */
  month(month: number): string {
    return this.#monthName.format(Date.UTC(2000, month - 1));
  }

  /** Writes the month of a day as "Sep 2026". */
  monthOfYear(day: string): string {
    return this.date(day).replace(/^\d+ /u, "");
  }

  /** Names a quarter of a fiscal year, for example "Q3 2026". */
  quarter({ quarter, year }: Quarter): string {
    return this.#texts.quarters.name(quarter, year);
  }

  /** Writes a period as "Year to 26 Sep 2026", or the name of a quarter whose last day is not known. */
  period(period: Period | Quarter): string {
    if ("quarter" in period) return this.quarter(period);
    return `${this.#texts.periods[lengthOf(period)]} ${this.date(period.end)}`;
  }
}
