// How long the engine takes per pen event: the app's share of budget row 1 (p95 ≤ 4 ms,
// p99 ≤ 8 ms). A fixed ring of the last 4096 events; recording allocates nothing.

import type { PenStats } from './types';

const SIZE = 4096;

export class Metrics {
  readonly #ring = new Float32Array(SIZE);
  #count = 0;

  /** Records the duration of one pen event in ms. */
  record(ms: number): void {
    this.#ring[this.#count % SIZE] = ms;
    this.#count += 1;
  }

  reset(): void {
    this.#count = 0;
  }

  /** Percentiles over the recorded events (the last 4096 at most). */
  stats(): PenStats {
    const n = Math.min(this.#count, SIZE);
    if (n === 0) return { events: 0, p50: 0, p95: 0, p99: 0, max: 0 };
    const sorted = this.#ring.slice(0, n).sort();
    const at = (q: number) => sorted[Math.min(n - 1, Math.ceil(q * n) - 1)] ?? 0;
    return {
      events: this.#count,
      p50: at(0.5),
      p95: at(0.95),
      p99: at(0.99),
      max: sorted[n - 1] ?? 0,
    };
  }
}
