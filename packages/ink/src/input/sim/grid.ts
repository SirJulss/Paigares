// The orders the simulated pen plays (world.ts), and which of them count as healthy.

import type { Contact, Order } from './world';

/**
 * Whether nothing is wrong with the helper in `order`: it reports every contact within 10 ms,
 * is never held up, and its clock offset is right to 5 ms. The emulated mouse may lag up to
 * 90 ms (WebKit's is known to lag up to 100 ms) and do what a mouse of its own accord does:
 * lose its capture or its lift, report a move without a button, press twice. The window may
 * lose the focus.
 */
export function healthy(order: Order): boolean {
  if ((order.stalls ?? []).length > 0 || order.helperDeadFrom !== undefined) return false;
  if ((order.busy ?? []).length > 0 || (order.burst ?? 0) > 8) return false;
  if (Math.abs(order.offsetErr ?? 0) > 5) return false;
  return order.contacts.every(
    (c) =>
      !c.hMiss &&
      !c.hLostUp &&
      (c.hLag ?? 2) + (order.hJit ?? 0) <= 10 &&
      (c.dLag ?? 1) + (order.dJit ?? 0) <= 90,
  );
}

/** Whether `order` is one of the random ones: base.json keeps no strokes of those. */
export function random(order: Order): boolean {
  return /^[RS]\d/.test(order.name);
}

/** A small seeded generator (mulberry32), so the random orders are the same in every run. */
function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * `count` random orders from `seed` on: two to six contacts, dots to long strokes, 8 to 400 ms
 * apart, with rests, hovering, and what the mouse does of its own accord; both lags jittered.
 * Half of them have a fault of the helper on top, the other half are healthy, with a clock
 * that is off by up to `skew` ms.
 */
function randomOrders(prefix: string, seed: number, count: number, skew: number): Order[] {
  const orders: Order[] = [];
  for (let i = 0; i < count; i++) {
    const r = rng(seed + i);
    const pick = <T>(xs: readonly T[]) => xs[Math.floor(r() * xs.length)] as T;
    const fault = r() < 0.5;
    const hJit = Math.floor(r() * 8);
    const hLag = Math.floor(r() * (10 - hJit)) + (fault && r() < 0.3 ? pick([20, 40, 80, 150]) : 0);
    const dJit = Math.floor(r() * 60);
    const dLag = 1 + Math.floor(r() * (89 - dJit)) + (fault && r() < 0.2 ? pick([40, 100]) : 0);
    const n = 2 + Math.floor(r() * 5);
    const contacts: Contact[] = [];
    const blurAt: number[] = [];
    let t = 100;
    for (let k = 0; k < n; k++) {
      const len = pick([0, 0, 15, 40, 120, 300, 600]);
      const c: Contact = { start: t, end: t + len, hLag, dLag };
      if (len >= 120 && r() < 0.25) {
        const from = t + 40 + Math.floor(r() * (len - 80));
        c.rest = [from, Math.min(t + len - 1, from + 100 + Math.floor(r() * 400))];
      }
      if (len >= 40 && r() < 0.15) c.dDoublePressAt = t + 5 + Math.floor(r() * (len - 5));
      if (len >= 40 && r() < 0.15) c.dSplitAt = t + 5 + Math.floor(r() * (len - 5));
      else if (len >= 40 && r() < 0.1) c.dCancelAt = t + 5 + Math.floor(r() * (len - 5));
      if (r() < 0.08) c.dLostUp = true;
      if (r() < 0.4) c.hoverAfter = 20 + Math.floor(r() * 300);
      if (len >= 40 && r() < 0.06) blurAt.push(t + Math.floor(r() * len));
      if (fault && r() < 0.12) c.hMiss = true;
      if (fault && r() < 0.08) c.hLostUp = true;
      contacts.push(c);
      const gap = pick([8, 15, 30, 60, 100, 200, 400]);
      if (c.hoverAfter) c.hoverAfter = Math.min(c.hoverAfter, gap - 16);
      if (c.hoverAfter !== undefined && c.hoverAfter < 16) delete c.hoverAfter;
      t += len + gap;
    }
    const order: Order = { name: '', contacts, blurAt, hJit, dJit, jitPhase: r() * 6 };
    if (fault) {
      const f = r();
      const from = () => 100 + Math.floor(r() * (t - 100));
      if (f < 0.25) order.helperDeadFrom = from();
      else if (f < 0.55) {
        const a = from();
        order.stalls = [[a, a + pick([60, 150, 260, 400, 800])]];
      } else if (f < 0.7) order.offsetErr = pick([-60, -20, 20, 60, 200]);
      else if (f < 0.8) order.burst = pick([16, 32, 64]);
      else if (f < 0.9) {
        const a = from();
        order.busy = [
          {
            from: a,
            to: a + pick([80, 200, 500]),
            first: pick(['dom', 'helper'] as const),
            timers: pick(['first', 'last'] as const),
          },
        ];
      }
    } else if (skew > 0) {
      order.offsetErr = Math.round((r() * 2 - 1) * skew);
    }
    order.name = `${prefix}${i} ${JSON.stringify({ ...order, name: undefined })}`;
    orders.push(order);
  }
  return orders;
}

