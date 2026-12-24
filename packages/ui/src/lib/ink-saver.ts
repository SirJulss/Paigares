// The editor's road to the core for ink, and the rule it keeps (CLAUDE.md §3, docs/api/test1.md
// §1): while the pen is down the UI neither calls the core nor writes to the DOM.
//
// - `PenGate` knows whether the pen is down and lets code wait for the lift. Everything the
//   editor does after an answer or an event from the core passes it first.
// - `InkSaver` takes the engine's operations and sends them to the core, in order and one at a
//   time. Each one is sent at the pen-up that made it (budget row 9), or at the next pen-up when
//   the one before it is still on its way. A send that failed but may work later is sent again
//   with the same ids, after a pause that grows to 10 s and never while the pen is down.
// - An undo, a redo or another command of the journal (a page to the trash) takes a turn in the
//   same queue (`InkSaver.turn`): it goes to the core after every operation taken before it is
//   saved, and the operations taken after it wait until the core has answered it. A stroke that
//   is still on its way, or waits for another try, is not yet a step in the core, and commands
//   sent at the same time are not ordered with each other: without the turn an undo would take
//   back the step before the stroke the person sees as last.
// - A watch names the strokes of a page whose operations the core had not answered when an
//   `ink.page` call started, or that came while it ran. Its answer may be older than they are:
//   `InkEngine.setPageInk` keeps those strokes as the screen shows them, so ink a person just
//   wrote never leaves the screen because of a load.
// - An editor can close while its queue still holds operations (a save that fails is tried
//   again). The queue of the next editor of the same lecture goes on behind it: its operations
//   wait, so an eraser never reaches the core before the stroke it erases, and its watches name
//   the strokes of the older queue as well (#18).
// - Before the window closes, `InkSaver.hurry` ends the stroke under the pen and the pause between
//   two tries, so whatever is not saved yet is tried at once (#19, lib/closing.svelte.ts).
//
// No Svelte and no DOM in here: the editor screen wires it to the engine, the core and the
// toasts, and lib/ink-saver.test.ts runs it alone.

import type { DocId, StrokeId } from '@paigares/api';
import { opStrokes, type InkOp } from '@paigares/ink';

/** The longest pause between two tries of a save. */
export const RETRY_MAX_MS = 10_000;
/** The pause before the second try; it doubles with every further one. */
export const RETRY_FIRST_MS = 500;

/** Whether the pen is on the page, and a way to wait until it is not. */
export class PenGate {
  #down = false;
  #waiting: (() => void)[] = [];

  get down(): boolean {
    return this.#down;
  }

  /**
   * The engine's `pen` event. With `down` it only sets a field (the pen is on the page). With
   * the lift, whatever waited goes on, in the order it came, before the browser handles the
   * next input.
   */
  set(down: boolean): void {
    this.#down = down;
    if (down) return;
    const waiting = this.#waiting;
    this.#waiting = [];
    for (const go of waiting) go();
  }

