// Sends pieces of handwriting to the local server to be read, newest first, two at a time, and only
// once the pen has rested on them for a moment (a line still being written is not read yet).
import { renderPiece } from './raster.js';

const SETTLE_MS = 700; // a piece is read once its newest stroke is this old and the pen is up
const RETRY_MS = 3000;

export class Reader {
  constructor({ onResult, onState, lang }) {
    this.onResult = onResult; // (rkey, result, job)
    this.onState = onState; // () => void, when what is queued or reading changes
    this.lang = lang; // () => 'de' | 'en', the language of the notebook's notes, a hint for the text model
    this.jobs = new Map(); // rkey -> job waiting
    this.reading = new Map(); // rkey -> job being read
    this.errors = new Map(); // rkey -> message
    this.max = 2;
    this.hold = false;
    this.timer = 0;
  }

  // jobs: [{ rkey, kind, strokes, S, newest }] of every piece that has no reading yet
  sync(jobs) {
    const keep = new Set(jobs.map(j => j.rkey));
    for (const [k, j] of this.jobs) if (!keep.has(k) && !j.fresh) this.jobs.delete(k); // asked-for re-reads stay
    for (const j of jobs) if (!this.reading.has(j.rkey) && !this.errors.has(j.rkey)) this.jobs.set(j.rkey, j);
    this.pump();
    this.onState();
  }
  setHold(h) {
    this.hold = h;
    if (!h) this.pump();
  }
  state(rkey) {
    if (this.reading.has(rkey)) return 'reading';
    if (this.errors.has(rkey)) return 'error';
    if (this.jobs.has(rkey)) return 'queued';
    return null;
  }
  // read again now, optionally only with the text model ('text') or the formula model ('math')
  retry(job, mode = 'auto') {
    this.errors.delete(job.rkey);
    this.jobs.set(job.rkey, { ...job, fresh: true, mode, newest: 0, prio: 10 });
    this.pump();
    this.onState();
  }
  get busy() { return this.reading.size + this.jobs.size; }

  pump() {
    clearTimeout(this.timer);
    if (this.hold) return;
    const t = Date.now();
    let wait = Infinity;
    const ready = [...this.jobs.values()].filter(j => {
      const age = t - (j.newest || 0);
      if (age >= SETTLE_MS && !(j.notBefore > t)) return true;
      wait = Math.min(wait, Math.max(SETTLE_MS - age, (j.notBefore || 0) - t));
      return false;
    }).sort((a, b) => (b.prio || 0) - (a.prio || 0) || (b.newest || 0) - (a.newest || 0));
    while (this.reading.size < this.max && ready.length) {
      const j = ready.shift();
      this.jobs.delete(j.rkey);
      this.reading.set(j.rkey, j);
      this.read(j);
    }
    if (this.jobs.size && wait < Infinity) this.timer = setTimeout(() => this.pump(), Math.max(50, wait + 20));
  }

  async read(job) {
    let done = true;
    try {
      const imgs = renderPiece(job.strokes, job.S, (w, h) => Object.assign(document.createElement('canvas'), { width: w, height: h }),
        job.kind === 'code' ? ['text'] : ['text', 'math']);
      const res = await fetch('/api/recognize', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ kind: job.kind, text: imgs.text, math: imgs.math, lang: this.lang?.() || 'en', fresh: !!job.fresh, mode: job.mode || 'auto' }),
      });
      const data = await res.json().catch(() => ({}));
      if (res.status === 503 || res.status === 502) { // the models are still starting
        done = false;
        this.reading.delete(job.rkey);
        this.jobs.set(job.rkey, { ...job, notBefore: Date.now() + RETRY_MS });
      } else if (!res.ok) {
        this.errors.set(job.rkey, data.error || `Error ${res.status}`);
      } else {
        this.onResult(job.rkey, data, job);
      }
    } catch (e) {
      done = false;
      this.reading.delete(job.rkey);
      this.jobs.set(job.rkey, { ...job, notBefore: Date.now() + RETRY_MS });
    } finally {
      if (done) this.reading.delete(job.rkey);
      this.onState();
      this.pump();
    }
  }
}
