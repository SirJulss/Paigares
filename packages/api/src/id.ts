// Ids: UUIDv7 (48-bit ms timestamp, 74 random bits) as 26 characters of Crockford base32, the
// same as crates/model/src/id.rs. The UI session generates the ids of strokes, courses, sections
// and of pages that come into being with their first stroke; the first page of a section is
// derived (`firstPageId`). docs/api/test1-vectors.json pins both sides.

import { blake3 } from '@noble/hashes/blake3.js';
import type { Id } from './model';

/** Crockford base32 digits in value order (no I, L, O, U); ASCII order, so text sorts like bytes. */
export const CROCKFORD = '0123456789ABCDEFGHJKMNPQRSTVWXYZ';

const DECODE: ReadonlyMap<string, number> = new Map(
  [...CROCKFORD].map((c, i) => [c, i] as [string, number]),
);

const TS_SHIFT = 80n;
const RAND_B_BITS = 62n;
const RAND_B_MASK = (1n << RAND_B_BITS) - 1n;
const RAND_MASK = (1n << 74n) - 1n;
const TS_MASK = (1n << 48n) - 1n;

/** The 26-character text of a 128-bit value. */
export function idFromBigInt(value: bigint): Id {
  let v = value;
  const out = new Array<string>(26);
  for (let i = 25; i >= 0; i--) {
    out[i] = CROCKFORD[Number(v & 31n)] ?? '0';
    v >>= 5n;
  }
  return out.join('');
}

/** The value of a canonical id text; throws on anything else (lower case, wrong length, > 2^128). */
export function idToBigInt(text: Id): bigint {
  if (text.length !== 26) throw new RangeError(`an id has 26 characters, not ${text.length}`);
  let v = 0n;
  for (let i = 0; i < 26; i++) {
    const d = DECODE.get(text[i] ?? '');
    if (d === undefined) throw new RangeError(`character ${i} is not a base32 digit`);
    if (i === 0 && d > 7) throw new RangeError('the first character of an id is 0 to 7');
    v = (v << 5n) | BigInt(d);
  }
  return v;
}

/** Whether a text is a canonical id. */
export function isId(text: string): boolean {
  try {
    idToBigInt(text);
    return true;
  } catch {
    return false;
  }
}

/** The 16 bytes of an id (big-endian, as in a UUID). */
export function idToBytes(text: Id): Uint8Array {
  let v = idToBigInt(text);
  const out = new Uint8Array(16);
  for (let i = 15; i >= 0; i--) {
    out[i] = Number(v & 0xffn);
    v >>= 8n;
  }
  return out;
}

/** The id of 16 bytes. */
export function idFromBytes(bytes: Uint8Array): Id {
  if (bytes.length !== 16) throw new RangeError('an id has 16 bytes');
  let v = 0n;
  for (const b of bytes) v = (v << 8n) | BigInt(b);
  return idFromBigInt(v);
}

function assemble(unixMs: bigint, rand: bigint): bigint {
  const randA = (rand >> RAND_B_BITS) & 0xfffn;
  const randB = rand & RAND_B_MASK;
  return ((unixMs & TS_MASK) << TS_SHIFT) | (7n << 76n) | (randA << 64n) | (2n << 62n) | randB;
}

function bigRandom(random: Uint8Array): bigint {
  if (random.length !== 10) throw new RangeError('a UUIDv7 takes 10 random bytes');
  let r = 0n;
  for (const b of random) r = (r << 8n) | BigInt(b);
  return r & RAND_MASK;
}

/** A UUIDv7 from a Unix time in ms and 10 random bytes (the low 74 bits are used). */
export function idV7(unixMs: number, random: Uint8Array): Id {
  return idFromBigInt(assemble(BigInt(unixMs), bigRandom(random)));
}

/** The creation time of a UUIDv7 in ms since the Unix epoch, or undefined for other versions. */
export function idV7UnixMs(text: Id): number | undefined {
  const v = idToBigInt(text);
  return ((v >> 76n) & 0xfn) === 7n ? Number(v >> TS_SHIFT) : undefined;
}

/**
 * Hands out UUIDv7 ids that rise strictly within one session, even when several fall into the
 * same millisecond or the clock steps back: then the 74-bit random part of the previous id is
 * counted up by one (RFC 9562 §6.2, method 2), carrying into the timestamp. Same as
 * `IdGenerator` in crates/model.
 */
export class IdGenerator {
  #last = 0n;

  /** The next id; the clock and the randomness default to `Date.now()` and `crypto`. */
  next(
    unixMs: number = Date.now(),
    random: Uint8Array = crypto.getRandomValues(new Uint8Array(10)),
  ): Id {
    const candidate = assemble(BigInt(unixMs), bigRandom(random));
    let id: bigint;
    if (candidate > this.#last) {
      id = candidate;
    } else {
      const ts = this.#last >> TS_SHIFT;
      const randA = (this.#last >> 64n) & 0xfffn;
      const rand = (randA << RAND_B_BITS) | (this.#last & RAND_B_MASK);
      id = rand === RAND_MASK ? assemble(ts + 1n, 0n) : assemble(ts, rand + 1n);
    }
    this.#last = id;
    return idFromBigInt(id);
  }
}

/**
 * A deterministic UUIDv8, as `Id::derive` in crates/model: BLAKE3 in key-derivation mode with
 * `context` over the parts, each preceded by its length as u64 LE; the first 16 bytes of the
 * hash with the version and variant bits set.
 */
export function deriveId(context: string, parts: readonly Uint8Array[]): Id {
  const size = parts.reduce((n, p) => n + 8 + p.length, 0);
  const msg = new Uint8Array(size);
  const view = new DataView(msg.buffer);
  let at = 0;
  for (const part of parts) {
    view.setBigUint64(at, BigInt(part.length), true);
    msg.set(part, at + 8);
    at += 8 + part.length;
  }
  const bytes = blake3(msg, { context: new TextEncoder().encode(context) }).slice(0, 16);
  bytes[6] = ((bytes[6] ?? 0) & 0x0f) | 0x80;
  bytes[8] = ((bytes[8] ?? 0) & 0x3f) | 0x80;
  return idFromBytes(bytes);
}

/** Key-derivation context of a section's first page (`FIRST_PAGE_CONTEXT` in crates/model). */
export const FIRST_PAGE_CONTEXT = 'paigares v1 first page of section';

/** The first page of a section: BLAKE3(section ‖ 1) as a UUIDv8, as `first_page_id`. */
export function firstPageId(section: Id): Id {
  const one = new Uint8Array(4);
  new DataView(one.buffer).setUint32(0, 1, true);
  return deriveId(FIRST_PAGE_CONTEXT, [idToBytes(section), one]);
}
