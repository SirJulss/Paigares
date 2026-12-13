// Toasts (plan, Designsystem: "Toasts kommen einzeln, bleiben 10 s und warten, solange der Stift
// aufliegt und bis 2 s danach. Fehler bleiben stehen."). One at a time; a new one replaces the
// old. The timer runs only while a toast is shown and pauses on hover and focus.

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
  #penTimer: ReturnType<typeof setTimeout> | undefined;
  #paused = false;

  show(toast: Omit<Toast, 'id'>) {
    if (this.#penDown || this.#penTimer !== undefined) {
      this.#pending = toast;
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

  /** The pen touched or lifted (P5): nothing appears while it is down and for 2 s after. */
  pen(down: boolean) {
    this.#penDown = down;
    if (this.#penTimer !== undefined) clearTimeout(this.#penTimer);
    this.#penTimer = undefined;
    if (down) return;
    this.#penTimer = setTimeout(() => {
      this.#penTimer = undefined;
      const pending = this.#pending;
      this.#pending = undefined;
      if (pending) this.show(pending);
    }, PEN_QUIET_MS);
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
