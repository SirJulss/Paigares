// The thumbnail cache: width buckets, keys and an LRU with two limits (entries and bytes).
// No DOM in here, so the unit tests run in Node; a bitmap is anything with a size and `close()`.

import type { ThumbKey, WidthBucket } from './types';

/** The widths thumbnails are painted at, in device px (types.ts, `WidthBucket`). */
export const WIDTH_BUCKETS: readonly WidthBucket[] = [160, 240, 320, 400, 480, 640];

/** Default limits: 64 bitmaps and 32 MiB (docs/screens/course.md, "Performance"). */
export const DEFAULT_CACHE_ENTRIES = 64;
export const DEFAULT_CACHE_BYTES = 32 * 1024 * 1024;

/**
 * The bucket for a width in device px: the next bucket at or above it, 640 for anything wider,
 * 160 for anything that is not a positive number.
 */
export function bucketOf(devicePx: number): WidthBucket {
  if (!(devicePx > 0)) return 160;
  // A width that is a bucket except for float noise (160 × 1.5 = 240.00000000000003) stays in it.
  const px = devicePx - 1e-6;
  for (const bucket of WIDTH_BUCKETS) {
    if (px <= bucket) return bucket;
  }
  return 640;
}

/**
 * The cache slot of a key: everything but `rev`. A slot holds one bitmap, the newest rev painted
 * for it; an older picture of a page is never needed once a newer one exists.
 */
export function slotOf(key: Omit<ThumbKey, 'rev'>): string {
  const slot = `${key.page}|${key.width}|${key.tone}|${key.pattern}|${key.format}`;
  // A page with a picture under its ink is another picture than the same page without.
  return key.background === undefined ? slot : `${slot}|${key.background}`;
}

/** The whole key as a string: equal strings, equal bitmaps. */
export function keyOf(key: ThumbKey): string {
  return `${slotOf(key)}|${key.rev}`;
}

/** What the cache holds: an `ImageBitmap` in the app, a stand-in in unit tests. */
export interface CacheBitmap {
  readonly width: number;
  readonly height: number;
  close(): void;
}

interface Entry<B> {
  key: ThumbKey;
  bitmap: B;
  bytes: number;
}

/** The size of a bitmap in memory: four bytes per pixel. */
export function bitmapBytes(bitmap: { width: number; height: number }): number {
  return bitmap.width * bitmap.height * 4;
}

/**
 * Bitmaps by slot, least recently used first. Whatever leaves the cache (evicted, replaced,
 * invalidated, cleared) is closed. The newest entry always stays, also when it alone is over the
 * byte limit: a paint must be able to hand out what it just painted.
 */
export class ThumbCache<B extends CacheBitmap = ImageBitmap> {
  /** A `Map` keeps insertion order: the first entry is the least recently used. */
  readonly #entries = new Map<string, Entry<B>>();
  readonly #maxEntries: number;
  readonly #maxBytes: number;
  #bytes = 0;

  constructor(limits: { entries?: number; bytes?: number } = {}) {
    this.#maxEntries = Math.max(1, Math.floor(limits.entries ?? DEFAULT_CACHE_ENTRIES));
    this.#maxBytes = Math.max(0, limits.bytes ?? DEFAULT_CACHE_BYTES);
  }

  get entries(): number {
    return this.#entries.size;
  }

  get bytes(): number {
    return this.#bytes;
  }

  /**
   * The bitmap for `key`: the slot's entry when its rev is `key.rev` or newer (a request that
   * lags behind gets the newer picture, never the reverse). Marks it as used.
   */
  get(key: ThumbKey): B | undefined {
    const slot = slotOf(key);
    const entry = this.#entries.get(slot);
    if (!entry || entry.key.rev < key.rev) return undefined;
    this.#entries.delete(slot);
    this.#entries.set(slot, entry);
    return entry.bitmap;
  }

  /**
   * Stores a bitmap and returns the one the slot holds afterwards: `bitmap`, or the entry that is
   * already there with a newer rev (then `bitmap` is closed). Evicts the least recently used
   * entries until both limits hold.
   */
  put(key: ThumbKey, bitmap: B): B {
    const slot = slotOf(key);
    const old = this.#entries.get(slot);
    if (old) {
      if (old.key.rev > key.rev) {
        if (old.bitmap !== bitmap) bitmap.close();
        return this.get(old.key) ?? old.bitmap;
      }
      this.#remove(slot, old.bitmap !== bitmap);
    }
    const bytes = bitmapBytes(bitmap);
    this.#entries.set(slot, { key: { ...key }, bitmap, bytes });
    this.#bytes += bytes;
    for (const candidate of [...this.#entries.keys()]) {
      if (this.#entries.size <= this.#maxEntries && this.#bytes <= this.#maxBytes) break;
      if (candidate === slot) continue;
      this.#remove(candidate, true);
    }
    return bitmap;
  }

  /** Forgets the bitmaps of `page` older than `rev`; all of them without `rev`. */
  invalidate(page: string, rev?: number): void {
    for (const [slot, entry] of [...this.#entries]) {
      if (entry.key.page !== page) continue;
      if (rev === undefined || entry.key.rev < rev) this.#remove(slot, true);
    }
  }

  /** Forgets everything. */
  clear(): void {
    for (const slot of [...this.#entries.keys()]) this.#remove(slot, true);
  }

  #remove(slot: string, close: boolean): void {
    const entry = this.#entries.get(slot);
    if (!entry) return;
    this.#entries.delete(slot);
    this.#bytes -= entry.bytes;
    if (close) entry.bitmap.close();
  }
}
