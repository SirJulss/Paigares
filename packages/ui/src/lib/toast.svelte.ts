// Toasts (plan, Designsystem: "Toasts kommen einzeln, bleiben 10 s und warten, solange der Stift
// aufliegt und bis 2 s danach. Fehler bleiben stehen."). One at a time; a new one replaces the
// old. A timer runs only while a toast is shown (it pauses on hover and focus) or while one
// waits for the quiet time after the pen to end: a stroke alone starts none (budget row 12).

export const TOAST_MS = 10_000;
export const PEN_QUIET_MS = 2_000;

export interface ToastAction {
  label: string;
  run: () => void | Promise<void>;
}

export interface Toast {
  id: number;
  message: string;
  action?: ToastAction;
  /** Errors stay until closed or replaced. */
  error?: boolean;
}

class Toaster {
  current: Toast | undefined = $state();
  #pending: Omit<Toast, 'id'> | undefined;
  #next = 1;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #penDown = false;
  /** When the pen lifted last, on the `performance.now()` clock. */
  #liftedAt = Number.NEGATIVE_INFINITY;
  #penTimer: ReturnType<typeof setTimeout> | undefined;
  #paused = false;

  show(toast: Omit<Toast, 'id'>) {
    const quiet = this.#liftedAt + PEN_QUIET_MS - performance.now();
    if (this.#penDown || quiet > 0) {
      this.#pending = toast;
      if (!this.#penDown) this.#showPendingIn(quiet);
      return;
    }
    this.#clear();
    this.current = { ...toast, id: this.#next++ };
    this.#arm();
  }

  dismiss(id?: number) {
    if (id !== undefined && this.current?.id !== id) return;
    this.#clear();
    this.current = undefined;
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
    if (this.#pending) this.#showPendingIn(PEN_QUIET_MS);
  }

  #showPendingIn(ms: number) {
    if (this.#penTimer !== undefined) clearTimeout(this.#penTimer);
    this.#penTimer = setTimeout(() => {
      this.#penTimer = undefined;
      const pending = this.#pending;
      this.#pending = undefined;
      if (pending) this.show(pending);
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
