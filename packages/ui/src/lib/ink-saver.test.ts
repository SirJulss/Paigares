import type { InkRecord } from '@paigares/api';
import type { InkOp } from '@paigares/ink';
import { describe, expect, it } from 'vitest';
import { InkSaver, PenGate, RETRY_FIRST_MS, RETRY_MAX_MS, type SaverHost } from './ink-saver';

const record = (id: string): InkRecord => ({ id, stroke: new Uint8Array([1]) });
const add = (page: string, ...ids: string[]): InkOp => ({
  type: 'add',
  page,
  records: ids.map(record),
});

/** Lets every promise that is ready run. */
const tick = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

interface Sent {
  op: InkOp;
  /** Whether the pen was down when the core was called. */
  penDown: boolean;
  answer: () => void;
  fail: (error: unknown) => void;
}

/** A host whose core answers when the test says so, and which notes what happened when. */
function world() {
  const gate = new PenGate();
  const sent: Sent[] = [];
  const log: string[] = [];
  const waits: { ms: number; done: () => void }[] = [];
  const note = (what: string) => {
    log.push(gate.down ? `${what} (pen down)` : what);
  };
  const host: SaverHost = {
    send: (op) =>
      new Promise((resolve, reject) => {
        const id = op.type === 'add' ? (op.records[0]?.id ?? '') : op.type;
        sent.push({
          op,
          penDown: gate.down,
          answer: () => resolve(() => note(`follow ${id}`)),
          fail: reject,
        });
      }),
    retryable: (error) => error === 'later',
    failing: (failing) => note(failing ? 'failing' : 'works again'),
    refused: (op) => note(`refused ${op.type === 'add' ? op.records[0]?.id : op.type}`),
    wait: (ms) => new Promise((done) => waits.push({ ms, done })),
  };
  return { gate, host, sent, log, waits, saver: new InkSaver(gate, host) };
}

describe('PenGate', () => {
  it('lets code through at once while the pen is up', async () => {
    const gate = new PenGate();
    let through = false;
    void gate.up().then(() => (through = true));
    await Promise.resolve();
    expect(through).toBe(true);
  });

  it('holds code back until the pen lifts, in the order it came', async () => {
    const gate = new PenGate();
    gate.set(true);
    expect(gate.down).toBe(true);
    const order: number[] = [];
    void gate.up().then(() => order.push(1));
    void gate.up().then(() => order.push(2));
    await tick();
    expect(order).toEqual([]);
    gate.set(false);
    // Before the browser handles the next input: in the microtasks of the lift.
    await Promise.resolve();
    expect(order).toEqual([1, 2]);
  });
});

