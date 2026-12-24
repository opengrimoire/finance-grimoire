import { tick } from "svelte";
import type { Figure, Place } from "$lib/backend";
import type { Cell } from "$lib/table/table";

/** Pause before the page of a filing follows the arrow keys, in milliseconds. */
export const FOLLOW_DELAY = 120;

/** A number that the user checks. */
export interface Checked {
  readonly company: string;
  /** Names the table, because two tables can have the same cell. */
  readonly table: string;
  readonly cell: Cell;
  readonly label: string;
  readonly figure: Figure;
  /** Puts the keyboard back on the number. */
  readonly focus: () => void;
}

const placeOf = (figure: Figure): Place | undefined =>
  figure.state === "reported" ? figure.source.place : undefined;

/** The number that is being checked, and the page of the filing that shows it. */
export class SourcePanel {
  checked = $state.raw<Checked>();
  /** Follows `checked`, but waits while the user moves through several numbers. */
  place = $state.raw<Place>();
  #timer: ReturnType<typeof setTimeout> | undefined;

  /** Opens the source of a number. The same number again closes it. */
  toggle(next: Checked): void {
    const cell = this.cellIn(next.table);
    if (cell?.row === next.cell.row && cell.column === next.cell.column) {
      this.close();
      return;
    }
    clearTimeout(this.#timer);
    this.checked = next;
    this.place = placeOf(next.figure);
  }

  /** Moves to another number while the panel is open. */
  follow(next: Checked): void {
    if (!this.checked) return;
    clearTimeout(this.#timer);
    this.checked = next;
    this.#timer = setTimeout(() => (this.place = placeOf(next.figure)), FOLLOW_DELAY);
  }

  /** Returns the number of a table that is being checked. */
  cellIn(table: string): Cell | undefined {
    return this.checked?.table === table ? this.checked.cell : undefined;
  }

  /** Closes the panel and returns to the number. */
  close(): void {
    const before = this.checked;
    this.clear();
    // The page may be inert behind the panel until it is redrawn.
    void tick().then(() => before?.focus());
  }

  /** Closes the panel because its table is gone. */
  clear(): void {
    clearTimeout(this.#timer);
    this.checked = undefined;
    this.place = undefined;
  }
}
