import { tick } from "svelte";
import type { Figure, Period, Place, Quarter, Showable } from "$lib/backend";
import type { Cell } from "$lib/table/table";

/** Pause before the panel follows the arrow keys, in milliseconds. */
export const FOLLOW_DELAY = 120;

/** A number that the user checks. */
export interface Checked {
  readonly company: string;
  /** Name of the company, for a table with several ones. */
  readonly owner?: string | undefined;
  /** Names the table, because two tables can have the same cell. */
  readonly table: string;
  readonly cell: Cell;
  readonly label: string;
  readonly period: Period | Quarter;
  /** The number as the table shows it. */
  readonly shown: Showable;
  /** The number with its source, or the way to get it. */
  readonly figure: Figure | (() => Promise<Figure>);
  /** Puts the keyboard back on the number. */
  readonly focus: () => void;
}

/** A number that the user reached through another one. */
export interface Step {
  readonly figure: Figure;
  /** Names the button that led here, so that the way back puts the focus on it. */
  readonly from: string;
}

/** The number that is being checked, with its source. */
export class SourcePanel {
  checked = $state.raw<Checked>();
  /** Follows `checked`, but waits while the user moves through several numbers. */
  figure = $state.raw<Figure>();
  /** The way from the number of the table to the input or the version that the panel shows. */
  path = $state.raw<readonly Step[]>([]);
  /** The source of the number could not be read. */
  isBroken = $state(false);
  /** The number that `figure` belongs to. */
  #shown = $state.raw<Checked>();
  /** The number that is being checked, as soon as its source is known. */
  readonly current: Figure | undefined = $derived.by(() => {
    const last = this.path.at(-1);
    if (last) return last.figure;
    if (this.checked && typeof this.checked.figure !== "function") return this.checked.figure;
    return this.#shown === this.checked ? this.figure : undefined;
  });
  /** Place in a filing that the panel shows. The one before stays until the next one is known. */
  readonly place: Place | undefined = $derived.by(() => {
    const figure = this.path.at(-1)?.figure ?? this.figure;
    return figure?.state === "reported" ? figure.source.place : undefined;
  });
  #timer: ReturnType<typeof setTimeout> | undefined;

  /** Opens the source of a number. The same number again closes it. */
  toggle(next: Checked): void {
    const cell = this.cellIn(next.table);
    if (cell?.row === next.cell.row && cell.column === next.cell.column) {
      this.close();
      return;
    }
    this.#move(next);
    this.#load(next);
  }

  /** Moves to another number while the panel is open. */
  follow(next: Checked): void {
    if (!this.checked) return;
    this.#move(next);
    this.#timer = setTimeout(() => {
      this.#load(next);
    }, FOLLOW_DELAY);
  }

  /** Goes one level deeper, to an input or another version of the number. */
  enter(figure: Figure, from: string): void {
    if (this.current) this.path = [...this.path, { figure, from }];
  }

  /** Goes back until this many steps are left. Returns the step that the user leaves. */
  back(left: number): Step | undefined {
    const leaves = this.path[left];
    this.path = this.path.slice(0, left);
    return leaves;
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
    this.#move(undefined);
    this.#show(undefined);
  }

  /**
   * Closes the panel because the content behind it is new.
   *
   * @param table - Name of the table that shows now, if there is one.
   */
  renew(table: string | undefined): void {
    if (table !== undefined && this.cellIn(table)) this.close();
    else this.clear();
  }

  #move(next: Checked | undefined): void {
    clearTimeout(this.#timer);
    // The page of the last step stays until the next number has one.
    const last = this.path.at(-1);
    if (last) this.figure = last.figure;
    this.path = [];
    this.checked = next;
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
