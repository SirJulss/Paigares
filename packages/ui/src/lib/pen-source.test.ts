import type { LinuxHelperOptions, LinuxHelperSource, TauriCore } from '@paigares/ink';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { appEnv, isDesktopLinux, PenHelper, type PenHelperEnv } from './pen-source';
import { PEN_QUIET_MS, toasts } from './toast.svelte';

const WEBKITGTK =
  'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/60.5 Safari/605.1.15';

const core: TauriCore = {
  invoke: () => Promise.reject(new Error('no plugin in a unit test')),
  Channel: class {
    onmessage: (message: unknown) => void = () => undefined;
  },
};

/** An environment whose sources are fakes that remember their options. */
function env(available: boolean, hint: () => void = appEnv.hint) {
  const made: LinuxHelperOptions[] = [];
  const e: PenHelperEnv = {
    available: () => available,
    core: async () => core,
    create: (options) => {
      made.push(options);
      return { kind: 'gtk' } as LinuxHelperSource;
    },
    hint,
  };
  return { e, made };
}

describe('isDesktopLinux', () => {
  it('knows WebKitGTK from Android and the other desktops', () => {
    expect(isDesktopLinux(WEBKITGTK)).toBe(true);
    expect(isDesktopLinux('Mozilla/5.0 (Linux; Android 16; Pixel 9) AppleWebKit/537.36')).toBe(
      false,
    );
    expect(isDesktopLinux('Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/141.0')).toBe(false);
    expect(isDesktopLinux('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)')).toBe(false);
  });
});

describe('PenHelper', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    toasts.dismiss();
    vi.useRealTimers();
  });

  it('leaves Pointer Events alone outside the Linux app', async () => {
    const { e, made } = env(false);
    expect(await new PenHelper(e).source('auto')).toBeUndefined();
    expect(made).toEqual([]);
  });

  it('hands the engine the helper source with the setting', async () => {
    const { e, made } = env(true);
    const source = await new PenHelper(e).source('off');
    expect(source?.kind).toBe('gtk');
    expect(made[0]?.mode).toBe('off');
    expect(made[0]?.bridge).toBeDefined();
  });

  it('gives every editor a source of its own on the one clock sync of the window', async () => {
    // The second lecture's source finds the offset the first one measured and skips its pings.
    const { e, made } = env(true);
    const helper = new PenHelper(e);
    await helper.source('auto');
    await helper.source('auto');
    expect(made).toHaveLength(2);
    expect(made[0]?.sync).toEqual({ offset: 0, syncedAt: Number.NEGATIVE_INFINITY });
    expect(made[1]?.sync).toBe(made[0]?.sync);
    // Another window's helper has its own.
    const other = env(true);
    await new PenHelper(other.e).source('auto');
    expect(other.made[0]?.sync).not.toBe(made[0]?.sync);
  });

  it('falls back to Pointer Events when Tauri cannot be loaded', async () => {
    const { e } = env(true);
    e.core = () => Promise.reject(new Error('no module'));
    expect(await new PenHelper(e).source('auto')).toBeUndefined();
  });

  it('shows the hint once, never while the pen is down or within 2 s of lifting', async () => {
    const { e, made } = env(true);
    const helper = new PenHelper(e);
    await helper.source('auto');

    // The helper gives up in the middle of a stroke.
    toasts.pen(true);
    made[0]?.onDegraded?.();
    expect(toasts.current).toBeUndefined();
    vi.advanceTimersByTime(60_000);
    expect(toasts.current).toBeUndefined();

    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS - 1);
    expect(toasts.current).toBeUndefined();
    vi.advanceTimersByTime(1);
    expect(toasts.current?.message).toMatch(/pen helper|Stifthelfer/);
    expect(toasts.current?.action).toBeUndefined();
    expect(toasts.current?.error).toBeUndefined();

    // A second report (another editor's source) says nothing more, and the next editor writes
    // with Pointer Events for the rest of the session.
    toasts.dismiss();
    made[0]?.onDegraded?.();
    vi.advanceTimersByTime(60_000);
    expect(toasts.current).toBeUndefined();
    expect(await helper.source('auto')).toBeUndefined();
    expect(made).toHaveLength(1);
  });

  it('waits out a new stroke that starts inside the quiet time', async () => {
    const hint = vi.fn(appEnv.hint);
    const { e, made } = env(true, hint);
    await new PenHelper(e).source('auto');
    toasts.pen(true);
    toasts.pen(false);
    made[0]?.onDegraded?.();
    vi.advanceTimersByTime(PEN_QUIET_MS - 500);
    toasts.pen(true);
    vi.advanceTimersByTime(5_000);
    expect(toasts.current).toBeUndefined();
    toasts.pen(false);
    vi.advanceTimersByTime(PEN_QUIET_MS);
    expect(toasts.current?.message).toMatch(/pen helper|Stifthelfer/);
    expect(hint).toHaveBeenCalledTimes(1);
  });
});
