import type { Backend, Figure } from "$lib/backend";
import {
  type Comparable,
  type Compared,
  indexFigure,
  sharedStandard,
  standardGroups,
} from "$lib/compare/compare";
import { standardName } from "$lib/explain/topics";
import { explain } from "./explain";
import { type ExportTable, type Language, namedColumn, type TableCell, unitCell, WIDTHS } from "./table";
import { dateCell, EMPTY, textCell } from "./workbook";

/** What a comparison shows. */
export interface ComparedSource {
  readonly comparable: Comparable;
  /** Name of the line, also when the numbers are an index. */
  readonly line: string;
  readonly title: string;
  /** Sentences below the title. The file adds the one about the accounting standards. */
  readonly remarks: readonly string[];
  readonly hasPrices: boolean;
}

/** Finds the sources of the numbers of a company. An index is made here, from two numbers of the core. */
async function explainRow(
  backend: Backend,
  company: string,
  figures: readonly (Compared | undefined)[],
): Promise<(Figure | undefined)[]> {
  const shown = figures.filter((figure) => figure !== undefined);
  // Every index of a line has the same number as its base.
  const start = shown.find(({ base }) => base !== undefined);
  const base = start?.base && (await backend.figures(company, [start.base]))[0];
  const explained = await explain(backend, company, shown);
  return figures.map((one) => {
    const figure = one && explained.get(one);
    return one?.base && figure && base ? indexFigure(figure, base, one) : figure;
  });
}

/**
 * Says which accounting standards the companies follow, because their numbers are not directly comparable. The
 * file asks for them again, because the page may not have the summary of each company yet.
 *
 * @returns The warning about several standards, the name of the one that all companies follow, or nothing when
 *   the app does not know the standard of a company.
 */
async function standardsRemark(
  backend: Backend,
  rows: Comparable["rows"],
  { t }: Language,
): Promise<string[]> {
  const followed = await Promise.all(
    rows.map(async ({ key, label }) => ({ name: label, standard: (await backend.summary(key))?.standard })),
  );
  const groups = standardGroups(followed);
  if (groups.length > 0) {
    const named = groups.map(({ standard, names }) => ({ standard: standardName(standard, t), names }));
    return [t.compare.standards(named)];
  }
  const shared = sharedStandard(followed);
  return shared === undefined ? [] : [t.export.standard(standardName(shared, t))];
}

/**
 * Prepares a comparison for a file. Companies end their periods on other days, so each number has its days beside
 * it. A company can change the currency of its filings, and then each number has its unit beside it too.
 */
export async function comparedExport(
  backend: Backend,
  { comparable, line, title, remarks, hasPrices }: ComparedSource,
  language: Language,
): Promise<ExportTable> {
  const { t } = language;
  const explained = await Promise.all(
    comparable.rows.map(async (row) => ({ row, figures: await explainRow(backend, row.key, row.figures) })),
  );
  const hasMixedUnits = explained.some(({ figures }) => unitCell(figures).units.length > 1);
  const columns = comparable.columns.flatMap(({ over, name }) => {
    const period = t.compare.period(over ?? "", name);
    const beside = [
      ...(hasMixedUnits ? [{ head: t.export.unit, width: WIDTHS.unit }] : []),
      { head: t.compare.end, width: WIDTHS.day },
      ...(hasPrices ? [{ head: t.valuation.priceDay, width: WIDTHS.day }] : []),
    ];
    return [
      namedColumn(period, WIDTHS.number),
      ...beside.map(({ head, width }) => ({
        heads: [textCell(head)],
        name: `${period}, ${head.toLowerCase()}`,
        width,
      })),
    ];
  });
  const rows = explained.map(({ row: { label, figures: shown, days }, figures }) => {
    const cells = figures.flatMap((figure, index): TableCell[] => [
      figure ? { kind: "figure", figure, company: label, line } : EMPTY,
      ...(hasMixedUnits ? [unitCell([figure])] : []),
      dateCell(shown[index]?.period.end),
      ...(hasPrices ? [dateCell(days?.[index])] : []),
    ]);
    return {
      kind: "line",
      depth: 0,
      cells: [textCell(label), textCell(line), unitCell(figures), ...cells],
    } as const;
  });
  return {
    sheet: t.export.sheets.compare,
    title,
    remarks: [...(await standardsRemark(backend, comparable.rows, language)), ...remarks],
    fixed: 1,
    columns: [
      namedColumn(t.export.company, WIDTHS.company),
      namedColumn(t.export.line, WIDTHS.line),
      namedColumn(t.export.unit, WIDTHS.unit),
      ...columns,
    ],
    rows,
  };
}
