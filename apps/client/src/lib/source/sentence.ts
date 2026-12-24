import type { Showable } from "$lib/backend";
import type { Words } from "$lib/texts/index.svelte";

/** Writes the complete value of a number with its unit, or the reason why there is none. */
export function sentenceOf(figure: Showable, { format, t }: Pick<Words, "format" | "t">): string {
  return "value" in figure ? format.exact(figure.value, figure.unit) : t.reasons[figure.reason];
}
