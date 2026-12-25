import { type Backend, CoreError } from "$lib/backend";
import { today } from "$lib/company/price";
import { words } from "$lib/texts/index.svelte";
import { csvOf, excelOf } from "./files";
import type { ExportTable } from "./table";
import type { FileFormat } from "./workbook";

/** A file that the user can export now. */
export interface Offer {
  /** What the menu says. */
  readonly label: string;
  readonly format: FileFormat;
  /** Title of the file, and the name to start with. */
  readonly title: string;
  /** Prepares the content. A CSV file has only one table. */
  readonly tables: () => Promise<readonly ExportTable[]>;
}

/** Why the last export did not work. */
export type ExportProblem = "unreadable" | "not_saved" | "no_folder";

/** Offers one table in both kinds of file. */
export function tableOffers(title: string, table: () => Promise<ExportTable>): Offer[] {
  const tables = async (): Promise<ExportTable[]> => [await table()];
  return [
    { label: words.t.export.csv, format: "csv", title, tables },
    { label: words.t.export.excel, format: "excel", title, tables },
  ];
}

/** The files that a page can export, and what happened to the last one. */
export class Exporter {
  /** What the open part of the page offers. */
  offers = $state.raw<readonly Offer[]>([]);
  isPending = $state(false);
  /** Name of the last file, until the next export. */
  saved = $state<string>();
  problem = $state<ExportProblem>();
  readonly #backend: Backend;
  readonly #owner: () => string;

  /** @param owner - Returns the name of the company of the page, or an empty text on a page with several ones. */
  constructor(backend: Backend, owner: () => string) {
    this.#backend = backend;
    this.#owner = owner;
  }

  /** Name of the company that the files are about. */
  get owner(): string {
    return this.#owner();
  }

  /** Offers files as long as a part of the page shows them. For an effect: it returns its end. */
  offer(offers: readonly Offer[]): () => void {
    this.offers = offers;
    return () => {
      // Another part of the page can have its own offers already.
      if (this.offers === offers) this.offers = [];
    };
  }

  /** Prepares a file, asks for a place and writes it. Nothing happens if the user closes the dialog. */
  async run({ format, title, tables }: Offer): Promise<void> {
    if (this.isPending) return;
    this.isPending = true;
    this.saved = undefined;
    this.problem = undefined;
    try {
      const content = await tables();
      const [first] = content;
      if (!first) throw new Error("An export needs a table");
      const workbook = format === "csv" ? csvOf(first, words) : excelOf(title, content, today(), words);
      const dialog = words.t.export.label;
      const file = await this.#backend.saveExport({ workbook, format, name: title, title: dialog });
      this.saved = file ?? undefined;
    } catch (error) {
      console.error(error);
      this.problem = error instanceof CoreError && error.kind === "not_saved" ? "not_saved" : "unreadable";
    } finally {
      this.isPending = false;
    }
  }

  /** Shows the last file in its folder. */
  async openFolder(): Promise<void> {
    try {
      await this.#backend.openExportFolder();
    } catch (error) {
      console.error(error);
      this.problem = "no_folder";
    }
  }
}
