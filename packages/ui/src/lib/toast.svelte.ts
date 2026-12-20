// Toasts (plan, Designsystem: "Toasts kommen einzeln, bleiben 10 s und warten, solange der Stift
// aufliegt und bis 2 s danach. Fehler bleiben stehen."). One at a time; a new one replaces the
// old. A timer runs only while a toast is shown (it pauses on hover and focus) or while one
// waits for the quiet time after the pen to end: a stroke alone starts none (budget row 12).
//
// Nothing changes on screen while the pen is down (CLAUDE.md §3): a toast neither appears nor
// goes then. One whose 10 s end during a stroke, or that is closed during one (a save that
// went through at last), goes when the quiet time after the lift is over. Its action still runs
// only once, however often its button is pressed while it stays.
//
// `show` answers with the toast's id, also for one that waits: whoever showed a toast closes
// that one with `dismiss(id)` and leaves a toast of someone else alone.

export const TOAST_MS = 10_000;
export const PEN_QUIET_MS = 2_000;

export interface ToastAction {
  label: string;
  run: () => void | Promise<void>;
}

export interface Toast {
  id: number;
  message: string;
  /** A second line under the message (the PDF import's "no text" note). */
  detail?: string;
  /** The toast's action, last before the close button. */
  action?: ToastAction;
  /** A second action before it (Öffnen before Rückgängig after a PDF import). */
  secondary?: ToastAction;
  /** Errors stay until closed or replaced. */
  error?: boolean;
}

class Toaster {
  current: Toast | undefined = $state();
  #pending: Toast | undefined;
  #next = 1;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #penDown = false;
  /** When the pen lifted last, on the `performance.now()` clock. */
  #liftedAt = Number.NEGATIVE_INFINITY;
  #penTimer: ReturnType<typeof setTimeout> | undefined;
  #paused = false;
  /** The shown toast that is to go once the pen has been up for the quiet time. */
  #leaving: number | undefined;
  /** The toast whose action has run; it may still be on screen under the pen. */
  #acted: number | undefined;

  /**
   * Shows a toast, now or once the pen has been up for the quiet time, in place of whatever is
   * shown or waits. Answers with its id, for {@link dismiss}.
   */
  show(toast: Omit<Toast, 'id'>): number {
    const next = { ...toast, id: this.#next++ };
    this.#place(next);
    return next.id;
  }

  #place(toast: Toast) {
    const quiet = this.#liftedAt + PEN_QUIET_MS - performance.now();
    if (this.#penDown || quiet > 0) {
      this.#pending = toast;
      if (!this.#penDown) this.#showPendingIn(quiet);
      return;
    }
    this.#clear();
    this.#leaving = undefined;
    this.current = toast;
    this.#arm();
  }

  /**
   * The toast's action was chosen: the toast closes and the action runs, once. Under the pen
   * the toast stays on screen until the lift (nothing changes there), and a second press of its
   * button does nothing. The action is taken before the toast goes, because closing clears
   * `current` (a click handler reading it afterwards finds nothing).
   */
  act(id: number, which: 'action' | 'secondary' = 'action'): void | Promise<void> {
    if (this.current?.id !== id || this.#acted === id) return;
    this.#acted = id;
    const action = which === 'secondary' ? this.current.secondary : this.current.action;
    this.dismiss(id);
    return action?.run();
  }

  /**
   * Closes the toast with this id, shown or still waiting to be shown; any other toast stays.
   * Without an id it closes whatever is shown or waits.
   */
  dismiss(id?: number) {
    if (id !== undefined && this.#pending?.id === id) {
      // Closed before it ever showed: it does not show later either. Without it the quiet
      // time has nothing to wait for, unless a shown toast is to go then.
      this.#pending = undefined;
      if (this.#leaving === undefined && this.#penTimer !== undefined) {
        clearTimeout(this.#penTimer);
        this.#penTimer = undefined;
      }
    }
    if (id !== undefined && this.current?.id !== id) return;
    if (id === undefined) this.#pending = undefined;
    this.#clear();
    if (this.#penDown) {
      // The pen is on the page: the toast stays where it is until the pen has been up.
      this.#leaving = this.current?.id;
      return;
    }
    this.#leaving = undefined;
    this.current = undefined;
  }

  /**
   * Whether the toast with this id is still there for the person: shown, or waiting for the
   * pen's quiet time to show. False once it was closed (also while it stays on screen under
   * the pen until the lift) or another toast took its place.
   */
  has(id: number): boolean {
    return this.#pending?.id === id || (this.current?.id === id && this.#leaving !== id);
  }

  /** Whether the pen is on the page now (the long-press name of an icon control waits too). */
  get penDown(): boolean {
    return this.#penDown;
  }

  /**
   * The pen touched or lifted (P5): nothing appears while it is down and for 2 s after. Called
   * while the pen is down, so it only sets fields, and starts a timer only for a waiting toast.
   */
  pen(down: boolean) {
    this.#penDown = down;
    if (this.#penTimer !== undefined) clearTimeout(this.#penTimer);
    this.#penTimer = undefined;
    if (down) return;
    this.#liftedAt = performance.now();
    if (this.#pending || this.#leaving !== undefined) this.#showPendingIn(PEN_QUIET_MS);
  }

  /** After the quiet time: the waiting toast appears, or the one that was to go goes. */
  #showPendingIn(ms: number) {
    if (this.#penTimer !== undefined) clearTimeout(this.#penTimer);
    this.#penTimer = setTimeout(() => {
      this.#penTimer = undefined;
      const pending = this.#pending;
      this.#pending = undefined;
      const leaving = this.#leaving;
      this.#leaving = undefined;
      if (pending) this.#place(pending);
      else if (leaving !== undefined) this.dismiss(leaving);
    }, ms);
  }

  /** Hover or focus on the toast holds it (WCAG 2.2.1). */
  pause(paused: boolean) {
    this.#paused = paused;
    if (paused) {
      if (this.#timer !== undefined) clearTimeout(this.#timer);
      this.#timer = undefined;
    } else {
      this.#arm();
    }
  }

  #arm() {
    const toast = this.current;
    if (!toast || toast.error || this.#paused) return;
    if (this.#timer !== undefined) clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.dismiss(toast.id), TOAST_MS);
  }

  #clear() {
    if (this.#timer !== undefined) clearTimeout(this.#timer);
    this.#timer = undefined;
  }
}

export const toasts = new Toaster();
