// The acceptance rules of the Linux pen helper's source, measured in the simulated world against
// what the base revision did in the same orders (base.json, written by
// scripts/record-pen-sim-base.mjs).
//
// 1. Healthy orders (see `healthy` in grid.ts): nothing is lost that the base does not lose,
//    nothing is drawn twice (2 ms at a seam aside), no contact counts as missed, the helper
//    stays on and draws every stroke. Where the base does all of that too, the strokes are
//    the same as the base's. (The base itself draws strokes twice and counts missed contacts
//    in some healthy orders, when the emulated mouse lags by more than a contact lasts.)
// 2. Every other order: the pen writes afterwards (both probes), a finger scrolls afterwards
//    wherever it does in the base, and over all orders less ink is lost than in the base.
//    Two bounds hold in all but a known number of orders (README, "Known limits"): no order
//    loses more than 300 ms of ink more than the base, and no order draws more than 20 ms
//    twice unless the base draws as much twice.
//
// The unit tests play a reduced grid: every healthy order that is not random, and every eighth
// of the others. `PEN_SIM_FULL=1` plays all of them, as the property tests do with their case
// count.

import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { InputController } from '../controller';
import { createClockSync, createLinuxHelperSource } from '../linux-helper';
import { createPointerSource } from '../pointer';
import { grid, healthy, random } from './grid';
import { play, type Implementation, type Order, type Outcome } from './world';

/** What base.json keeps of an outcome. */
type Kept = Pick<Outcome, 'lost' | 'dup' | 'missed' | 'probes' | 'finger' | 'strokes'>;

interface Fixture {
  /** The revision the outcomes were recorded from. */
  revision: string;
  /** SHA-256 of the names of the orders, one per line: the grid the outcomes belong to. */
  grid: string;
  /**
   * The different outcomes, as `lost|dup|missed|probes|finger|strokes`; random orders without
   * their strokes.
   */
  outcomes: string[];
  /** For every order of the grid the index of its outcome, in base 36. */
  orders: string;
}

const fixtureUrl = new URL('./base.json', import.meta.url);
const gridHash = (orders: Order[]) =>
  createHash('sha256')
    .update(orders.map((o) => o.name).join('\n'))
    .digest('hex');

function readBase(orders: Order[]): Kept[] {
  const fixture = JSON.parse(readFileSync(fixtureUrl, 'utf8')) as Fixture;
  if (fixture.grid !== gridHash(orders)) {
    throw new Error('base.json belongs to another grid: run scripts/record-pen-sim-base.mjs');
  }
  return fixture.orders.split(' ').map((index) => {
    const [lost, dup, missed, probes, finger, strokes] = (
      fixture.outcomes[Number.parseInt(index, 36)] as string
    ).split('|');
    return {
      lost: Number(lost),
      dup: Number(dup),
      missed: Number(missed),
      probes: probes === '1',
      finger: finger === '1',
      strokes: strokes as string,
    };
  });
}

const all = grid();
const record = process.env.PEN_SIM_RECORD;
/** How many fault orders break a bound or cost more than in the base. */
const KNOWN = {
  all: { over: 1, doubled: 5, worse: 273 },
  reduced: { over: 0, doubled: 1, worse: 35 },
};

