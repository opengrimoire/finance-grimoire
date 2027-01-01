import { type Figure, type Forecast, type FormulaName, type Parameters } from "$lib/backend";
import { shortFormName } from "$lib/filing/names";
import { TRAITS } from "$lib/filing/sources";
import { originalAddress } from "$lib/source/address";
import { labelOf, notesOf, originOf, sentenceOf, withFormula } from "$lib/source/sentence";
import { exactUnit, type FigureCell, type Language, WIDTHS } from "./table";
import { countCell, dateCell, EMPTY, type Sheet, type SheetCell, type SheetRow, textCell } from "./workbook";

/** A number of a sheet, and where it stands. */
export interface Placed extends Pick<FigureCell, "figure" | "company" | "line"> {
  readonly sheet: string;
  /** Such as `C8`. */
  readonly cell: string;
}

/** A row of the sheet with the sources. */
interface Entry extends Pick<Placed, "figure" | "company" | "line"> {
  readonly place?: Pick<Placed, "sheet" | "cell">;
  /** Numbers of the rows with its inputs, in their order. */
  inputs: readonly number[];
}

/** Decimals of a weight in the sentence about a forecast. */
const WEIGHT_DECIMALS = 2;

/** Gives equal figures the same number. Two answers of the core can have the same figure. */
class Identities {
  readonly #known = new WeakMap<Figure, number>();
  readonly #byText = new Map<string, number>();

  of(figure: Figure): number {
    const known = this.#known.get(figure);
    if (known !== undefined) return known;
    const inside = (figures: readonly Figure[]): number[] => figures.map((one) => this.of(one));
    const text = JSON.stringify({
      ...figure,
      ...("inputs" in figure && { inputs: inside(figure.inputs) }),
      ...("versions" in figure && { versions: inside(figure.versions) }),
    });
    const identity = this.#byText.get(text) ?? this.#byText.size;
    this.#byText.set(text, identity);
    this.#known.set(figure, identity);
    return identity;
  }
}

/** Returns whether a figure says itself what it is. The other ones have the name of the result that they belong to. */
function hasOwnName(figure: Figure): boolean {
  if (figure.state === "no_result") return figure.measure !== null;
  return ["reported", "calculated", "price", "given"].includes(figure.state);
}

/**
 * Lists the numbers of the sheets, and after them everything that they were calculated from. Each number of a
 * sheet has its own row, and an input that many numbers share has only one.
 */
function entriesOf(placed: readonly Placed[], language: Language): Entry[] {
  const identities = new Identities();
  const places = new Map<string, number>();
  const nameOf = (company: string, figure: Figure): string => `${company} ${String(identities.of(figure))}`;
  const entries = placed.map(({ sheet, cell, ...entry }, index): Entry => {
    const name = nameOf(entry.company, entry.figure);
    if (hasOwnName(entry.figure) && !places.has(name)) places.set(name, index);
    return { ...entry, place: { sheet, cell }, inputs: [] };
  });
  // The list grows while it is read, until every input has its own inputs.
  for (const [parent, entry] of entries.entries()) {
    if (!("inputs" in entry.figure)) continue;
    entry.inputs = entry.figure.inputs.map((figure) => {
      const { company } = entry;
      const own = nameOf(company, figure);
      const name = hasOwnName(figure) ? own : `${own} ${String(parent)}`;
      const known = places.get(name) ?? entries.length;
      if (known === entries.length)
        entries.push({ figure, company, line: labelOf(figure, entry.line, language), inputs: [] });
      places.set(name, known);
      return known + 1;
    });
  }
  return entries;
}

/** Writes many numbers of rows with few words, such as `[4] to [9], [12]`. */
export function rangesOf(numbers: readonly number[], to: string): string {
  const ranges: [number, number][] = [];
  for (const number of numbers) {
    const last = ranges.at(-1);
    if (last?.[1] === number - 1) last[1] = number;
    else ranges.push([number, number]);
  }
  return ranges
    .map(([first, last]) =>
      first === last ? `[${String(first)}]` : `[${String(first)}] ${to} [${String(last)}]`,
    )
    .join(", ");
}

const SIGNS: Readonly<Record<FormulaName, string>> = {
  difference: " \u2212 ",
  sum: " + ",
  product: " \u00d7 ",
  quotient: " \u00f7 ",
  change: " \u00f7 ",
  average: " + ",
};

/** Writes how a number was calculated, with the row of each input. It is a text and never a formula of a table program. */
function calculationOf(entry: Entry, entries: readonly Entry[], { t }: Language): string {
  const { figure, inputs } = entry;
  if (figure.state === "forecast")
    return `${t.forecast.names[figure.method]}: ${rangesOf(inputs, t.export.to)}`;
  const formula = withFormula(figure);
  if (!formula) return "";
  const parts = inputs.map((number) => `${entries[number - 1]?.line ?? ""} [${String(number)}]`);
  const joined = parts.join(SIGNS[formula.formula]);
  if (formula.formula === "average") return `(${joined}) \u00f7 ${String(parts.length)}`;
  if (formula.formula === "change") return `${joined} \u2212 1`;
  return "unit" in formula && formula.unit === "index" ? `${joined} \u00d7 100` : joined;
}

/** Writes a value with all its digits, or why there is none. */
function versionOf(figure: Figure, language: Language): string {
  const { t, format } = language;
  if (!("value" in figure)) return sentenceOf(figure, language);
  const value = `${figure.value} ${exactUnit(figure.unit, language)}`;
  if (figure.state !== "reported") return `${value} (${t.source.calculatedFrom})`;
  const { filing } = figure.source;
  return `${value} (${t.source.filed(shortFormName(filing, t), format.date(filing.filed))})`;
}

