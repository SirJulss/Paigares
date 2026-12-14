import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PEN_QUIET_MS, TOAST_MS, toasts } from './toast.svelte';

describe('toasts and the pen (plan, P5)', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    // The fake clock starts over, the toaster is one for all tests: a lift on the new clock,
    // and its quiet time gone by.
    toasts.pen(true);
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS);
  });
  afterEach(() => {
    toasts.dismiss();
    vi.useRealTimers();
  });

  it('runs no timer after a stroke when nothing waits to be shown (budget row 12)', () => {
    toasts.pen(true);
    toasts.pen(false);
    expect(vi.getTimerCount()).toBe(0);
  });

  it('holds a toast back while the pen is down and for 2 s after it lifts', () => {
    toasts.pen(true);
    toasts.show({ message: 'a' });
    vi.advanceTimersByTime(30_000);
    expect(toasts.current).toBeUndefined();
    expect(vi.getTimerCount()).toBe(0);
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS - 1);
    expect(toasts.current).toBeUndefined();
    vi.advanceTimersByTime(1);
    expect(toasts.current?.message).toBe('a');
  });

  it('holds back a toast that comes within 2 s of the lift, for the rest of that time', () => {
    toasts.pen(true);
    toasts.pen(false);
    vi.advanceTimersByTime(1_500);
    toasts.show({ message: 'b' });
    expect(toasts.current).toBeUndefined();
    vi.advanceTimersByTime(PEN_QUIET_MS - 1_500 - 1);
    expect(toasts.current).toBeUndefined();
    vi.advanceTimersByTime(1);
    expect(toasts.current?.message).toBe('b');
  });

  it('takes no toast away while the pen is down: its 10 s end 2 s after the lift', () => {
    toasts.show({ message: 'a' });
    vi.advanceTimersByTime(TOAST_MS - 1_000);
    toasts.pen(true);
    // The stroke outlasts the toast's time: nothing changes on screen under the pen.
    vi.advanceTimersByTime(5_000);
    expect(toasts.current?.message).toBe('a');
    expect(vi.getTimerCount()).toBe(0);
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS - 1);
    expect(toasts.current?.message).toBe('a');
    vi.advanceTimersByTime(1);
    expect(toasts.current).toBeUndefined();
    expect(vi.getTimerCount()).toBe(0);
  });

  it('a toast closed while the pen is down goes 2 s after the lift, also over two strokes', () => {
    toasts.show({ message: 'save failed', error: true });
    toasts.pen(true);
    // The save went through in the middle of a stroke.
    toasts.dismiss();
    expect(toasts.current?.message).toBe('save failed');
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS - 1);
    toasts.pen(true);
    vi.advanceTimersByTime(10_000);
    expect(toasts.current?.message).toBe('save failed');
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS);
    expect(toasts.current).toBeUndefined();
    expect(vi.getTimerCount()).toBe(0);
  });

  it('a newer toast replaces one that was to go, and a toast closed before it showed never shows', () => {
    toasts.show({ message: 'old' });
    toasts.pen(true);
    toasts.dismiss();
    toasts.show({ message: 'new' });
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS);
    expect(toasts.current?.message).toBe('new');
    vi.advanceTimersByTime(TOAST_MS);
    expect(toasts.current).toBeUndefined();

    // The retry notice of a failed save, taken back before the pen lifted.
    toasts.pen(true);
    toasts.show({ message: 'retrying', error: true });
    toasts.dismiss();
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS + TOAST_MS);
    expect(toasts.current).toBeUndefined();
    expect(vi.getTimerCount()).toBe(0);
  });

  it('shows a toast at once when the pen has been up for 2 s, and keeps the latest one', () => {
    toasts.pen(true);
    toasts.show({ message: 'old' });
    toasts.show({ message: 'new' });
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS);
    expect(toasts.current?.message).toBe('new');
    toasts.show({ message: 'now' });
    expect(toasts.current?.message).toBe('now');
    vi.advanceTimersByTime(TOAST_MS);
    expect(toasts.current).toBeUndefined();
    expect(vi.getTimerCount()).toBe(0);
  });
});

