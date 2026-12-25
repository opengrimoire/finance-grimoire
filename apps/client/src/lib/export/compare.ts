import type { Backend, Figure } from "$lib/backend";
import { type Comparable, type Compared, indexFigure } from "$lib/compare/compare";
import { explain } from "./explain";
import { type ExportTable, type Language, namedColumn, type TableCell, unitCell, WIDTHS } from "./table";
import { dateCell, EMPTY, textCell } from "./workbook";

/** What a comparison shows. */
export interface ComparedSource {
  readonly comparable: Comparable;
  /** Name of the line, also when the numbers are an index. */
  readonly line: string;
  readonly title: string;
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

/** Prepares a comparison for a file. Companies end their periods on other days, so each number has its days beside it. */
export async function comparedExport(
  backend: Backend,
  { comparable, line, title, remarks, hasPrices }: ComparedSource,
  language: Language,
): Promise<ExportTable> {
  const { t } = language;
  const columns = comparable.columns.flatMap(({ over, name }) => {
    const period = t.compare.period(over ?? "", name);
    const days = [t.compare.end, ...(hasPrices ? [t.valuation.priceDay] : [])];
    return [
      namedColumn(period, WIDTHS.number),
      ...days.map((day) => ({
        heads: [textCell(day)],
        name: `${period}, ${day.toLowerCase()}`,
        width: WIDTHS.day,
      })),
    ];
  });
  const rows = await Promise.all(
    comparable.rows.map(async ({ key, label, figures: shown, days }) => {
      const figures = await explainRow(backend, key, shown);
      const cells = figures.flatMap((figure, index): TableCell[] => [
        figure ? { kind: "figure", figure, company: label, line } : EMPTY,
        dateCell(shown[index]?.period.end),
        ...(hasPrices ? [dateCell(days?.[index])] : []),
      ]);
      return {
        kind: "line",
        depth: 0,
        cells: [textCell(label), textCell(line), unitCell(figures), ...cells],
      } as const;
    }),
  );
  return {
    sheet: t.export.sheets.compare,
    title,
    remarks,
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
