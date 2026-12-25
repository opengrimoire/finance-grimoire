import type { Figure } from "$lib/backend";
import { isSamePeriod, withFormula, type WithFormula } from "$lib/source/sentence";

/** Periods that are tried. The numbers of a quarter can come from longer periods, and the ones before do not. */
const TRIES = 4;

/**
 * Finds the newest number whose formula shows what a measure is.
 *
 * A reported number has no formula. A quarter that is the rest of a year has one, but it does not explain the
 * measure, so the period before it is tried.
 *
 * @param numbers - Ways to get the numbers, with the newest one first.
 * @param isRatio - The parts of a ratio can have other periods, such as a balance of one year before.
 */
export async function exampleOf(
  numbers: readonly (() => Promise<Figure | null>)[],
  isRatio: boolean,
): Promise<WithFormula | undefined> {
  for (const number of numbers.slice(0, TRIES)) {
    const figure = await number();
    const calculated = figure === null ? undefined : withFormula(figure);
    if (!calculated) return undefined;
    if (isRatio || calculated.inputs.every(({ period }) => isSamePeriod(period, calculated.period)))
      return calculated;
  }
  return undefined;
}
