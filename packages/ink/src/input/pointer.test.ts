import { describe, expect, it } from 'vitest';
import { createPointerSource } from './pointer';
import { Buttons, sampleAt, sampleCount, type SampleBatch } from './source';

/** The parts of a PointerEvent the source reads. */
interface Init {
  pointerId?: number;
  pointerType?: string;
  clientX?: number;
  clientY?: number;
  pressure?: number;
  tiltX?: number;
  tiltY?: number;
  width?: number;
  height?: number;
  buttons?: number;
  button?: number;
  relatedTarget?: unknown;
  coalesced?: FakePointerEvent[];
  predicted?: FakePointerEvent[];
}

class FakePointerEvent extends Event {
  readonly pointerId: number;
  readonly pointerType: string;
  readonly clientX: number;
  readonly clientY: number;
  readonly pressure: number;
  readonly tiltX: number;
  readonly tiltY: number;
  readonly width: number;
  readonly height: number;
  readonly buttons: number;
  readonly button: number;
  readonly relatedTarget: unknown;
  readonly #coalesced: FakePointerEvent[];
  readonly #predicted: FakePointerEvent[];

  constructor(type: string, init: Init = {}) {
    super(type, { bubbles: true, cancelable: true });
    this.pointerId = init.pointerId ?? 1;
    this.pointerType = init.pointerType ?? 'pen';
    this.clientX = init.clientX ?? 0;
    this.clientY = init.clientY ?? 0;
    this.pressure = init.pressure ?? 0;
    this.tiltX = init.tiltX ?? 0;
    this.tiltY = init.tiltY ?? 0;
    this.width = init.width ?? 1;
    this.height = init.height ?? 1;
    this.buttons = init.buttons ?? 0;
    this.button = init.button ?? 0;
    this.relatedTarget = init.relatedTarget ?? null;
    this.#coalesced = init.coalesced ?? [];
    this.#predicted = init.predicted ?? [];
  }

  getCoalescedEvents(): FakePointerEvent[] {
    return this.#coalesced;
  }

  getPredictedEvents(): FakePointerEvent[] {
    return this.#predicted;
  }
}

function setup(options?: Parameters<typeof createPointerSource>[0]) {
  const view = new EventTarget();
  const captured: number[] = [];
  const target = Object.assign(new EventTarget(), {
    ownerDocument: { defaultView: view },
    setPointerCapture: (id: number) => void captured.push(id),
    releasePointerCapture: (id: number) => void captured.splice(captured.indexOf(id), 1),
    // The page stack below a bar of 56 px.
    getBoundingClientRect: () => ({ left: 0, top: 56, right: 800, bottom: 600 }),
  });
  const batches: SampleBatch[] = [];
  const caps: string[] = [];
  const source = createPointerSource(options);
  const detach = source.attach(target as unknown as HTMLElement, {
    batch: (b) => batches.push(b),
    caps: (c) =>
      caps.push(
        Object.entries(c)
          .filter(([, on]) => on)
          .map(([name]) => name)
          .join(' '),
      ),
  });
  const fire = (type: string, init?: Init, on: EventTarget = target) => {
    const event = new FakePointerEvent(type, init);
    on.dispatchEvent(event);
    return event;
  };
  return { source, target, view, batches, caps, captured, fire, detach };
}

