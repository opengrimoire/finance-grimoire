import type { CompanyStatus } from "$lib/backend";

/** Letters that a query needs for each mistake that the search accepts. */
const LETTERS_PER_MISTAKE = 3;
const MOST_MISTAKES = 2;

/** Returns what people know a company by. A company without a profile has only its short name. */
export const nameOf = ({ id, profile }: CompanyStatus): string => profile?.name ?? id.toUpperCase();

/** Leaves only what matters for a comparison: small letters without accents, digits and spaces. */
const simplify = (text: string): string =>
  text
    .normalize("NFD")
    .replace(/[\p{M}'’]/gu, "")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();

/**
 * Counts the mistakes between a query and the start of a text that fits it best. A mistake is a letter too
 * many, a missing letter, another letter, or two letters in the wrong order.
 */
export function mistakesIn(query: string, text: string): number {
  let before: number[] = [];
  let last = Array.from({ length: text.length + 1 }, (_, column) => column);
  for (let row = 1; row <= query.length; row += 1) {
    const now = [row];
    for (let column = 1; column <= text.length; column += 1) {
      const isSame = query[row - 1] === text[column - 1];
      const isSwapped = query[row - 1] === text[column - 2] && query[row - 2] === text[column - 1];
      now.push(
        Math.min(
          (last[column] ?? Infinity) + 1,
          (now[column - 1] ?? Infinity) + 1,
          (last[column - 1] ?? Infinity) + (isSame ? 0 : 1),
          isSwapped ? (before[column - 2] ?? Infinity) + 1 : Infinity,
        ),
      );
    }
    before = last;
    last = now;
  }
  return Math.min(...last);
}

/** Tells how well a company fits a query. A lower number is better, and nothing means that it does not fit. */
function rankOf(company: CompanyStatus, query: string): number | undefined {
  const name = simplify(nameOf(company));
  const tickers = (company.profile?.tickers ?? [company.id]).map(simplify);
  if (tickers.includes(query)) return 0;
  if (name.startsWith(query)) return 1;
  if (tickers.some((ticker) => ticker.startsWith(query))) return 2;
  if (name.includes(` ${query}`)) return 3;
  // "cocacola" and "mc donalds" are the same names with other spaces.
  const joined = query.replaceAll(" ", "");
  if (name.replaceAll(" ", "").includes(joined)) return 4;
  const words = name.split(" ");
  const starts = [...words.map((_, index) => words.slice(index).join("")), ...tickers];
  const mistakes = Math.min(...starts.map((start) => mistakesIn(joined, start)));
  const accepted = Math.min(MOST_MISTAKES, Math.floor(joined.length / LETTERS_PER_MISTAKE));
  return mistakes <= accepted ? 4 + mistakes : undefined;
}

/**
 * Finds the companies whose name or ticker fits a query, with the best one first. Companies with a mistake
 * appear only when no other one fits. Without a query, the companies keep their order.
 */
export function findCompanies(companies: readonly CompanyStatus[], text: string): readonly CompanyStatus[] {
  const query = simplify(text);
  if (query === "") return companies;
  const ranked = companies.flatMap((company) => {
    const rank = rankOf(company, query);
    return rank === undefined ? [] : [{ company, rank }];
  });
  const isExact = ranked.some(({ rank }) => rank <= 4);
  return ranked
    .filter(({ rank }) => !isExact || rank <= 4)
    .sort((a, b) => a.rank - b.rank)
    .map(({ company }) => company);
}

/** Puts the companies that the user opened last first, and the other ones by name. */
export function inOrder(
  companies: readonly CompanyStatus[],
  recent: readonly string[],
): readonly CompanyStatus[] {
  const place = ({ id }: CompanyStatus): number => (recent.includes(id) ? recent.indexOf(id) : recent.length);
  return [...companies].sort((a, b) => place(a) - place(b) || nameOf(a).localeCompare(nameOf(b)));
}