  /**
   * Resolves at once while the pen is up, else when it lifts. What follows `await gate.up()`
   * runs with the pen up, until its next `await`.
   */
  up(): Promise<void> {
    if (!this.#down) return Promise.resolve();
    return new Promise((resolve) => this.#waiting.push(resolve));
  }
}

/** What the saver needs from the editor. */
export interface SaverHost {
  /**
   * The queue of an editor of the same lecture that closed and may still hold operations
   * (lib/left-ink.ts): everything taken here comes after what it holds.
   */
  behind?: InkSaver | undefined;
  /**
   * Sends one operation to the core. Called with the pen up. It resolves, once the core has
   * answered, with what follows from the answer (the undo state, a new page list); the saver
   * runs that with the pen up. It must not touch the screen before.
   */
  send(op: InkOp): Promise<() => void | Promise<void>>;
  /** Whether a send that failed may work when the same operation is sent again. */
  retryable(error: unknown): boolean;
  /**
   * Saving fails and is being tried again (true), or the tries are over (false): it works again,
   * or the core refused the operation for good. Pen up. True comes at the first failed try and
   * again for every operation taken while saving still fails, so the person who closed the
   * notice and writes on is told again.
   */
  failing(failing: boolean): void;
  /**
   * The core refused the operation for good: say so and show the core's ink again. Pen up. The
   * saver does not wait for it; the operations behind it go on.
   */
  refused(op: InkOp, error: unknown): void;
  /** Ends the stroke under the pen, if there is one, so that its operation is taken now. */
  finish?(): void;
  /** Waits between two tries; `setTimeout` unless a test brings its own. */
  wait?(ms: number): Promise<void>;
}

/** The strokes of one page a load must leave alone; see {@link InkSaver.watch}. */
export interface InkWatch {
  /** The strokes to pass to `InkEngine.setPageInk` as `keep`. It grows while the watch is open. */
  readonly keep: ReadonlySet<StrokeId>;
  /** Ends the watch, after the answer was applied or the call failed. */
  close(): void;
}

/** A place in a save queue, taken by a command of the journal; see {@link InkSaver.turn}. */
export interface SaveTurn {
  /**
   * Resolves when every operation taken before the turn has been answered: true when all of
   * them are saved, false when the core refused one for good. Then the page the person saw is
   * not the one the core has, and an undo or redo meant for it must not run. Never rejects.
   */
  readonly ready: Promise<boolean>;
  /** Ends the turn: the operations taken after it go on. Must be called, also after a failure. */
  done(): void;
}

/** What the window's journal commands need from a save queue (lib/app.svelte.ts). */
export interface SaveQueue {
  turn(): SaveTurn;
  /** How many operations the core has not answered yet. */
  readonly open: number;
  /** Brings everything of this queue to the core as soon as it can; see {@link InkSaver.hurry}. */
  hurry(): void;
}

export class InkSaver implements SaveQueue {
  readonly #gate: PenGate;
  readonly #host: SaverHost;
  /** Operations taken from the engine that the core has neither answered nor refused. */
  #open: InkOp[] = [];
  #watches = new Set<{ page: DocId; keep: Set<StrokeId> }>();
  #chain: Promise<void> = Promise.resolve();
  #failing = false;
  /** How many operations the core has refused for good. */
  #refused = 0;
  /** How many pauses the operation on its way has had: each is twice as long as the last. */
  #pauses = 0;
  /** Ends the pause between two tries, while there is one. */
  #wake: (() => void) | undefined;
  /** See {@link SaverHost.behind}; forgotten once it is empty. */
  #behind: InkSaver | undefined;

  constructor(gate: PenGate, host: SaverHost) {
    this.#gate = gate;
    this.#host = host;
    this.#behind = host.behind;
    if (host.behind) {
      this.#chain = host.behind.settled().then(() => void (this.#behind = undefined));
    }
  }

  /** Takes an operation of the engine (`engine.on('op', …)`). Never calls the core itself. */
  enqueue(op: InkOp): void {
    this.#open.push(op);
    for (const watch of this.#watches) {
      for (const id of opStrokes(op, watch.page)) watch.keep.add(id);
    }
    this.#chain = this.#chain.then(() => this.#save(op));
    this.#sayAgain();
  }

  /**
   * Saving fails and the person goes on: this change queues unsaved too. Say so again, the
   * first notice may be closed or replaced (review finding ui-save-5 of 14 December 2026).
   */
  #sayAgain(): void {
    if (this.#behind) this.#behind.#sayAgain();
    if (!this.#failing) return;
    void this.#gate.up().then(() => {
      if (this.#failing) this.#host.failing(true);
    });
  }

  /**
   * The strokes of `page` that operations add, remove or change which the core has not
   * answered yet, in this queue and in the one it goes on behind.
   */
  waiting(page: DocId): Set<StrokeId> {
    const ids = this.#behind?.waiting(page) ?? new Set<StrokeId>();
    for (const op of this.#open) {
      for (const id of opStrokes(op, page)) ids.add(id);
    }
    return ids;
  }

  /**
   * Starts watching `page`, right before an `ink.page` call for it. The core answers the call
   * with the page as it was at some moment after this; an operation it has already answered
   * is in that answer, any other may be missing. So the watch holds the strokes of the
   * operations that are open now and of those that come until it is closed.
   */
  watch(page: DocId): InkWatch {
    const keep = this.waiting(page);
    const watch = { page, keep };
    this.#watches.add(watch);
    return { keep, close: () => void this.#watches.delete(watch) };
  }

  /**
   * Takes the next place in the queue for an undo, a redo or another command of the journal.
   * `ready` resolves once everything taken before is saved, however long the tries take; what
   * is taken after waits for `done`. The place is taken now, so the order is the order in
   * which the person acted.
   */
  turn(): SaveTurn {
    const refused = this.#refused;
    let done = () => {};
    const held = new Promise<void>((resolve) => (done = resolve));
    const ready = this.#chain.then(() => this.#refused === refused);
    this.#chain = ready.then(() => held);
    return { ready, done };
  }

  /** How many operations the core has not answered yet. */
  get open(): number {
    return this.#open.length;
  }

  /**
   * The person closes the window: the stroke under the pen ends here and joins the queue, and an
   * operation that waits for another try is sent now. When it fails again, the pauses are short
   * again. `open` then counts everything of this queue that is not saved.
   */
  hurry(): void {
    this.#host.finish?.();
    this.#pauses = 0;
    this.#wake?.();
  }

  /**
   * Resolves when everything taken so far has been answered or refused, and every turn taken
   * so far has ended.
   */
  settled(): Promise<void> {
    return this.#chain;
  }

  #closed(op: InkOp): void {
    const at = this.#open.indexOf(op);
    if (at >= 0) this.#open.splice(at, 1);
  }

  /** Sends one operation until the core has answered or refused it. Never rejects. */
  async #save(op: InkOp): Promise<void> {
    const wait =
      this.#host.wait ?? ((ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms)));
    this.#pauses = 0;
    for (;;) {
      await this.#gate.up();
      let follow: () => void | Promise<void>;
      try {
        follow = await this.#host.send(op);
      } catch (error) {
        await this.#gate.up();
        if (!this.#host.retryable(error)) {
          this.#closed(op);
          this.#refused += 1;
          // The tries of this operation are over: its notice goes, and the next outage brings
          // its own (it used to stay silent after a refusal that followed a retry).
          const wasFailing = this.#failing;
          this.#failing = false;
          try {
            if (wasFailing) this.#host.failing(false);
            this.#host.refused(op, error);
          } catch {
            // The next operation still goes out.
          }
          return;
        }
        if (!this.#failing) {
          this.#failing = true;
          this.#host.failing(true);
        }
        const pause = Math.min(RETRY_MAX_MS, RETRY_FIRST_MS * 2 ** this.#pauses++);
        await new Promise<void>((resolve) => {
          this.#wake = resolve;
          void wait(pause).then(resolve);
        });
        this.#wake = undefined;
        continue;
      }
      // The core has it: the stroke is saved, whatever happens to the screen from here on.
      this.#closed(op);
      await this.#gate.up();
      try {
        await follow();
      } catch {
        // The change is saved; what could not be read back (a page list) is read again later.
      }
      await this.#gate.up();
      if (this.#failing) {
        this.#failing = false;
        this.#host.failing(false);
      }
      return;
    }
  }
}
