/** Width of the labels when nothing else asks for another one, in `rem`, and the most of the table that they take. */
const USUAL = 20;
const MOST_SHARE = 0.45;
/** Width in which most labels need at most two lines, and the smallest width of the labels, in `rem`. */
const READABLE = 14;
const LEAST = 10;

/**
 * Returns the width of the labels of a table, in pixels. When not all columns fit, the width is near the
 * usual one and leaves room for whole columns only, because half of a number can be read as another number.
 */
export function labelWidthFor(room: number, column: number, columns: number, rem: number): number {
  const least = LEAST * rem;
  const usual = Math.max(READABLE * rem, Math.min(USUAL * rem, room * MOST_SHARE));
  if (column <= 0 || usual + column * columns <= room) return usual;
  const widths = Array.from({ length: columns }, (_, index) => room - column * (index + 1));
  const fitting = widths.filter((width) => width >= least);
  if (fitting.length === 0) return least;
  return fitting.reduce((best, width) => (Math.abs(width - usual) < Math.abs(best - usual) ? width : best));
}
