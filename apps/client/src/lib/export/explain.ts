import type { Backend, Figure, KeyedNumber } from "$lib/backend";

/** Joins each question with its answer. The core answers in the same order. */
function pairs<T>(asked: readonly T[], answers: readonly Figure[]): [T, Figure][] {
  if (asked.length !== answers.length) throw new Error("The core answered another number of questions");
  return asked.flatMap((one, index): [T, Figure][] => {
    const answer = answers[index];
    return answer ? [[one, answer]] : [];
  });
}

/**
 * Asks the core for everything that explains the numbers of a table.
 *
 * @param now - Numbers with the price that counts now.
 */
export async function explain(
  backend: Backend,
  company: string,
  numbers: readonly KeyedNumber[],
  now: readonly KeyedNumber[] = [],
): Promise<ReadonlyMap<KeyedNumber, Figure>> {
  const [past, priced] = await Promise.all([
    backend.figures(
      company,
      numbers.map(({ key }) => key),
    ),
    now.length === 0
      ? []
      : backend.figuresNow(
          company,
          now.map(({ key }) => key.measure),
        ),
  ]);
  return new Map([...pairs(numbers, past), ...pairs(now, priced)]);
}
