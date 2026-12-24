import { tick } from "svelte";
import type { Figure, Period, Place, Showable } from "$lib/backend";
import type { Cell } from "$lib/table/table";

/** Pause before the panel follows the arrow keys, in milliseconds. */
export const FOLLOW_DELAY = 120;

/** A number that the user checks. */
export interface Checked {
  readonly company: string;
  /** Names the table, because two tables can have the same cell. */
  readonly table: string;
  readonly cell: Cell;
  readonly label: string;
  readonly period: Period;
  /** The number as the table shows it. */
  readonly shown: Showable;
  /** The number with its source, or the way to get it. */
  readonly figure: Figure | (() => Promise<Figure>);
  /** Puts the keyboard back on the number. */
  readonly focus: () => void;
}

/** The number that is being checked, with its source. */
export class SourcePanel {
  checked = $state.raw<Checked>();
  /** Follows `checked`, but waits while the user moves through several numbers. */
  figure = $state.raw<Figure>();
  /** The source of the number could not be read. */
  isBroken = $state(false);
  /** The number that `figure` belongs to. */
  #shown = $state.raw<Checked>();
  /** The number that is being checked, as soon as its source is known. */
  readonly current: Figure | undefined = $derived.by(() => {
    if (this.checked && typeof this.checked.figure !== "function") return this.checked.figure;
    return this.#shown === this.checked ? this.figure : undefined;
  });
  /** Place in a filing that the panel shows. The one before stays until the next one is known. */
  readonly place: Place | undefined = $derived(
    this.figure?.state === "reported" ? this.figure.source.place : undefined,
  );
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
    this.#load(next);
  }

  /** Moves to another number while the panel is open. */
  follow(next: Checked): void {
    if (!this.checked) return;
    clearTimeout(this.#timer);
    this.checked = next;
    this.#timer = setTimeout(() => {
      this.#load(next);
    }, FOLLOW_DELAY);
  }

  /** Reads the source of the number again. */
  retry(): void {
    if (this.checked) this.#load(this.checked);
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
    this.#show(undefined);
  }

  #show(figure: Figure | undefined): void {
    this.#shown = this.checked;
    this.figure = figure;
    this.isBroken = false;
  }

  #load(next: Checked): void {
    if (typeof next.figure !== "function") {
      this.#show(next.figure);
      return;
    }
    next.figure().then(
      (figure) => {
        // The user may already be at another number.
        if (this.checked === next) this.#show(figure);
      },
      (error: unknown) => {
        console.error(error);
        if (this.checked !== next) return;
        this.#show(undefined);
        this.isBroken = true;
      },
    );
  }
}