/** Every order of the grid, always in the same sequence. */
export function grid(): Order[] {
  const orders: Order[] = [];

  // 1. One long stroke: helper stalls, a lost capture, a move without a button, a blur, a
  //    helper that dies, lag on either side, a wrong clock offset.
  const stalls: ([number, number] | undefined)[] = [
    undefined,
    [300, 400],
    [300, 580],
    [300, 620],
    [300, 750],
    [300, 1000],
    [300, 1400],
    [600, 1000],
    [700, 1000],
  ];
  const cancels = [undefined, 350, 560, 610, 640, 700, 800, 880];
  const splits = [undefined, 350, 610, 640, 700, 880];
  const blurs = [undefined, 250, 450, 640, 850];
  const deaths = [undefined, 300, 700, 850];
  const lags: [number, number][] = [
    [2, 1],
    [30, 1],
    [2, 40],
    [2, 90],
    [45, 1],
  ];
  const errs = [0, -20, 20, -200, 200];
  for (const stall of stalls)
    for (const cancel of cancels)
      for (const split of splits) {
        if (cancel !== undefined && split !== undefined) continue;
        for (const blur of blurs)
          for (const dead of deaths) {
            if (dead !== undefined && stall !== undefined) continue;
            for (const [hLag, dLag] of lags)
              for (const err of errs) {
                if (err !== 0 && (hLag !== 2 || dLag !== 1)) continue;
                const contact: Contact = { start: 100, end: 900, hLag, dLag };
                if (cancel !== undefined) contact.dCancelAt = cancel;
                if (split !== undefined) contact.dSplitAt = split;
                const order: Order = {
                  name: `long stall=${stall} cancel=${cancel} split=${split} blur=${blur} dead=${dead} hLag=${hLag} dLag=${dLag} err=${err}`,
                  contacts: [contact],
                  stalls: stall ? [stall] : [],
                  blurAt: blur !== undefined ? [blur] : [],
                  offsetErr: err,
                };
                if (dead !== undefined) order.helperDeadFrom = dead;
                orders.push(order);
              }
          }
      }

  // 2. Two contacts in a row: dots and strokes, close together, one of them missed by the
  //    helper, lag, a stall over the gap or over the first contact.
  const lengths = [0, 30, 120, 400];
  const gaps = [15, 40, 80, 160, 300];
  const pairLags: [number, number][] = [
    [2, 1],
    [30, 1],
    [60, 1],
    [2, 40],
    [2, 90],
    [2, 130],
    [110, 1],
  ];
  for (const first of lengths)
    for (const second of lengths)
      for (const gap of gaps)
        for (const miss of [undefined, 0, 1])
          for (const [hLag, dLag] of pairLags)
            for (const stall of [undefined, 'between', 'first'] as const) {
              const from = 100 + first + gap;
              orders.push({
                name: `pair first=${first} second=${second} gap=${gap} miss=${miss} hLag=${hLag} dLag=${dLag} stall=${stall}`,
                contacts: [
                  { start: 100, end: 100 + first, hLag, dLag, hMiss: miss === 0 },
                  { start: from, end: from + second, hLag, dLag, hMiss: miss === 1 },
                ],
                stalls:
                  stall === 'between'
                    ? [[100 + first - 1, from + 200]]
                    : stall === 'first'
                      ? [[100, 100 + first + 300]]
                      : [],
              });
            }

  // 3. The mouse presses twice inside one contact.
  for (const press of [120, 300, 480, 495])
    for (const [hLag, dLag] of [
      [2, 1],
      [30, 1],
      [2, 40],
    ] as [number, number][])
      for (const stall of [undefined, [150, 470]] as ([number, number] | undefined)[])
        orders.push({
          name: `double press=${press} hLag=${hLag} dLag=${dLag} stall=${stall}`,
          contacts: [{ start: 100, end: 500, hLag, dLag, dDoublePressAt: press }],
          stalls: stall ? [stall] : [],
        });

  // 4. Lost lifts.
  for (const lost of ['h', 'd', 'hd'])
    for (const gap of [40, 200, 600])
      for (const blur of [undefined, 450])
        orders.push({
          name: `lost lift=${lost} gap=${gap} blur=${blur}`,
          contacts: [
            { start: 100, end: 400, hLostUp: lost.includes('h'), dLostUp: lost.includes('d') },
            { start: 400 + gap, end: 700 + gap },
          ],
          blurAt: blur !== undefined ? [blur] : [],
        });

  // 5. A helper that is held up for long inside a stroke: the mouse loses its capture or is
  //    split meanwhile, and the next contact begins before or after the helper is back.
  for (const dLag of [1, 20])
    for (const cancel of [undefined, 600, 700, 850])
      for (const next of [950, 1000, 1100])
        for (const back of [960, 1000, next + 50, next + 150, next + 400]) {
          const first: Contact = { start: 100, end: 900, dLag };
          if (cancel !== undefined) first.dCancelAt = cancel;
          orders.push({
            name: `held dLag=${dLag} cancel=${cancel} next=${next} back=${back}`,
            contacts: [first, { start: next, end: next + 200, dLag }],
            stalls: [[300, back]],
          });
        }
  for (const cancel of [620, 700])
    for (const split of [cancel + 20, 860, 880, 895])
      orders.push({
        name: `held cancel=${cancel} split=${split}`,
        contacts: [{ start: 100, end: 900, dCancelAt: cancel, dSplitAt: split }],
        stalls: [[300, 610]],
      });
  for (const press of [650, 700, 880])
    for (const back of [610, 800, 1000])
      orders.push({
        name: `held double press=${press} back=${back}`,
        contacts: [{ start: 100, end: 900, dDoublePressAt: press }],
        stalls: [[300, back]],
      });
  for (const cancel of [600, 700])
    orders.push({
      name: `dead cancel=${cancel} two more contacts`,
      contacts: [
        { start: 100, end: 900, dCancelAt: cancel },
        { start: 1100, end: 1300 },
        { start: 1500, end: 1700 },
      ],
      helperDeadFrom: 300,
    });
  for (const cancel of [650, 750])
    orders.push({
      name: `held twice cancel=${cancel}`,
      contacts: [{ start: 100, end: 900, dCancelAt: cancel }],
      stalls: [
        [300, 620],
        [700, 1000],
      ],
    });
  for (const blur of [650, 750])
    for (const cancel of [700, 800])
      orders.push({
        name: `held blur=${blur} cancel=${cancel}`,
        contacts: [{ start: 100, end: 900, dCancelAt: cancel }],
        stalls: [[300, 620]],
        blurAt: [blur],
      });
  for (const split of [1050, 1150])
    orders.push({
      name: `held into the next contact, split=${split}`,
      contacts: [
        { start: 100, end: 900 },
        { start: 1000, end: 1200, dSplitAt: split },
      ],
      stalls: [[300, 1100]],
    });
  // Ordinary handwriting under a helper that is held up or dies: strokes of 150 ms every
  // 300 ms.
  for (const stall of [undefined, [180, 500], [180, 1000], [420, 700]] as (
    [number, number] | undefined
  )[])
    for (const dead of [undefined, 180, 320, 420]) {
      if ((stall === undefined) === (dead === undefined)) continue;
      for (const dLag of [1, 40]) {
        const order: Order = {
          name: `writing stall=${stall} dead=${dead} dLag=${dLag}`,
          contacts: [0, 1, 2, 3, 4].map((i) => ({
            start: 100 + i * 300,
            end: 250 + i * 300,
            dLag,
          })),
          stalls: stall ? [stall] : [],
        };
        if (dead !== undefined) order.helperDeadFrom = dead;
        orders.push(order);
      }
    }

  // 6. A pen that holds still inside a stroke for 400 ms: the helper has nothing to say, and
  //    the mouse may be reported where it is, press twice, lose its capture, or the window
  //    lose the focus. Then the helper is healthy. It may also die or be held up meanwhile.
  for (const [hLag, dLag] of [
    [2, 1],
    [10, 1],
    [2, 40],
    [2, 90],
    [10, 90],
  ] as [number, number][])
    for (const during of ['nothing', 'still', 'press', 'split', 'cancel', 'blur'] as const)
      for (const fault of [undefined, 'dead', 'stall'] as const) {
        const contact: Contact = { start: 100, end: 900, hLag, dLag, rest: [300, 700] };
        if (during === 'still') contact.dStillAt = 620;
        if (during === 'press') contact.dDoublePressAt = 620;
        if (during === 'split') contact.dSplitAt = 620;
        if (during === 'cancel') contact.dCancelAt = 620;
        const order: Order = {
          name: `rest hLag=${hLag} dLag=${dLag} during=${during} fault=${fault}`,
          contacts: [contact],
          blurAt: during === 'blur' ? [620] : [],
          stalls: fault === 'stall' ? [[500, 1000]] : [],
        };
        if (fault === 'dead') order.helperDeadFrom = 500;
        orders.push(order);
      }

  // 7. A healthy helper at the edge of punctual (10 ms), with what the mouse does on its own.
  for (const dLag of [1, 40, 90])
    for (const what of ['nothing', 'split', 'cancel', 'press', 'blur', 'lost lift'] as const)
      for (const when of [350, 880]) {
        const contact: Contact = { start: 100, end: 900, hLag: 10, dLag };
        if (what === 'split') contact.dSplitAt = when;
        if (what === 'cancel') contact.dCancelAt = when;
        if (what === 'press') contact.dDoublePressAt = when;
        if (what === 'lost lift') contact.dLostUp = true;
        orders.push({
          name: `punctual dLag=${dLag} ${what} at=${when}`,
          contacts: [contact, { start: 1000, end: 1200, hLag: 10, dLag }],
          blurAt: what === 'blur' ? [when] : [],
        });
      }
  for (const first of lengths)
    for (const second of lengths)
      for (const gap of [15, 80, 300])
        for (const dLag of [1, 90]) {
          const from = 100 + first + gap;
          orders.push({
            name: `punctual pair first=${first} second=${second} gap=${gap} dLag=${dLag}`,
            contacts: [
              { start: 100, end: 100 + first, hLag: 10, dLag },
              { start: from, end: from + second, hLag: 10, dLag },
            ],
          });
        }

  // 8. A busy page: it handles nothing for a while, then everything that came in, the mouse's
  //    events before the helper's or after, its timers first or last.
  for (const first of ['dom', 'helper'] as const)
    for (const timers of ['first', 'last'] as const) {
      for (const [from, to] of [
        [300, 400],
        [300, 620],
        [300, 1000],
        [80, 200],
        [850, 1100],
      ] as [number, number][])
        orders.push({
          name: `busy ${from}-${to} ${first} first, timers ${timers}: one stroke`,
          contacts: [{ start: 100, end: 900 }],
          busy: [{ from, to, first, timers }],
        });
      for (const [from, to] of [
        [350, 480],
        [350, 600],
        [300, 800],
        [480, 560],
        [80, 600],
      ] as [number, number][])
        for (const second of [0, 200])
          orders.push({
            name: `busy ${from}-${to} ${first} first, timers ${timers}: lift and a contact of ${second} ms`,
            contacts: [
              { start: 100, end: 400 },
              { start: 500, end: 500 + second },
            ],
            busy: [{ from, to, first, timers }],
          });
    }

  // 9. The mouse presses twice while the pen moves, and soon after the pen holds still inside
  //    the stroke, or until it lifts.
  for (const dLag of [1, 20, 40, 60, 90])
    for (const hLag of [2, 10])
      for (const press of [200, 260, 290])
        for (const restFor of [150, 240, 260, 300, 400, 800])
          for (const then of ['move', 'lift'] as const) {
            const rest: [number, number] = [300, 300 + restFor];
            const end = then === 'lift' ? rest[1] : rest[1] + 200;
            orders.push({
              name: `press before a rest dLag=${dLag} hLag=${hLag} press=${press} rest=${restFor} then=${then}`,
              contacts: [
                { start: 100, end, hLag, dLag, dDoublePressAt: press, rest },
                { start: end + 300, end: end + 500, hLag, dLag },
              ],
            });
          }

  // 10. What else happens around a stroke, each with a healthy helper and with one that is
  //     late, dead, held up or off by 50 ms.
  const calm: [number, number][] = [
    [2, 1],
    [10, 1],
    [2, 40],
    [2, 90],
    [10, 90],
  ];
  const slow: [number, number][] = [
    [30, 1],
    [2, 130],
    [45, 40],
  ];
  const faults = [undefined, 'dead300', 'dead550', 'stall-lift', 'stall-mid', 'err50'] as const;
  const withFault = (order: Order, fault: (typeof faults)[number]): Order => {
    if (fault === 'dead300') order.helperDeadFrom = 300;
    if (fault === 'dead550') order.helperDeadFrom = 550;
    if (fault === 'stall-lift') order.stalls = [[380, 700]];
    if (fault === 'stall-mid') order.stalls = [[200, 330]];
    if (fault === 'err50') order.offsetErr = 50;
    order.name += ` fault=${fault}`;
    return order;
  };
  // The pen hovers between strokes, and the mouse may lose a lift meanwhile.
  for (const [hLag, dLag] of [...calm, ...slow])
    for (const hover of [60, 300])
      for (const lostUp of [false, true])
        for (const gap of [40, 120, 400])
          for (const fault of faults)
            orders.push(
              withFault(
                {
                  name: `hover=${hover} lostUp=${lostUp} gap=${gap} hLag=${hLag} dLag=${dLag}`,
                  contacts: [
                    {
                      start: 100,
                      end: 400,
                      hLag,
                      dLag,
                      hoverAfter: Math.min(hover, gap - 16),
                      dLostUp: lostUp,
                    },
                    { start: 400 + gap, end: 600 + gap, hLag, dLag, hoverAfter: hover },
                    { start: 800 + gap, end: 900 + gap, hLag, dLag },
                  ],
                },
                fault,
              ),
            );
  // The helper reports the pen out of range and in again inside a stroke.
  for (const [hLag, dLag] of [...calm, ...slow])
    for (const blip of [
      [400, 430],
      [400, 700],
      [880, 890],
    ] as [number, number][])
      for (const gap of [false, true])
        for (const fault of faults)
          orders.push(
            withFault(
              {
                name: `out and in=${blip} gap=${gap} hLag=${hLag} dLag=${dLag}`,
                contacts: [
                  { start: 100, end: 900, hLag, dLag, proxBlip: blip, proxGap: gap },
                  { start: 1000, end: 1100, hLag, dLag },
                ],
              },
              fault,
            ),
          );
  // The helper's messages arrive in bursts.
  for (const burst of [8, 16, 32, 64, 120])
    for (const dLag of [1, 40, 90])
      for (const what of ['long', 'pair15', 'pair80', 'taps', 'press', 'split', 'lostup'] as const)
        for (const fault of faults) {
          const long: Contact = { start: 100, end: 900, hLag: 1, dLag };
          let contacts: Contact[] = [long];
          if (what === 'taps') {
            contacts = [0, 1, 2, 3].map((i) => ({
              start: 100 + i * 60,
              end: 100 + i * 60,
              hLag: 1,
              dLag,
            }));
          } else if (what === 'pair15' || what === 'pair80') {
            contacts = [
              { start: 100, end: 400, hLag: 1, dLag },
              { start: what === 'pair15' ? 415 : 480, end: 700, hLag: 1, dLag },
            ];
          }
          if (what === 'press') long.dDoublePressAt = 880;
          if (what === 'split') long.dSplitAt = 880;
          if (what === 'lostup') {
            long.dLostUp = true;
            contacts.push({ start: 1100, end: 1300, hLag: 1, dLag });
          }
          orders.push(
            withFault({ name: `burst=${burst} dLag=${dLag} ${what}`, contacts, burst }, fault),
          );
        }
  // A finger rests on the page during the stroke, or the touchpad moves.
  for (const [hLag, dLag] of [...calm, ...slow])
    for (const what of ['touch', 'bump', 'bump-hover'] as const)
      for (const fault of faults) {
        const order: Order = {
          name: `${what} hLag=${hLag} dLag=${dLag}`,
          contacts: [
            { start: 100, end: 900, hLag, dLag, hoverAfter: 200 },
            { start: 1200, end: 1400, hLag, dLag },
          ],
        };
        if (what === 'touch') order.touch = [300, 500];
        if (what === 'bump') order.bumpAt = [450, 460];
        if (what === 'bump-hover') order.bumpAt = [1000, 1010];
        orders.push(withFault(order, fault));
      }
  // The setting goes to Aus inside a stroke (and back), or the editor is mounted again.
  for (const [hLag, dLag] of [...calm, ...slow])
    for (const what of ['off', 'off-on', 'remount', 'remount-early'] as const)
      for (const fault of faults) {
        const order: Order = {
          name: `${what} hLag=${hLag} dLag=${dLag}`,
          contacts: [
            { start: 100, end: 900, hLag, dLag },
            { start: 1200, end: 1400, hLag, dLag },
            { start: 1500, end: 1600, hLag, dLag },
          ],
        };
        if (what === 'off' || what === 'off-on') order.offAt = 500;
        if (what === 'off-on') order.onAt = 1000;
        if (what === 'remount') order.remountAt = 500;
        if (what === 'remount-early') order.remountAt = 102;
        orders.push(withFault(order, fault));
      }
  // The helper dies inside a stroke, in many shapes.
  for (const [hLag, dLag] of [...calm, ...slow])
    for (const dead of [101, 108, 300, 600, 880, 896, 899])
      for (const what of [
        'plain',
        'lostup',
        'cancel',
        'rest-end',
        'short-tail',
        'hover',
        'blur',
        'taps-after',
      ] as const) {
        const first: Contact = { start: 100, end: 900, hLag, dLag };
        if (what === 'lostup') first.dLostUp = true;
        if (what === 'cancel') first.dCancelAt = 890;
        if (what === 'rest-end') first.rest = [700, 900];
        if (what === 'hover') first.hoverAfter = 300;
        const contacts: Contact[] = [first];
        if (what === 'taps-after') {
          for (let i = 0; i < 4; i++) {
            contacts.push({ start: 1000 + i * 100, end: 1000 + i * 100, hLag, dLag });
          }
        } else if (what === 'short-tail') {
          first.end = dead + 2;
          contacts.push({ start: dead + 100, end: dead + 300, hLag, dLag });
        } else {
          contacts.push({ start: 1300, end: 1500, hLag, dLag });
        }
        const order: Order = {
          name: `dies at=${dead} ${what} hLag=${hLag} dLag=${dLag}`,
          contacts,
          helperDeadFrom: dead,
        };
        if (what === 'blur') order.blurAt = [850];
        orders.push(order);
      }
  // The mouse's position disagrees with the helper's, or the pen rests until it lifts.
  for (const [hLag, dLag] of [...calm, ...slow])
    for (const dy of [0, 2, 4, 10])
      for (const rest of [undefined, [500, 900], [880, 900]] as ([number, number] | undefined)[])
        for (const fault of faults) {
          const first: Contact = { start: 100, end: 900, hLag, dLag, dyOff: dy };
          if (rest) first.rest = rest;
          orders.push(
            withFault(
              {
                name: `apart=${dy} rest=${rest} hLag=${hLag} dLag=${dLag}`,
                contacts: [first, { start: 1000, end: 1200, hLag, dLag, dyOff: dy }],
              },
              fault,
            ),
          );
        }

  // 11. Random orders. The first set has an exact clock in its healthy half; in the second the
  //     clock of the healthy half is off by up to 5 ms.
  orders.push(...randomOrders('R', 1000, 4000, 0), ...randomOrders('S', 500_000, 2000, 5));

  return orders;
}
