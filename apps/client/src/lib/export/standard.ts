import {
  type Backend,
  type Heading,
  type PeriodsName,
  type StandardStatement,
  STATEMENTS,
  type Valuation,
} from "$lib/backend";
import {
  columnKey,
  NOW,
  periodsNote,
  standardTable,
  tableLabel,
  type TableName,
} from "$lib/statements/standard";
import { standardName } from "$lib/explain/topics";
import { type Column, currenciesOf } from "$lib/table/table";
import { explain } from "./explain";
import {
  type ExportTable,
  type Language,
  type TableCell,
  type TableColumn,
  type TableRow,
  unitCell,
  WIDTHS,
} from "./table";
import { dateCell, EMPTY, textCell } from "./workbook";

/** A statement or the ratios of a company, as the page has them. */
export interface StandardSource {
  /** Identifier of the company. */
  readonly company: string;
  /** Its name. */
  readonly owner: string;
  readonly table: TableName;
  readonly periods: PeriodsName;
  readonly content: StandardStatement;
  readonly prices?: Valuation | undefined;
  /** How many years to write, counted back from the newest period, or none for all. */
  readonly years: number | undefined;
}

/** Names a table with its company and its periods. */
export function standardTitle(
  { owner, table, periods }: Pick<StandardSource, "owner" | "table" | "periods">,
  { t }: Language,
): string {
  return [owner, tableLabel(table, t), t.company.periods[periods]].join(", ");
}

/**
 * Makes the names of a column: the period, the day on which it ends, its currencies and the day of its price.
 *
 * @param currencies - The codes of the column, and nothing for a table with one currency.
 * @param priceDay - Null for a period without a price, and nothing for a table without prices.
 */
function columnOf(
  column: Column,
  heading: Heading | undefined,
  currencies: string | undefined,
  priceDay: string | null | undefined,
  { format, t }: Language,
): TableColumn {
  const end = heading?.period.end ?? "";
  // The name of twelve months is their last day, and what it is stands above.
  const isDay = end !== "" && column.name === format.date(end);
  const name = isDay ? (column.over ?? "") : column.name;
  const price = priceDay ? t.export.priceOf(priceDay) : t.valuation.noPrice.toLowerCase();
  const about = [
    ...(isDay ? [] : [end]),
    ...(currencies === undefined || currencies === "" ? [] : [currencies]),
    ...(priceDay === undefined ? [] : [price]),
  ].join(", ");
  return {
    heads: [
      textCell(name),
      dateCell(end),
      ...(currencies === undefined ? [] : [textCell(currencies)]),
      ...(priceDay === undefined ? [] : [dateCell(priceDay)]),
    ],
    name: `${isDay ? `${name} ${end}` : name}${about === "" ? "" : ` (${about})`}`,
    width: WIDTHS.number,
  };
}

/**
 * Names the accounting standard of the newest filing of a company, because a file leaves the page that says it.
 * The numbers of different standards are not directly comparable.
 *
 * @returns One sentence, or none when the app has no summary of the company.
 */
export async function standardRemark(backend: Backend, company: string, { t }: Language): Promise<string[]> {
  const summary = await backend.summary(company);
  return summary ? [t.export.standard(standardName(summary.standard, t))] : [];
}

/**
 * Prepares a statement or the ratios for a file, with the lines and the periods that the page shows.
 *
 * @param standard - The sentence about the accounting standard, if there is one.
 */
async function standardSheet(
  backend: Backend,
  source: StandardSource,
  language: Language,
  standard: readonly string[],
): Promise<ExportTable> {
  const { company, owner, table, periods, prices, years } = source;
  const { t, format } = language;
  const content = standardTable(source.content, table, years, t, format, prices);
  const { columns: headings } = source.content;

  const isNow = content.columns.map(({ key }) => key === NOW);
  const numbers = (now: boolean) =>
    content.rows.flatMap(({ figures }) =>
      figures.flatMap((shown, column) => (shown && isNow[column] === now ? [shown] : [])),
    );
  const explained = await explain(backend, company, numbers(false), numbers(true));

  // A company can change the currency of its filings. Then each column says its own.
  const currencies = currenciesOf(content.rows, content.columns.length);
  const columns = content.columns.map((column, position) => {
    const codes = currencies?.[position]?.join(", ");
    if (column.key === NOW) return columnOf(column, prices?.now?.heading, codes, prices?.now?.day, language);
    const index = headings.findIndex((heading) => columnKey(heading) === column.key);
    return columnOf(column, headings[index], codes, prices && (prices.days[index] ?? null), language);
  });
  const rows = content.rows.map((row): TableRow => {
    // In a file, the usual name of a group is more use than its question.
    if (row.figures.length === 0)
      return { kind: "group", depth: row.depth, cells: [textCell(row.note ?? row.label)] };
    const figures = row.figures.map((shown) => shown && explained.get(shown));
    const cells = figures.map((figure): TableCell =>
      figure ? { kind: "figure", figure, company: owner, line: row.label } : EMPTY,
    );
    return {
      kind: row.total === true ? "total" : "line",
      depth: row.depth,
      cells: [textCell(row.label), unitCell(figures), ...cells],
    };
  });
  const first: TableColumn = {
    heads: [
      t.export.line,
      t.compare.end,
      ...(currencies ? [t.export.currency] : []),
      ...(prices ? [t.valuation.priceDay] : []),
    ].map(textCell),
    name: t.export.line,
    width: WIDTHS.line,
  };
  const unit: TableColumn = { heads: [textCell(t.export.unit)], name: t.export.unit, width: WIDTHS.unit };
  const note = periodsNote(table, periods, t);
  return {
    sheet: `${t.export.sheets[table]}, ${t.company.periods[periods].toLowerCase()}`,
    title: standardTitle(source, language),
    remarks: [...standard, ...(note === undefined ? [] : [`${note}.`])],
    fixed: 2,
    columns: [first, unit, ...columns],
    rows,
  };
}

/** Prepares a statement or the ratios for a file, and names the accounting standard of the company. */
export async function standardExport(
  backend: Backend,
  source: StandardSource,
  language: Language,
): Promise<ExportTable> {
  const standard = await standardRemark(backend, source.company, language);
  return standardSheet(backend, source, language, standard);
}

/** Prepares the three statements of a company, with all its years and quarters. */
export async function allStatements(
  backend: Backend,
  company: string,
  owner: string,
  language: Language,
): Promise<ExportTable[]> {
  const tables: ExportTable[] = [];
  const standard = await standardRemark(backend, company, language);
  // One after the other, because a company with a long history has many numbers.
  for (const periods of ["years", "quarters"] as const) {
    for (const table of STATEMENTS) {
      const content = await backend.statement(company, table, periods);
      const source = { company, owner, table, periods, content, years: undefined };
      tables.push(await standardSheet(backend, source, language, standard));
    }
  }
  return tables;
}
