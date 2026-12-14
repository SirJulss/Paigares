// A screen's data from the core with the loader timing of ux-design §7 (vectorlab loaders):
// nothing for the first 100 ms, then a skeleton; a reload keeps what is shown until the new data
// is there, so nothing flashes. The 100 ms timer exists only while a load runs.

export const LOADER_DELAY_MS = 100;

export class Resource<T> {
  data: T | undefined = $state.raw();
  failed = $state(false);
  /** The load has taken longer than 100 ms: show the skeleton. */
  slow = $state(false);
  #fetch: () => Promise<T>;
  #run = 0;

  constructor(fetch: () => Promise<T>) {
    this.#fetch = fetch;
  }

  get loading(): boolean {
    return this.data === undefined && !this.failed;
  }

  async load(): Promise<void> {
    const run = ++this.#run;
    const timer = setTimeout(() => {
      if (run === this.#run) this.slow = true;
    }, LOADER_DELAY_MS);
    try {
      const data = await this.#fetch();
      if (run !== this.#run) return;
      this.data = data;
      this.failed = false;
    } catch {
      if (run !== this.#run) return;
      this.failed = this.data === undefined;
    } finally {
      clearTimeout(timer);
      if (run === this.#run) this.slow = false;
    }
  }
}
