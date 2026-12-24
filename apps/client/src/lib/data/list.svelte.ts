import type { Backend, ListState } from "$lib/backend";

/** The signed list of data. The app shows what it has at once, and asks for a new list behind it. */
export class DataList {
  readonly #backend: Backend;
  /** Nothing until the first answer of the source, so that a notice does not appear and go away. */
  state = $state.raw<ListState>();
  isBusy = $state(false);

  constructor(backend: Backend) {
    this.#backend = backend;
  }

  async refresh(): Promise<void> {
    if (this.isBusy) return;
    this.isBusy = true;
    try {
      this.state = await this.#backend.refreshList();
    } catch (error) {
      // The core always answers, so its answer could not be read.
      console.error(error);
      this.state = { list: this.state?.list ?? null, problem: "content" };
    } finally {
      this.isBusy = false;
    }
  }
}
