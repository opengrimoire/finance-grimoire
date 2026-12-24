import type { Figure, Period, Reported, Showable } from "$lib/backend";
import { shift } from "$lib/format/decimal";
import { measureLabel } from "$lib/statements/standard";
import type { Words } from "$lib/texts/index.svelte";

type Language = Pick<Words, "format" | "t">;

/** Writes the complete value of a number with its unit, or the reason why there is none. */
export function sentenceOf(figure: Showable, { format, t }: Language): string {
  return "value" in figure ? format.exact(figure.value, figure.unit) : t.reasons[figure.reason];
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
  if (figure.state === "reported") return figure.source.label ?? tagWords(figure.source.tag);
  if (figure.state === "given") return t.source.given[figure.origin];
  if (figure.state !== "calculated") return result;
  return figure.measure === null ? t.source.together : measureLabel(figure.measure, t);
}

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