describe('toast actions', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    toasts.pen(true);
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS);
  });
  afterEach(() => {
    toasts.dismiss();
    vi.useRealTimers();
  });

  it('runs the action of the shown toast once and closes the toast', () => {
    const run = vi.fn();
    toasts.show({ message: 'a', action: { label: 'Rückgängig', run } });
    const id = toasts.current?.id ?? -1;
    toasts.act(id);
    expect(run).toHaveBeenCalledTimes(1);
    expect(toasts.current).toBeUndefined();
  });

  it('runs the action once when the toast stays under the pen and its button is pressed again', () => {
    const run = vi.fn();
    toasts.show({ message: 'Seite 2 liegt im Papierkorb', action: { label: 'Rückgängig', run } });
    const id = toasts.current?.id ?? -1;
    // The pen rests on the page; a finger presses the toast's button, twice.
    toasts.pen(true);
    toasts.act(id);
    // Nothing changes on screen under the pen: the toast is still there, with its button.
    expect(toasts.current?.id).toBe(id);
    toasts.act(id);
    toasts.act(id);
    expect(run).toHaveBeenCalledTimes(1);
    // It goes when the pen has been up for the quiet time, and its action stays run once.
    toasts.pen(false);
    toasts.act(id);
    vi.advanceTimersByTime(PEN_QUIET_MS);
    expect(toasts.current).toBeUndefined();
    expect(run).toHaveBeenCalledTimes(1);
    expect(vi.getTimerCount()).toBe(0);
  });

  it('ignores a toast that is no longer the shown one', () => {
    const run = vi.fn();
    toasts.show({ message: 'a', action: { label: 'x', run } });
    const id = toasts.current?.id ?? -1;
    toasts.show({ message: 'b' });
    toasts.act(id);
    expect(run).not.toHaveBeenCalled();
    expect(toasts.current?.message).toBe('b');
  });
});

describe('closing a toast by its id', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    toasts.pen(true);
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS);
  });
  afterEach(() => {
    toasts.dismiss();
    vi.useRealTimers();
  });

  it('leaves the toast of someone else alone', () => {
    // Saving fails; then a page goes to the trash and its undo chip takes the place.
    const saving = toasts.show({ message: 'save failed', error: true });
    expect(toasts.current?.id).toBe(saving);
    const chip = toasts.show({ message: 'in the trash', action: { label: 'x', run: () => {} } });
    // Saving works again: its notice is closed, and that is not the one on screen.
    toasts.dismiss(saving);
    expect(toasts.current?.id).toBe(chip);
    expect(toasts.current?.message).toBe('in the trash');
    // The chip keeps its own 10 s.
    vi.advanceTimersByTime(TOAST_MS);
    expect(toasts.current).toBeUndefined();
  });

  it('closes its own toast, shown or still waiting for the pen', () => {
    const shown = toasts.show({ message: 'save failed', error: true });
    toasts.dismiss(shown);
    expect(toasts.current).toBeUndefined();

    // Under the pen the notice only waits; saving works again before it ever showed.
    toasts.pen(true);
    const waiting = toasts.show({ message: 'save failed', error: true });
    expect(waiting).not.toBe(shown);
    toasts.dismiss(waiting);
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS + TOAST_MS);
    expect(toasts.current).toBeUndefined();
    expect(vi.getTimerCount()).toBe(0);
  });

  it('tells whoever showed a toast whether it is still there: shown or waiting, not closed or replaced', () => {
    const shown = toasts.show({ message: 'saving fails', error: true });
    expect(toasts.has(shown)).toBe(true);
    toasts.dismiss(shown);
    expect(toasts.has(shown)).toBe(false);
    // Waiting for the quiet time after the pen counts: it will show.
    toasts.pen(true);
    const waiting = toasts.show({ message: 'saving fails', error: true });
    toasts.pen(false);
    expect(toasts.has(waiting)).toBe(true);
    vi.advanceTimersByTime(PEN_QUIET_MS);
    expect(toasts.has(waiting)).toBe(true);
    // Closed under the pen it stays on screen until the quiet time is over, but it is going.
    toasts.pen(true);
    toasts.dismiss(waiting);
    expect(toasts.current?.id).toBe(waiting);
    expect(toasts.has(waiting)).toBe(false);
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS);
    // Another toast took its place.
    const first = toasts.show({ message: 'a', error: true });
    toasts.show({ message: 'b' });
    expect(toasts.has(first)).toBe(false);
  });

  it('leaves a waiting toast of someone else alone, and runs no timer for nothing', () => {
    toasts.pen(true);
    const saving = toasts.show({ message: 'save failed', error: true });
    const hint = toasts.show({ message: 'the pen helper is off' });
    toasts.dismiss(saving);
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS);
    expect(toasts.current?.id).toBe(hint);

    // Within the quiet time after a lift: the one waiting toast is closed, the timer goes too.
    toasts.dismiss();
    toasts.pen(true);
    toasts.pen(false);
    const late = toasts.show({ message: 'save failed', error: true });
    expect(vi.getTimerCount()).toBe(1);
    toasts.dismiss(late);
    expect(vi.getTimerCount()).toBe(0);
    vi.advanceTimersByTime(PEN_QUIET_MS);
    expect(toasts.current).toBeUndefined();
  });
});
