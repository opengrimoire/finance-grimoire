/** A place in a table. Column 0 has the labels of the rows. */
export interface Position {
  readonly row: number;
  readonly column: number;
}

/** What the keyboard has to know about a table. */
export interface Shape {
  /** One entry per row. A row that is only a heading has no numbers. */
  readonly headings: readonly boolean[];
  /** Number of columns with numbers. */
  readonly columns: number;
  /** Rows that fit in the visible part. */
  readonly page: number;
}

/** The rows and columns between two places, both included. */
export interface Range {
  readonly top: number;
  readonly bottom: number;
  readonly left: number;
  readonly right: number;
}

/**
 * Returns where a key moves the focus.
 *
 * @param key - Name of the key, for example `ArrowDown`.
 * @param ends - Whether the control key is down, so Home and End go to the corners.
 * @returns The new place, or nothing when the key does not move.
 */
export function moveInGrid(key: string, ends: boolean, from: Position, shape: Shape): Position | undefined {
  const last = shape.headings.length - 1;
  const lastIn = (row: number): number => (shape.headings[row] === true ? 0 : shape.columns);
  switch (key) {
    case "ArrowLeft":
      return { ...from, column: Math.max(0, from.column - 1) };
    case "ArrowRight":
      return { ...from, column: Math.min(lastIn(from.row), from.column + 1) };
    case "Home":
      return { row: ends ? 0 : from.row, column: 0 };
    case "End":
      return ends ? { row: last, column: lastIn(last) } : { ...from, column: lastIn(from.row) };
    case "ArrowUp":
      return vertical(-1, from, shape);
    case "ArrowDown":
      return vertical(1, from, shape);
    case "PageUp":
      return vertical(-shape.page, from, shape);
    case "PageDown":
      return vertical(shape.page, from, shape);
    default:
      return undefined;
  }
}

/** Moves over rows. A column of numbers skips the headings. */
function vertical(steps: number, from: Position, { headings }: Shape): Position {
  const direction = Math.sign(steps);
  const target = Math.min(headings.length - 1, Math.max(0, from.row + steps));
  const accepts = (row: number): boolean => from.column === 0 || headings[row] === false;
  for (let row = target; row >= 0 && row < headings.length; row += direction) {
    if (accepts(row)) return { ...from, row };
  }
  for (let row = target; row !== from.row; row -= direction) {
    if (accepts(row)) return { ...from, row };
  }
  return from;
}

export function rangeOf(a: Position, b: Position): Range {
  return {
    top: Math.min(a.row, b.row),
    bottom: Math.max(a.row, b.row),
    left: Math.min(a.column, b.column),
    right: Math.max(a.column, b.column),
  };
}

export function isInRange({ row, column }: Position, range: Range): boolean {
  return row >= range.top && row <= range.bottom && column >= range.left && column <= range.right;
}

/** Joins cells for a spreadsheet. A tab or a line break inside a text would move the cells. */
export function toTabSeparated(rows: readonly (readonly string[])[]): string {
  return rows.map((cells) => cells.map((cell) => cell.replace(/\s+/gu, " ")).join("\t")).join("\n");
}
