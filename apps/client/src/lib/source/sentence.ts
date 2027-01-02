import {
  type Calculated,
  causeOf,
  type Figure,
  type FormulaName,
  type NoResult,
  type Period,
  type PriceOrigin,
  type Quarter,
  type Reported,
  type Showable,
} from "$lib/backend";
import { shift } from "$lib/format/decimal";
import { UNITS } from "$lib/format/format";
import { measureLabel } from "$lib/statements/standard";
import type { Words } from "$lib/texts/index.svelte";

type Language = Pick<Words, "format" | "t">;

/** Tag of the count of shares on the cover. It is in no statement, so the company gives no name for it. */
const COVER_SHARES = "EntityCommonStockSharesOutstanding";

/** A number, or a result without a number, that shows its way to the inputs. */
export type WithFormula = Calculated | (NoResult & { readonly formula: FormulaName });

/** Returns the figure when it has a formula. */
export function withFormula(figure: Figure): WithFormula | undefined {
  if (figure.state === "calculated") return figure;
  if (figure.state !== "no_result" || figure.formula === null) return undefined;
  return { ...figure, formula: figure.formula };
}

/** Writes the complete value of a number with its unit, or the reason why there is none. */
export function sentenceOf(figure: Showable, { format, t }: Language): string {
  if ("value" in figure) return format.exact(figure.value, figure.unit);
  const { reason } = causeOf(figure);
  // The formula shows which input has no number, and the input says why.
  const isOfInput = figure.state === "no_result" && figure.formula !== null;
  return isOfInput && (reason === "not_reported" || reason === "incomplete")
    ? t.reasonOfInput
    : t.reasons[reason];
}

/** Lists what to know about a number before one trusts it. */
export function notesOf(figure: Figure, { format, t }: Language): string[] {
  const { notes: texts } = t.source;
  if (!("notes" in figure)) return [];
  return figure.notes.flatMap((note) => {
    switch (note.name) {
      case "of_class":
        // The name of the number already has its class.
        return note.listed === null ? [] : texts.of_class(note.class, note.listed);
      case "without_line":
        return texts.without_line(note.periods.map((period) => format.period(period)).join("; "));
      case "left_out":
        return texts.left_out(note.measures.map((measure) => measureLabel(measure, t)).join("; "));
      default:
        return texts[note.name];
    }
  });
}

/** Explains where a price comes from. */
export function originOf(origin: PriceOrigin, { format, t }: Language): string {
  const { priceWhy } = t.source;
  if (origin.name === "typed") return priceWhy.typed;
  const reported = format.date(origin.reported);
  if (origin.name === "funds") {
    const compared = origin.compared_in === null ? null : format.unit(origin.compared_in);
    return priceWhy.funds(origin.agreeing, origin.funds, reported, compared);
  }
  return origin.name === "fails" ? priceWhy.fails(reported) : priceWhy.holdings(origin.reports, reported);
}

/** Turns a tag such as `EntityCommonStockSharesOutstanding` into words. Tags are always in English. */
export function tagWords(tag: string): string {
  const words = tag
    .replace(/([a-z0-9])([A-Z])/gu, "$1 $2")
    .replace(/([A-Z])([A-Z][a-z])/gu, "$1 $2")
    .split(" ")
    .map((word) => (/^[A-Z][a-z]/u.test(word) ? word.toLowerCase() : word))
    .join(" ");
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/** Names a number that another one was calculated from. A number that is missing has the name of its result. */
export function labelOf(figure: Figure, result: string, { t }: Language): string {
  if (figure.state === "reported") {
    const { label, tag } = figure.source;
    return label ?? (tag === COVER_SHARES ? t.source.coverShares : tagWords(tag));
  }
  if (figure.state === "given") return t.source.given[figure.origin];
  if (figure.state === "price") return t.source.priceOf(figure.ticker);
  if (figure.state !== "calculated" && figure.state !== "no_result") return result;
  if (figure.measure !== null) {
    const name = measureLabel(figure.measure, t);
    if (figure.formula === "average") return t.source.averageOf(name);
    return figure.formula === "change" ? t.source.changeOf(name) : name;
  }
  if (figure.state === "no_result") return result;
  if (figure.unit === UNITS) return t.source.units;
  const part = figure.notes.find((note) => note.name === "of_class");
  return part ? t.source.classOf(part.class) : t.source.together;
}

/** Returns what a number is about. The end of a quarter that is still ahead is not known, so it has only a name. */
export const whenOf = (figure: Figure): Period | Quarter =>
  figure.state === "forecast" ? figure.quarter : figure.period;

/** Returns whether two periods are the same for a reader. A moment is the end of its period. */
export function isSamePeriod(a: Period, b: Period): boolean {
  return a.end === b.end && (a.start === b.start || a.start === null || b.start === null);
}

/** Says how the document writes a number, if it is not the complete number. */
export function writtenAs({ value, source }: Reported, { format, t }: Language): string | undefined {
  const { scale } = source;
  if (scale !== 3 && scale !== 6 && scale !== 9) return undefined;
  const digits = shift(value, -scale);
  return t.source.written(format.number(digits, digits.split(".")[1]?.length ?? 0), scale);
}
