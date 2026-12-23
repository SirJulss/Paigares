import { describe, expect, it } from 'vitest';
import { InkSaver, PenGate } from './ink-saver';
import { leaveInk, leftInk, type LeftInk } from './left-ink';

const tick = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

/** A queue with one stroke on its way; `answer` saves it. */
function queue(id: string, behind?: InkSaver) {
  let answer = () => {};
  const saver = new InkSaver(new PenGate(), {
    behind,
    send: () => new Promise((resolve) => (answer = () => resolve(() => {}))),
    retryable: () => true,
    failing: () => {},
    refused: () => {},
  });
  const stroke = { id, stroke: new Uint8Array([1]) };
  saver.enqueue({ type: 'add', page: 'p', records: [stroke] });
  const left: LeftInk = { saver, ink: new Map([['p', [stroke]]]), extraPage: undefined };
  return { saver, left, answer: () => answer() };
}

describe('what an editor leaves behind', () => {
  it('is there for the next editor of that lecture until the queue is empty', async () => {
    const a = queue('a');
    leaveInk('lecture 1', a.left);
    await tick();
    expect(leftInk('lecture 1')).toBe(a.left);
    expect(leftInk('lecture 2')).toBeUndefined();
    a.answer();
    await tick();
    expect(leftInk('lecture 1')).toBeUndefined();
  });

  it('is replaced by what the next editor leaves, which waits for both queues', async () => {
    const a = queue('a');
    leaveInk('lecture 1', a.left);
    const b = queue('b', a.saver);
    leaveInk('lecture 1', b.left);
    await tick();
    a.answer();
    await tick();
    expect(leftInk('lecture 1')).toBe(b.left);
    b.answer();
    await tick();
    expect(leftInk('lecture 1')).toBeUndefined();
  });

  it('is gone at once when nothing waits', async () => {
    const a = queue('a');
    a.answer();
    await tick();
    a.answer();
    await a.saver.settled();
    leaveInk('lecture 1', a.left);
    await tick();
    expect(leftInk('lecture 1')).toBeUndefined();
  });
});
