import type { Backend, ListState } from "$lib/backend";
import { isOffline } from "./notice";

/** A refused connection fails at once. The button stays busy for this time, so that the user sees the try. */
const LEAST_BUSY = 600;
/** Time between two tries that the app makes by itself, in milliseconds. */
const PAUSE = 5_000;

const wait = (time: number): Promise<void> => new Promise((done) => setTimeout(done, time));

/** The signed list of data. The app shows what it has at once, and asks for a new list behind it. */
export class DataList {
  readonly #backend: Backend;
  #request: Promise<void> | undefined;
  /** Nothing until the first answer of the source, so that a notice does not appear and go away. */
  state = $state.raw<ListState>();
  /** The user asked for another try. The tries that the app makes by itself are silent. */
  isBusy = $state(false);

  constructor(backend: Backend) {
    this.#backend = backend;
  }

  /**
   * Asks for the list, and goes on until this device has one, because the app has nothing to show without it.
   * The returned function stops it.
   */
  follow(): () => void {
    void this.#ask();
    const timer = setInterval(() => {
      if (this.state?.list === null && isOffline(this.state.problem)) void this.#ask();
    }, PAUSE);
    return () => {
      clearInterval(timer);
    };
  }

  /** Asks for the list because the user wants it. */
  async refresh(): Promise<void> {
    if (this.isBusy) return;
    this.isBusy = true;
    await Promise.all([this.#ask(), wait(LEAST_BUSY)]);
    this.isBusy = false;
  }

  /** Two tries at the same time are one. */
  #ask(): Promise<void> {
    this.#request ??= this.#load().finally(() => (this.#request = undefined));
    return this.#request;
  }

  async #load(): Promise<void> {
    try {
      this.state = await this.#backend.refreshList();
    } catch (error) {
      // The core always answers, so its answer could not be read.
      console.error(error);
      this.state = { list: this.state?.list ?? null, problem: "content" };
    }
  }
}