function parametersOf(parameters: Parameters, unit: string, { format, t }: Language): string[] {
  return parameters.map(([name, value]) => {
    const isAmount = name === "change" || name === "slope";
    const written = isAmount
      ? format.amount(value, name === "change" ? "percent" : unit, { scale: 0 })
      : format.number(value, WEIGHT_DECIMALS);
    return `${t.forecast.parameters[name]}: ${written}.`;
  });
}

function aboutForecast(figure: Forecast, language: Language): string[] {
  const { format, t } = language;
  const { range, errors, unit, day } = figure;
  const amount = (value: string): string => format.amount(value, unit, { scale: 0 });
  return [
    t.forecast.known(format.date(day)),
    range === null
      ? t.forecast.noRangeOf(errors)
      : t.forecast.rangeOf(amount(range.low), amount(range.high), errors),
    ...parametersOf(figure.parameters, unit, language),
  ];
}

/** Lists what to know about a number. */
function remarksOf(figure: Figure, language: Language): string[] {
  const { t } = language;
  if (figure.state === "forecast") return aboutForecast(figure, language);
  if (figure.state === "price") return [originOf(figure.origin, language)];
  if (figure.state === "given") return [t.source.givenWhy[figure.origin]];
  const versions = "versions" in figure ? figure.versions : [];
  return [
    ...("value" in figure ? [] : [sentenceOf(figure, language)]),
    ...notesOf(figure, language),
    ...(versions.length > 0
      ? [`${t.source.versions} ${versions.map((one) => versionOf(one, language)).join("; ")}.`]
      : []),
  ];
}

function kindOf(figure: Figure, { t }: Language): string {
  const { kinds } = t.export.sources;
  return "value" in figure ? kinds[figure.state] : kinds.none;
}

/** Returns the page that shows a number. A filing without pages gives the name of its data file and the fact. */
function pageOf(figure: Figure, { t }: Language): SheetCell {
  const link = (address: string | null): SheetCell => (address === null ? EMPTY : { kind: "link", address });
  if (figure.state === "reported") {
    const { place, filing } = figure.source;
    if (TRAITS[filing.source].hasPages) return link(originalAddress(figure.source, place) ?? null);
    return textCell(t.export.sources.fileOf(place.document, place.anchor));
  }
  if (figure.state === "given") return link(figure.address);
  return figure.state === "price" && figure.origin.name !== "typed" ? link(figure.origin.address) : EMPTY;
}

function rowOf(entry: Entry, index: number, entries: readonly Entry[], language: Language): SheetRow {
  const { figure, company, line, place } = entry;
  const { format } = language;
  const source = figure.state === "reported" ? figure.source : undefined;
  // The end of a quarter that is still ahead is not known.
  const isAhead = figure.state === "forecast";
  const cells = [
    countCell(index + 1),
    textCell(place?.sheet),
    textCell(place?.cell),
    textCell(company),
    textCell(isAhead ? `${line}, ${format.quarter(figure.quarter)}` : line),
    textCell(source?.label),
    dateCell(isAhead ? null : figure.period.start),
    dateCell(isAhead ? null : figure.period.end),
    textCell("value" in figure ? figure.value : ""),
    textCell("value" in figure ? exactUnit(figure.unit, language) : ""),
    textCell(kindOf(figure, language)),
    textCell(calculationOf(entry, entries, language)),
    textCell(source && shortFormName(source.filing, language.t)),
    dateCell(source?.filing.filed),
    textCell(source?.tag),
    pageOf(figure, language),
    textCell(remarksOf(figure, language).join(" ")),
  ];
  return { kind: "line", depth: 0, cells };
}

/** Makes the sheet that says where each number of the other sheets comes from. */
export function sourcesSheet(placed: readonly Placed[], language: Language): Sheet {
  const { t } = language;
  const { heads, about } = t.export.sources;
  const entries = entriesOf(placed, language);
  const columns: readonly (readonly [string, number])[] = [
    [heads.number, 8],
    [heads.sheet, WIDTHS.text],
    [heads.cell, 8],
    [t.export.company, WIDTHS.text],
    [t.export.line, WIDTHS.line],
    [heads.words, WIDTHS.line],
    [heads.start, WIDTHS.day],
    [heads.end, WIDTHS.day],
    [heads.value, WIDTHS.text],
    [t.export.unit, WIDTHS.unit],
    [heads.kind, WIDTHS.unit],
    [t.source.formula, WIDTHS.line],
    [heads.form, 10],
    [heads.filed, WIDTHS.day],
    [heads.tag, WIDTHS.line],
    [heads.page, WIDTHS.line],
    [heads.remarks, WIDTHS.line],
  ];
  const head: readonly SheetRow[] = [
    { kind: "title", depth: 0, cells: [textCell(t.export.sheets.sources)] },
    { kind: "line", depth: 0, cells: [textCell(about)] },
    { kind: "line", depth: 0, cells: [] },
    { kind: "header", depth: 0, cells: columns.map(([name]) => textCell(name)) },
  ];
  return {
    name: t.export.sheets.sources,
    widths: columns.map(([, width]) => width),
    frozen: { rows: head.length, columns: 0 },
    rows: [...head, ...entries.map((entry, index) => rowOf(entry, index, entries, language))],
  };
}