describe('InkSaver', () => {
  it('sends a stroke at the pen-up that made it and never while the pen is down', async () => {
    const { gate, sent, saver } = world();
    // The engine emits the operation at the end of the contact, before its `pen` up event.
    gate.set(true);
    saver.enqueue(add('p', 'a'));
    await tick();
    expect(sent).toHaveLength(0);
    gate.set(false);
    await Promise.resolve();
    await Promise.resolve();
    // Sent in the microtasks of the lift: no timer, no frame in between.
    expect(sent.map((s) => s.penDown)).toEqual([false]);
  });

  // Closing the window (#19): a stroke that waits for its fifth try would wait 8 s for it.
  it('hurry sends a waiting operation now and starts again with short pauses', async () => {
    const { sent, waits, saver } = world();
    saver.enqueue(add('p', 'a'));
    saver.enqueue(add('p', 'b'));
    for (let i = 0; i < 4; i++) {
      await tick();
      sent.at(-1)?.fail('later');
      await tick();
      if (i < 3) waits.at(-1)?.done();
    }
    expect(waits.map((w) => w.ms)).toEqual([500, 1000, 2000, 4000]);
    expect(sent).toHaveLength(4);

    // In the pause: the next try goes out at once, and there is only one of it.
    saver.hurry();
    await tick();
    expect(sent).toHaveLength(5);
    waits.at(-1)?.done();
    await tick();
    expect(sent).toHaveLength(5);

    // On its way: the try is not sent twice, and the pause after it is short.
    saver.hurry();
    sent.at(-1)?.fail('later');
    await tick();
    expect(sent).toHaveLength(5);
    expect(waits.at(-1)?.ms).toBe(RETRY_FIRST_MS);
    saver.hurry();
    await tick();
    sent.at(-1)?.answer();
    await tick();
    sent.at(-1)?.answer();
    await saver.settled();
    expect(sent.map((s) => (s.op.type === 'add' ? s.op.records[0]?.id : ''))).toEqual([
      ...Array(6).fill('a'),
      'b',
    ]);
    expect(saver.open).toBe(0);
  });

  it('sends one operation at a time, in order, each only with the pen up', async () => {
    const { gate, sent, log, saver } = world();
    saver.enqueue(add('p', 'a'));
    await tick();
    expect(sent).toHaveLength(1);
    // The next stroke starts before the core answered the first, and ends.
    gate.set(true);
    saver.enqueue(add('p', 'b'));
    sent[0]?.answer();
    await tick();
    // The answer arrived during the stroke: nothing follows from it, and nothing is sent.
    expect(log).toEqual([]);
    expect(sent).toHaveLength(1);
    gate.set(false);
    await tick();
    expect(log).toEqual(['follow a']);
    expect(sent.map((s) => (s.op.type === 'add' ? s.op.records[0]?.id : ''))).toEqual(['a', 'b']);
    expect(sent.every((s) => !s.penDown)).toBe(true);
    sent[1]?.answer();
    await saver.settled();
    expect(log).toEqual(['follow a', 'follow b']);
    expect(saver.open).toBe(0);
  });

  it('tries a failed save again with the same operation, after the pause and with the pen up', async () => {
    const { gate, sent, log, waits, saver } = world();
    const op = add('p', 'a');
    saver.enqueue(op);
    await tick();
    sent[0]?.fail('later');
    await tick();
    expect(log).toEqual(['failing']);
    expect(waits.map((w) => w.ms)).toEqual([RETRY_FIRST_MS]);

    // The pause ends while the pen is down again: the retry waits for the lift.
    gate.set(true);
    waits[0]?.done();
    await tick();
    expect(sent).toHaveLength(1);
    gate.set(false);
    await tick();
    expect(sent).toHaveLength(2);
    expect(sent[1]?.op).toBe(op);
    expect(sent[1]?.penDown).toBe(false);

    // It fails again: the pause doubles, and the person is told only once.
    sent[1]?.fail('later');
    await tick();
    expect(waits.map((w) => w.ms)).toEqual([RETRY_FIRST_MS, 2 * RETRY_FIRST_MS]);
    expect(log).toEqual(['failing']);
    waits[1]?.done();
    await tick();

    // The third try goes through while the pen is down: the news waits for the lift too.
    gate.set(true);
    sent[2]?.answer();
    await tick();
    expect(log).toEqual(['failing']);
    gate.set(false);
    await saver.settled();
    expect(log).toEqual(['failing', 'follow a', 'works again']);
  });

  it('never pauses longer than 10 s between two tries', async () => {
    const { sent, waits, saver } = world();
    saver.enqueue(add('p', 'a'));
    for (let i = 0; i < 8; i++) {
      await tick();
      sent[i]?.fail('later');
      await tick();
      waits[i]?.done();
    }
    expect(Math.max(...waits.map((w) => w.ms))).toBe(RETRY_MAX_MS);
    expect(waits.at(-1)?.ms).toBe(RETRY_MAX_MS);
  });

  it('hands a refused operation back and goes on with the next one', async () => {
    const { gate, sent, log, saver } = world();
    saver.enqueue(add('p', 'a'));
    saver.enqueue(add('p', 'b'));
    await tick();
    // Refused while the pen is down: the person hears of it at the lift.
    gate.set(true);
    sent[0]?.fail('never');
    await tick();
    expect(log).toEqual([]);
    expect(sent).toHaveLength(1);
    gate.set(false);
    await tick();
    expect(log).toEqual(['refused a']);
    expect(sent).toHaveLength(2);
    sent[1]?.answer();
    await saver.settled();
    expect(log).toEqual(['refused a', 'follow b']);
  });

  // Review finding ui-save-5 of 14 December 2026: the person was told once that saving fails;
  // with the notice closed, every further stroke queued unsaved with no sign, and after a
  // retried operation was refused at last the next outage was never announced.
  it('says again that saving fails for every operation taken while it does, with the pen up', async () => {
    const { gate, sent, log, saver } = world();
    saver.enqueue(add('p', 'a'));
    await tick();
    sent[0]?.fail('later');
    await tick();
    expect(log).toEqual(['failing']);
    // The person writes on: the operation of the next stroke comes before its `pen` up event.
    gate.set(true);
    saver.enqueue(add('p', 'b'));
    await tick();
    expect(log).toEqual(['failing']);
    gate.set(false);
    await tick();
    expect(log).toEqual(['failing', 'failing']);
    // Nothing of it is sent before the first one is saved.
    expect(sent).toHaveLength(1);
  });

  it('ends the notice when a retried operation is refused at last, and announces the next outage', async () => {
    const { sent, log, waits, saver } = world();
    saver.enqueue(add('p', 'a'));
    await tick();
    sent[0]?.fail('later');
    await tick();
    waits[0]?.done();
    await tick();
    sent[1]?.fail('never');
    await tick();
    expect(log).toEqual(['failing', 'works again', 'refused a']);
    // Saving fails again later: the person is told again.
    saver.enqueue(add('p', 'b'));
    await tick();
    sent[2]?.fail('later');
    await tick();
    expect(log).toEqual(['failing', 'works again', 'refused a', 'failing']);
  });

  it('goes on when what follows an answer fails: the stroke is saved', async () => {
    const gate = new PenGate();
    const calls: string[] = [];
    const saver = new InkSaver(gate, {
      send: async (op) => {
        calls.push(op.type === 'add' ? (op.records[0]?.id ?? '') : op.type);
        return () => {
          throw new Error('page.list failed');
        };
      },
      retryable: () => true,
      failing: () => calls.push('failing'),
      refused: () => calls.push('refused'),
    });
    saver.enqueue(add('p', 'a'));
    saver.enqueue(add('p', 'b'));
    await saver.settled();
    expect(calls).toEqual(['a', 'b']);
  });

  describe('turn (the place of an undo or redo in the queue)', () => {
    it('is ready at once when nothing is on its way', async () => {
      const { saver } = world();
      const turn = saver.turn();
      expect(await turn.ready).toBe(true);
      turn.done();
      await saver.settled();
    });

    it('comes after the strokes taken before it, and the strokes after it wait for its end', async () => {
      const { sent, saver } = world();
      saver.enqueue(add('p', 'a'));
      await tick();
      let ready: boolean | undefined;
      const turn = saver.turn();
      void turn.ready.then((saved) => (ready = saved));
      saver.enqueue(add('p', 'b'));
      await tick();
      // `a` is on its way: the turn waits, and so does `b` behind it.
      expect(ready).toBeUndefined();
      expect(sent).toHaveLength(1);
      sent[0]?.answer();
      await tick();
      expect(ready).toBe(true);
      // The undo is with the core now; `b` must not overtake it.
      expect(sent).toHaveLength(1);
      turn.done();
      await tick();
      expect(sent).toHaveLength(2);
      sent[1]?.answer();
      await saver.settled();
      expect(saver.open).toBe(0);
    });

    it('waits through the tries of a save that fails, however long they take', async () => {
      const { sent, waits, log, saver } = world();
      saver.enqueue(add('p', 'a'));
      await tick();
      let ready: boolean | undefined;
      const turn = saver.turn();
      void turn.ready.then((saved) => (ready = saved));
      for (let i = 0; i < 3; i++) {
        sent[i]?.fail('later');
        await tick();
        expect(ready).toBeUndefined();
        waits[i]?.done();
        await tick();
      }
      expect(log).toEqual(['failing']);
      expect(ready).toBeUndefined();
      sent[3]?.answer();
      await tick();
      expect(ready).toBe(true);
      expect(log).toEqual(['failing', 'follow a', 'works again']);
      turn.done();
    });

    it('says so when the core refused an operation taken before it, once', async () => {
      const { sent, log, saver } = world();
      saver.enqueue(add('p', 'a'));
      await tick();
      const turn = saver.turn();
      sent[0]?.fail('never');
      expect(await turn.ready).toBe(false);
      expect(log).toEqual(['refused a']);
      turn.done();
      // The refusal is history: the next turn is an ordinary one.
      const next = saver.turn();
      expect(await next.ready).toBe(true);
      next.done();
    });

    it('keeps two turns in the order they were taken', async () => {
      const { saver } = world();
      const order: string[] = [];
      const first = saver.turn();
      const second = saver.turn();
      void second.ready.then(() => order.push('second'));
      void first.ready.then(() => order.push('first'));
      await tick();
      expect(order).toEqual(['first']);
      first.done();
      await tick();
      expect(order).toEqual(['first', 'second']);
      second.done();
      await saver.settled();
    });
  });

  describe('watch', () => {
    it('names the strokes of operations the core has not answered when a load starts', async () => {
      const { sent, saver } = world();
      saver.enqueue(add('p', 'a'));
      await tick();
      sent[0]?.answer();
      await saver.settled();
      // `a` is answered: an `ink.page` call that starts now has it. `b` is on its way, `c`
      // waits behind it, `d` is on another page.
      saver.enqueue(add('p', 'b'));
      saver.enqueue(add('p', 'c'));
      saver.enqueue(add('q', 'd'));
      await tick();
      const watch = saver.watch('p');
      expect([...watch.keep].sort()).toEqual(['b', 'c']);

      // `b` is answered while the load runs: the answer may still be older, `b` stays named.
      sent[1]?.answer();
      await tick();
      expect([...watch.keep].sort()).toEqual(['b', 'c']);
      watch.close();
    });

    it('takes in what is written while the load runs, until it is closed', () => {
      const { saver } = world();
      const watch = saver.watch('p');
      expect(watch.keep.size).toBe(0);
      saver.enqueue(add('p', 'a'));
      saver.enqueue({
        type: 'erase',
        page: 'p',
        remove: ['x'],
        pieces: [record('x1')],
        parents: ['x'],
      });
      saver.enqueue({ type: 'move', from: 'q', to: 'p', ids: ['m'], matrix: [1, 0, 0, 1, 0, 0] });
      saver.enqueue(add('q', 'other'));
      expect([...watch.keep].sort()).toEqual(['a', 'm', 'x', 'x1']);
      watch.close();
      saver.enqueue(add('p', 'late'));
      expect(watch.keep.has('late')).toBe(false);
    });

    it('lets go of a refused operation: the next load shows what the core has', async () => {
      const { sent, saver } = world();
      saver.enqueue(add('p', 'a'));
      saver.enqueue(add('p', 'b'));
      await tick();
      sent[0]?.fail('never');
      await tick();
      // The reload after the refusal: `a` is the core's to decide, `b` is still on its way.
      expect([...saver.watch('p').keep]).toEqual(['b']);
    });
  });

  // #18: the lecture is opened again while the queue of the editor that closed still tries.
  describe('behind the queue of an editor that closed', () => {
    const names = (sent: Sent[]) =>
      sent.map((s) => (s.op.type === 'add' ? s.op.records[0]?.id : s.op.type));

    it('sends its operations after those of the older queue, through all of its tries', async () => {
      const { gate, host, sent, waits, saver } = world();
      saver.enqueue(add('p', 'a'));
      await tick();
      sent[0]?.fail('later');
      await tick();
      const next = new InkSaver(gate, { ...host, behind: saver });
      // The new editor erases the stroke that waits: the core does not know it yet.
      next.enqueue({ type: 'erase', page: 'p', remove: ['a'], pieces: [], parents: [] });
      await tick();
      expect(names(sent)).toEqual(['a']);
      expect([saver.open, next.open]).toEqual([1, 1]);
      waits[0]?.done();
      await tick();
      expect(names(sent)).toEqual(['a', 'a']);
      sent[1]?.answer();
      await tick();
      expect(names(sent)).toEqual(['a', 'a', 'erase']);
      sent[2]?.answer();
      await next.settled();
      expect(next.open).toBe(0);
    });

    it('names the strokes of the older queue as waiting until the core has answered them', async () => {
      const { gate, host, sent, saver } = world();
      saver.enqueue(add('p', 'a'));
      saver.enqueue(add('p', 'b'));
      saver.enqueue(add('q', 'c'));
      await tick();
      const next = new InkSaver(gate, { ...host, behind: saver });
      next.enqueue(add('p', 'd'));
      expect([...next.watch('p').keep].sort()).toEqual(['a', 'b', 'd']);
      // A third editor, and a fourth: the first one's strokes are named still.
      const third = new InkSaver(gate, { ...host, behind: next });
      expect([...third.waiting('p')].sort()).toEqual(['a', 'b', 'd']);
      expect([...third.waiting('q')]).toEqual(['c']);
      sent[0]?.answer();
      await tick();
      expect([...third.waiting('p')].sort()).toEqual(['b', 'd']);
    });

    it('says again that saving fails when the new editor writes on, through the queue that tries', async () => {
      const { gate, host, sent, log, waits, saver } = world();
      saver.enqueue(add('p', 'a'));
      await tick();
      sent[0]?.fail('later');
      await tick();
      const next = new InkSaver(gate, {
        ...host,
        failing: () => log.push('the new editor’s own notice'),
        behind: saver,
      });
      next.enqueue(add('p', 'b'));
      await tick();
      expect(log).toEqual(['failing', 'failing']);
      waits[0]?.done();
      await tick();
      sent[1]?.answer();
      await tick();
      // The queue that showed the notice takes it back.
      expect(log).toEqual(['failing', 'failing', 'follow a', 'works again']);
    });

    it('lets a step of the journal wait for both, and never for itself', async () => {
      const { gate, host, sent, saver } = world();
      saver.enqueue(add('p', 'a'));
      // A step from before the new editor opened, and one that passes both queues.
      const early = saver.turn();
      const next = new InkSaver(gate, { ...host, behind: saver });
      next.enqueue(add('p', 'b'));
      const turns = [saver.turn(), next.turn()];
      next.enqueue(add('p', 'c'));
      await tick();
      sent[0]?.answer();
      expect(await early.ready).toBe(true);
      expect(names(sent)).toEqual(['a']);
      early.done();
      await tick();
      expect(names(sent)).toEqual(['a', 'b']);
      sent[1]?.answer();
      expect(await Promise.all(turns.map((turn) => turn.ready))).toEqual([true, true]);
      expect(names(sent)).toEqual(['a', 'b']);
      for (const turn of turns) turn.done();
      await tick();
      expect(names(sent)).toEqual(['a', 'b', 'c']);
    });
  });
});
