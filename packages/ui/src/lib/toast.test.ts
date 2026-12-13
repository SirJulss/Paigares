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
