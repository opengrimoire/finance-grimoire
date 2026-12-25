import { SvelteMap } from "svelte/reactivity";
import { type Backend, type CompanyStatus, CoreError, type Summary } from "$lib/backend";

/** Tells what the numbers of a company belong to. New files and new rules change it. */
interface Asked {
  readonly revision: string;
}

/** What the app knows in short about a company. The core may not be able to read it. */
export type Brief = { readonly summary: Summary | null } | "broken";

/** The companies of the list and of this device, with their downloads. The core owns all of it. */
export class Companies {
  readonly #backend: Backend;
  /** Nothing until the core answers. */
  all = $state.raw<readonly CompanyStatus[]>();
  /** The core did not answer. */
  isBroken = $state(false);
  /** Companies that the user opened, with the last one first. */
  recent = $state.raw<readonly string[]>([]);
  /** The numbers of the companies on this device. They arrive one after another. */
  readonly briefs = new SvelteMap<string, Brief>();
  readonly #asked = new SvelteMap<string, Asked>();
  #isAsking = false;

  constructor(backend: Backend) {
    this.#backend = backend;
  }

  async follow(): Promise<void> {
    this.isBroken = false;
    try {
      this.recent = await this.#backend.recentCompanies().catch((error: unknown) => {
        // The order of the list is no reason to stop.
        console.error(error);
        return [];
      });
      await this.#backend.followCompanies((companies) => {
        this.all = companies;
        void this.#ask();
      });
    } catch (error) {
      console.error(error);
      this.isBroken = true;
    }
  }

  /** Starts a download, or goes on with one that failed. */
  download(company: string): void {
    // The core reports a failure in the status of the company.
    this.#backend.startDownload(company).catch(console.error);
  }

  cancel(company: string): void {
    this.#backend.cancelDownload(company).catch(console.error);
  }

  /** Deletes the files of a company from this device. Tells whether it worked. */
  async remove(company: string): Promise<boolean> {
    try {
      await this.#backend.removeCompany(company);
      return true;
    } catch (error) {
      console.error(error);
      return false;
    }
  }

  /** Remembers that the user opened a company. */
  opened(company: string): void {
    this.recent = [company, ...this.recent.filter((id) => id !== company)];
    this.#backend.companyOpened(company).catch(console.error);
  }

  /** Asks again for the numbers that could not be read. */
  askAgain(): void {
    for (const [id, brief] of this.briefs) if (brief === "broken") this.#asked.delete(id);
    void this.#ask();
  }

  /** Asks for the numbers that are missing or old. The core calculates new ones, so it gets one question at a time. */
  async #ask(): Promise<void> {
    const ready = (this.all ?? []).filter((company) => company.ready);
    for (const id of this.#asked.keys()) {
      if (ready.some((company) => company.id === id)) continue;
      this.#asked.delete(id);
      this.briefs.delete(id);
    }
    if (this.#isAsking) return;
    const place = ({ id }: CompanyStatus): number =>
      this.recent.includes(id) ? this.recent.indexOf(id) : Infinity;
    const next = ready
      .filter(({ id, revision }) => this.#asked.get(id)?.revision !== revision)
      .sort((a, b) => Math.sign(place(a) - place(b)) || 0)[0];
    if (next === undefined) return;
    this.#isAsking = true;
    const asked: Asked = { revision: next.revision };
    this.#asked.set(next.id, asked);
    const brief = await this.#briefOf(next.id);
    // The company may be gone, or have newer data.
    if (brief !== undefined && this.#asked.get(next.id) === asked) this.briefs.set(next.id, brief);
    this.#isAsking = false;
    await this.#ask();
  }

  async #briefOf(company: string): Promise<Brief | undefined> {
    try {
      return { summary: await this.#backend.summary(company) };
    } catch (error) {
      // The status of the company tells what happened to its files.
      if (error instanceof CoreError && ["damaged", "unknown_company"].includes(error.kind)) return undefined;
      console.error(error);
      return "broken";
    }
  }
}
