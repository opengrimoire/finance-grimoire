import type { Backend, CompanyStatus } from "$lib/backend";

/** The companies of the list and of this device, with their downloads. The core owns all of it. */
export class Companies {
  readonly #backend: Backend;
  /** Nothing until the core answers. */
  all = $state.raw<readonly CompanyStatus[]>();
  /** The core did not answer. */
  isBroken = $state(false);

  constructor(backend: Backend) {
    this.#backend = backend;
  }

  async follow(): Promise<void> {
    this.isBroken = false;
    try {
      await this.#backend.followCompanies((companies) => (this.all = companies));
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
}