describe.skipIf(record !== undefined)('the pen helper source in the simulated world', () => {
  const full = process.env.PEN_SIM_FULL === '1';
  const current: Implementation = {
    createLinuxHelperSource,
    createClockSync,
    createPointerSource,
    InputController,
  };
  const picked = all.flatMap((order, index) =>
    full || (healthy(order) && !random(order)) || index % 8 === 0 ? [{ order, index }] : [],
  );

  it(`keeps the rules in ${full ? 'all' : 'the reduced grid of'} ${picked.length} orders`, async () => {
    const base = readBase(all);
    const broken: string[] = [];
    let lost = 0;
    let lostBefore = 0;
    let over = 0;
    let doubled = 0;
    let worse = 0;
    for (const { order, index } of picked) {
      const was = base[index] as Kept;
      const now = await play(current, order);
      const fail = (what: string) =>
        broken.push(`${order.name}: ${what}\n  base ${was.strokes}\n  now  ${now.strokes}`);
      if (!now.probes) fail('the pen does not write afterwards');
      if (!now.finger && was.finger) fail('a finger does not scroll afterwards');
      if (!healthy(order)) {
        lost += now.lost;
        lostBefore += was.lost;
        if (now.lost > was.lost + 300) over++;
        if (now.dup > 20 && now.dup > was.dup) doubled++;
        if (now.lost > was.lost + 5 || now.dup > was.dup + 2) worse++;
        continue;
      }
      if (now.lost > was.lost) fail(`loses ${now.lost} ms, the base ${was.lost}`);
      if (order.offAt !== undefined || order.remountAt !== undefined) {
        // The setting `Aus` switches the helper off, and a source that is mounted inside a
        // contact has not seen its start: the mouse draws then, as in the base.
        if (now.strokes !== was.strokes) fail('draws something else than the base');
        if (now.missed > was.missed) fail(`counts ${now.missed} missed, the base ${was.missed}`);
        continue;
      }
      if (now.dup > 2) fail(`draws ${now.dup} ms twice`);
      if (now.missed > 0) fail(`counts ${now.missed} missed`);
      if (now.off) fail('switches the helper off');
      if (now.strokes.includes('mouse')) fail('draws with the mouse');
      const clean = was.missed === 0 && was.dup <= 2 && !was.strokes.includes('mouse');
      if (!random(order) && clean && now.strokes !== was.strokes) {
        fail('draws something else than the base');
      }
    }
    expect(broken.slice(0, 20).join('\n')).toBe('');
    if (process.env.PEN_SIM_COUNTS) console.log({ over, doubled, worse, lost, lostBefore });
    expect(lost).toBeLessThan(lostBefore);
    // Orders in which a fault costs more than the bounds allow, or more ink than in the base
    // within them (README, "Known limits"). The counts only go down.
    const known = full ? KNOWN.all : KNOWN.reduced;
    expect(over, 'orders that lose over 300 ms more than the base').toBeLessThanOrEqual(known.over);
    expect(doubled, 'orders that draw over 20 ms twice').toBeLessThanOrEqual(known.doubled);
    expect(worse, 'orders that cost more than in the base').toBeLessThanOrEqual(known.worse);
  }, 300_000);
});

// `PEN_SIM_RECORD=<directory>` records base.json from the sources in that directory
// (scripts/record-pen-sim-base.mjs puts those of a revision there).
describe.skipIf(record === undefined)('recording the base', () => {
  it('plays every order against the sources of the revision', async () => {
    const from = (file: string) => import(/* @vite-ignore */ `${record}/${file}`);
    const base = {
      ...(await from('input/linux-helper.ts')),
      ...(await from('input/pointer.ts')),
      ...(await from('input/controller.ts')),
    } as Implementation;
    const outcomes = new Map<string, number>();
    const orders: string[] = [];
    for (const order of all) {
      const o = await play(base, order);
      const strokes = random(order) ? '' : o.strokes;
      const key = [o.lost, o.dup, o.missed, o.probes ? 1 : 0, o.finger ? 1 : 0, strokes].join('|');
      if (!outcomes.has(key)) outcomes.set(key, outcomes.size);
      orders.push((outcomes.get(key) as number).toString(36));
    }
    const fixture: Fixture = {
      revision: process.env.PEN_SIM_REVISION ?? 'unknown',
      grid: gridHash(all),
      outcomes: [...outcomes.keys()],
      orders: orders.join(' '),
    };
    writeFileSync(fixtureUrl, `${JSON.stringify(fixture, null, 2)}\n`);
    expect(orders).toHaveLength(all.length);
  }, 600_000);
});
