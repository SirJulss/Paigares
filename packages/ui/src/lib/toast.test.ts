import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PEN_QUIET_MS, TOAST_MS, toasts } from './toast.svelte';

describe('toasts and the pen (plan, P5)', () => {
  beforeEach(() => vi.useFakeTimers());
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