describe('pointer source', () => {
  it('turns a pen contact into down, move and up batches with every coalesced sample', () => {
    const { batches, fire, captured, caps } = setup();
    const down = fire('pointerdown', { clientX: 10, clientY: 20, pressure: 0.3, buttons: 1 });
    expect(down.defaultPrevented).toBe(true);
    expect(captured).toEqual([1]);
    const c = (x: number, pressure: number) =>
      new FakePointerEvent('pointermove', { clientX: x, clientY: 20, pressure, buttons: 1 });
    fire('pointermove', {
      clientX: 14,
      clientY: 20,
      pressure: 0.5,
      buttons: 1,
      coalesced: [c(11, 0.35), c(12, 0.4), c(14, 0.5)],
      predicted: [c(16, 0.5)],
    });
    fire('pointerup', { clientX: 14, clientY: 20 });

    expect(batches.map((b) => `${b.kind} ${b.phase} ${sampleCount(b)}`)).toEqual([
      'pen down 1',
      'pen move 3',
      'pen up 1',
    ]);
    const move = batches[1] as SampleBatch;
    expect(move.pressure).toBe(true);
    expect(move.contactSize).toBe(false);
    expect(sampleAt(move, 1)).toMatchObject({ x: 12, y: 20, pressure: 0.4 });
    expect(sampleAt(move, 1).width).toBeUndefined();
    expect(move.predicted?.length).toBe(8);
    expect(batches[0]?.buttons).toBe(Buttons.contact);
    expect(caps).toEqual(['pen', 'pen pressure']);
  });

  it('a pen that always reports 0.5 has no pressure', () => {
    const { batches, fire, source } = setup();
    fire('pointerdown', { pressure: 0.5, buttons: 1 });
    fire('pointermove', { pressure: 0.5, buttons: 1 });
    expect(batches.every((b) => !b.pressure)).toBe(true);
    expect(sampleAt(batches[1] as SampleBatch, 0).pressure).toBeUndefined();
    expect(source.caps.pressure).toBe(false);
  });

  it('reports the eraser end and the barrel button', () => {
    const { batches, fire, source } = setup();
    fire('pointerdown', { pointerId: 2, button: 5, buttons: Buttons.eraser, pressure: 0.2 });
    fire('pointerup', { pointerId: 2 });
    fire('pointerdown', { pointerId: 3, button: 2, buttons: Buttons.barrel, pressure: 0.2 });
    expect(batches.map((b) => `${b.kind} ${b.phase} ${b.buttons}`)).toEqual([
      'eraser down 32',
      'eraser up 0',
      'pen down 2',
    ]);
    expect(source.caps).toMatchObject({ pen: true, eraser: true, barrel: true });
  });

  it('reports a hovering pen anywhere over the window, and its leaving', () => {
    const { batches, fire, view, target } = setup();
    fire('pointermove', { clientX: 5, clientY: 6 }, view);
    // Moving from one element to another is not leaving.
    fire('pointerout', { relatedTarget: target }, view);
    fire('pointerout', {}, view);
    expect(batches.map((b) => `${b.kind} ${b.phase}`)).toEqual(['pen hover', 'pen leave']);
    // A hovering mouse is nothing.
    fire('pointermove', { pointerType: 'mouse' }, view);
    expect(batches).toHaveLength(2);
  });

  it('gives touches their contact size', () => {
    const { batches, fire, source } = setup();
    fire('pointerdown', { pointerType: 'touch', pointerId: 7, width: 40, height: 30, buttons: 1 });
    fire('pointercancel', { pointerType: 'touch', pointerId: 7 });
    expect(batches[0]).toMatchObject({ kind: 'touch', phase: 'down', contactSize: true });
    expect(sampleAt(batches[0] as SampleBatch, 0)).toMatchObject({ width: 40, height: 30 });
    expect(batches[0]?.pressure).toBe(false);
    expect(batches[1]).toMatchObject({ phase: 'cancel', contactSize: false });
    expect(source.caps.touch).toBe(true);
  });

  it('takes the left and right mouse buttons and nothing else', () => {
    const { batches, fire } = setup();
    fire('pointerdown', { pointerType: 'mouse', button: 1, buttons: 4 });
    fire('pointermove', { pointerType: 'mouse', buttons: 4 });
    fire('pointerup', { pointerType: 'mouse', button: 1 });
    expect(batches).toEqual([]);
    fire('pointerdown', { pointerType: 'mouse', button: 2, buttons: 2 });
    expect(batches.map((b) => `${b.kind} ${b.phase} ${b.buttons}`)).toEqual(['mouse down 2']);
  });

  it('keeps the browser menu away and ignores moves of pointers that are not down', () => {
    const { batches, fire, target } = setup();
    const menu = new Event('contextmenu', { cancelable: true });
    target.dispatchEvent(menu);
    expect(menu.defaultPrevented).toBe(true);
    fire('pointermove', { pointerType: 'touch', pointerId: 9, buttons: 1 });
    fire('pointerup', { pointerType: 'touch', pointerId: 9 });
    expect(batches).toEqual([]);
  });

  const seen = (batches: SampleBatch[]) =>
    batches.map((b) => {
      const at = sampleAt(b, sampleCount(b) - 1);
      return `${b.kind} ${b.phase} ${at.x},${at.y}`;
    });

  it('a pointer that goes down again without having lifted ends its earlier contact first', () => {
    // WebKitWebDriver's pen: a `pointerdown` and its moves, but no `pointerup`.
    const { batches, fire, captured } = setup();
    fire('pointerdown', { pointerType: 'mouse', clientX: 10, clientY: 100, buttons: 1 });
    fire('pointermove', { pointerType: 'mouse', clientX: 30, clientY: 140, buttons: 1 });
    fire('pointerdown', { pointerType: 'mouse', clientX: 50, clientY: 160, buttons: 1 });
    expect(seen(batches)).toEqual([
      'mouse down 10,100',
      'mouse move 30,140',
      // The contact that never lifted ends where it was last seen.
      'mouse cancel 30,140',
      'mouse down 50,160',
    ]);
    expect(batches[2]?.buttons).toBe(0);
    expect(captured).toEqual([1]);
    fire('pointerup', { pointerType: 'mouse', clientX: 50, clientY: 160 });
    expect(seen(batches).at(-1)).toBe('mouse up 50,160');
  });

  it('a press of another pen or mouse anywhere in the window ends a contact that never lifted', () => {
    const { batches, fire, view, captured } = setup();
    fire('pointerdown', { pointerId: 2, clientX: 10, clientY: 100, buttons: 1, pressure: 0.3 });
    fire('pointermove', { pointerId: 2, clientX: 30, clientY: 140, buttons: 1, pressure: 0.3 });
    // A palm or a finger next to the pen ends nothing.
    fire('pointerdown', { pointerType: 'touch', pointerId: 5, clientX: 300, clientY: 20 }, view);
    expect(batches).toHaveLength(2);
    // A click on a button of the bar: the pen cannot still be down.
    fire('pointerdown', { pointerType: 'mouse', pointerId: 1, clientX: 300, clientY: 20 }, view);
    expect(seen(batches)).toEqual(['pen down 10,100', 'pen move 30,140', 'pen cancel 30,140']);
    expect(captured).toEqual([]);
    // Whatever the old contact still sends is nothing.
    fire('pointermove', { pointerId: 2, clientX: 60, clientY: 140, buttons: 1, pressure: 0.3 });
    fire('pointerup', { pointerId: 2, clientX: 60, clientY: 140 });
    expect(batches).toHaveLength(3);
  });

  it('a press the capture of a contact that never lifted brought here from the bar is no contact', () => {
    const { batches, fire, target, view, captured } = setup();
    fire('pointerdown', { pointerType: 'mouse', clientX: 10, clientY: 100, buttons: 1 });
    // The same pointer presses a button above the page stack; its capture retargets the event.
    const press = new FakePointerEvent('pointerdown', {
      pointerType: 'mouse',
      clientX: 300,
      clientY: 20,
      buttons: 1,
    });
    // The window's capture phase sees it first, then the element that holds the capture.
    view.dispatchEvent(press);
    target.dispatchEvent(press);
    expect(seen(batches)).toEqual(['mouse down 10,100', 'mouse cancel 10,100']);
    expect(press.defaultPrevented).toBe(false);
    expect(captured).toEqual([]);
    // The next press on the page writes.
    fire('pointerdown', { pointerType: 'mouse', clientX: 40, clientY: 200, buttons: 1 });
    expect(seen(batches).at(-1)).toBe('mouse down 40,200');
  });

  it('a cancelled contact ends where it was last seen, whatever the event says', () => {
    const { batches, fire } = setup();
    fire('pointerdown', { pointerId: 2, clientX: 10, clientY: 100, buttons: 1, pressure: 0.3 });
    fire('pointermove', { pointerId: 2, clientX: 30, clientY: 140, buttons: 1, pressure: 0.3 });
    // Browsers report a `pointercancel` at 0, 0.
    fire('pointercancel', { pointerId: 2, clientX: 0, clientY: 0 });
    expect(seen(batches)).toEqual(['pen down 10,100', 'pen move 30,140', 'pen cancel 30,140']);
    fire('pointermove', { pointerId: 2, clientX: 60, clientY: 140, buttons: 1, pressure: 0.3 });
    expect(batches).toHaveLength(3);
  });

  it('a lost pointer capture without a lift ends the contact', () => {
    const { batches, fire } = setup();
    fire('pointerdown', { pointerId: 2, clientX: 10, clientY: 100, buttons: 1, pressure: 0.3 });
    fire('pointermove', { pointerId: 2, clientX: 30, clientY: 140, buttons: 1, pressure: 0.3 });
    fire('lostpointercapture', { pointerId: 2 });
    expect(seen(batches)).toEqual(['pen down 10,100', 'pen move 30,140', 'pen cancel 30,140']);
    // After a lift it is the capture's ordinary end.
    fire('pointerdown', { pointerId: 2, clientX: 10, clientY: 100, buttons: 1, pressure: 0.3 });
    fire('pointerup', { pointerId: 2, clientX: 12, clientY: 100 });
    fire('lostpointercapture', { pointerId: 2 });
    expect(seen(batches).slice(3)).toEqual(['pen down 10,100', 'pen up 12,100']);
  });

  it('leaves pens to the helper when told so', () => {
    const { batches, fire, view } = setup({ noPen: true });
    fire('pointerdown', { buttons: 1, pressure: 0.3 });
    fire('pointermove', {}, view);
    fire('pointerdown', { pointerType: 'touch', pointerId: 4, buttons: 1 });
    expect(batches.map((b) => b.kind)).toEqual(['touch']);
  });

  it('stops delivering after detach and releases its captures', () => {
    const { batches, fire, detach, captured } = setup();
    fire('pointerdown', { buttons: 1, pressure: 0.3 });
    expect(captured).toEqual([1]);
    detach();
    expect(captured).toEqual([]);
    fire('pointermove', { buttons: 1, pressure: 0.3 });
    fire('pointerup');
    expect(batches).toHaveLength(1);
  });
});
