// The DOM input source: Pointer Events with coalesced and predicted events, for pens, fingers
// and mice. It is the source on Windows and in browsers, and on Linux whenever the pen helper
// is off or reports no pen (the helper's source wraps this one for touch and the mouse).
//
// The source only translates events into batches (source.ts). What a contact does, palm
// rejection included, is decided by the InputController.
//
// Every contact gets an end. A browser may never send the `pointerup` of a contact
// (WebKitWebDriver's pen does not), and the pointer capture taken at `pointerdown` then stays
// on the canvas and keeps every later press away from the rest of the app. So a contact also
// ends, with `cancel` at its last position, when its capture is lost without a lift, when its
// own pointer goes down again, and when another pen or mouse goes down anywhere in the window.

import type { InputCaps } from '@paigares/api';
import {
  Buttons,
  SAMPLE_STRIDE,
  SampleField,
  type InputSink,
  type InputSource,
  type SampleBatch,
  type SampleKind,
  type SamplePhase,
} from './source';

/** Options of {@link createPointerSource}. */
export interface PointerSourceOptions {
  /**
   * Take pen samples from `pointerrawupdate` where the browser has it: they arrive at the
   * device's rate instead of once per frame. Predicted samples are not available then. Off by
   * default until the latency rig has compared both.
   */
  raw?: boolean;
  /** Ignore pens: the Linux pen helper delivers them. Touch and mouse still come from here. */
  noPen?: boolean;
}

const NO_CAPS: InputCaps = {
  pen: false,
  pressure: false,
  tilt: false,
  eraser: false,
  barrel: false,
  touch: false,
};

function kindOf(e: PointerEvent): SampleKind {
  if (e.pointerType === 'pen') {
    // Button 5 and bit 32 are the eraser end (Pointer Events, "Pen eraser").
    return (e.buttons & Buttons.eraser) !== 0 || e.button === 5 ? 'eraser' : 'pen';
  }
  return e.pointerType === 'touch' ? 'touch' : 'mouse';
}

function coalesced(e: PointerEvent): PointerEvent[] {
  const list = typeof e.getCoalescedEvents === 'function' ? e.getCoalescedEvents() : [];
  return list.length > 0 ? list : [e];
}

function predicted(e: PointerEvent): PointerEvent[] {
  return typeof e.getPredictedEvents === 'function' ? e.getPredictedEvents() : [];
}

/** A pointer that is down: its kind, and where and when it was last seen. */
interface Contact {
  kind: SampleKind;
  x: number;
  y: number;
  time: number;
}

class PointerSource implements InputSource {
  readonly kind = 'pointer' as const;
  caps: InputCaps = { ...NO_CAPS };
  readonly #options: PointerSourceOptions;

  constructor(options: PointerSourceOptions) {
    this.#options = options;
  }

  attach(target: HTMLElement, sink: InputSink): () => void {
    /** Pointers that went down on the target, with the kind they went down as. */
    const down = new Map<number, Contact>();
    const useRaw = this.#options.raw === true && 'onpointerrawupdate' in target;
    const noPen = this.#options.noPen === true;

    /** Remembers what the hardware can do; a capability that was seen once stays. */
    const learn = (seen: Partial<InputCaps>) => {
      let next: InputCaps | undefined;
      for (const key of Object.keys(seen) as (keyof InputCaps)[]) {
        if (seen[key] === true && !this.caps[key]) next = { ...(next ?? this.caps), [key]: true };
      }
      if (!next) return;
      this.caps = next;
      sink.caps?.(next);
    };

    const pack = (events: readonly PointerEvent[], kind: SampleKind) => {
      const pen = kind === 'pen' || kind === 'eraser';
      const out = new Float64Array(events.length * SAMPLE_STRIDE);
      let size = false;
      for (let i = 0; i < events.length; i++) {
        const e = events[i] as PointerEvent;
        const o = i * SAMPLE_STRIDE;
        out[o + SampleField.x] = e.clientX;
        out[o + SampleField.y] = e.clientY;
        out[o + SampleField.time] = e.timeStamp;
        if (pen) {
          // A pen without pressure reports 0.5 while it touches and 0 while it hovers.
          if (e.pressure !== 0 && e.pressure !== 0.5) learn({ pressure: true });
          if (e.tiltX !== 0 || e.tiltY !== 0) learn({ tilt: true });
        }
        out[o + SampleField.pressure] = pen && this.caps.pressure ? e.pressure : Number.NaN;
        out[o + SampleField.tiltX] = pen && this.caps.tilt ? e.tiltX : Number.NaN;
        out[o + SampleField.tiltY] = pen && this.caps.tilt ? e.tiltY : Number.NaN;
        // Devices without a contact size report 1 × 1.
        const real = e.width > 1 || e.height > 1;
        size ||= real;
        out[o + SampleField.width] = real ? e.width : Number.NaN;
        out[o + SampleField.height] = real ? e.height : Number.NaN;
      }
      return { samples: out, size };
    };

    const emit = (
      e: PointerEvent,
      kind: SampleKind,
      phase: SamplePhase,
      events: readonly PointerEvent[],
      ahead?: readonly PointerEvent[],
    ) => {
      const { samples, size } = pack(events, kind);
      const pen = kind === 'pen' || kind === 'eraser';
      const batch: SampleBatch = {
        pointerId: e.pointerId,
        kind,
        phase,
        buttons: e.buttons,
        pressure: pen && this.caps.pressure,
        tilt: pen && this.caps.tilt,
        contactSize: size,
        samples,
      };
      if (ahead && ahead.length > 0) batch.predicted = pack(ahead, kind).samples;
      sink.batch(batch);
    };

    const wanted = (e: PointerEvent) => !(noPen && e.pointerType === 'pen');

    /** Ends a contact that never lifted, where it was last seen, and gives its capture back. */
    const end = (id: number, contact: Contact) => {
      down.delete(id);
      try {
        target.releasePointerCapture(id);
      } catch {
        // Already released.
      }
      const samples = new Float64Array(SAMPLE_STRIDE).fill(Number.NaN);
      samples[SampleField.x] = contact.x;
      samples[SampleField.y] = contact.y;
      samples[SampleField.time] = contact.time;
      sink.batch({
        pointerId: id,
        kind: contact.kind,
        phase: 'cancel',
        buttons: 0,
        pressure: false,
        tilt: false,
        contactSize: false,
        samples,
      });
    };

    /** A press whose own pointer still had a contact open: its capture may have retargeted it. */
    let reopened: Event | undefined;

    // A pen or a mouse goes down, anywhere in the window: one that is still down here cannot
    // be, its lift was lost. Fingers end nothing: a palm lands next to a pen that writes.
    const onAnyDown = (e: PointerEvent) => {
      if (e.pointerType === 'touch' || down.size === 0) return;
      for (const [id, contact] of [...down]) {
        if (contact.kind === 'touch') continue;
        if (id === e.pointerId) reopened = e;
        end(id, contact);
      }
    };

    const inside = (e: PointerEvent) => {
      const box = target.getBoundingClientRect();
      return (
        e.clientX >= box.left &&
        e.clientX <= box.right &&
        e.clientY >= box.top &&
        e.clientY <= box.bottom
      );
    };

    const onDown = (e: PointerEvent) => {
      if (!wanted(e)) return;
      const kind = kindOf(e);
      // The mouse draws with the left button and erases with the right one.
      if (kind === 'mouse' && e.button !== 0 && e.button !== 2) return;
      const open = down.get(e.pointerId);
      if (open !== undefined) {
        reopened = e;
        end(e.pointerId, open);
      }
      if (reopened === e) {
        reopened = undefined;
        // The capture of the contact that never lifted may have brought this press here from
        // a button beside the canvas: that is no contact on the page. One layout read, on
        // this path only.
        if (!inside(e)) return;
      } else {
        reopened = undefined;
      }
      if (kind === 'touch') learn({ touch: true });
      else if (kind !== 'mouse') {
        learn({
          pen: true,
          eraser: kind === 'eraser',
          barrel: (e.buttons & Buttons.barrel) !== 0,
        });
      }
      down.set(e.pointerId, { kind, x: e.clientX, y: e.clientY, time: e.timeStamp });
      // Keep the contact when it leaves the canvas, and keep the browser from starting a
      // selection, a drag or compatibility mouse events.
      try {
        target.setPointerCapture(e.pointerId);
      } catch {
        // The pointer is already gone (synthetic events in tests).
      }
      e.preventDefault();
      emit(e, kind, 'down', [e]);
    };

    const onMove = (e: PointerEvent) => {
      if (!wanted(e)) return;
      const contact = down.get(e.pointerId);
      if (contact === undefined) return;
      contact.x = e.clientX;
      contact.y = e.clientY;
      contact.time = e.timeStamp;
      const kind = contact.kind;
      const pen = kind === 'pen' || kind === 'eraser';
      if (pen && useRaw) return;
      emit(e, kind, 'move', coalesced(e), pen ? predicted(e) : undefined);
    };

    const onRaw = (e: Event) => {
      const p = e as PointerEvent;
      const kind = down.get(p.pointerId)?.kind;
      if (kind !== 'pen' && kind !== 'eraser') return;
      emit(p, kind, 'move', coalesced(p));
    };

    const onUp = (e: PointerEvent) => {
      const contact = down.get(e.pointerId);
      if (contact === undefined) return;
      if (e.type === 'pointercancel') {
        // A cancelled contact need not report where it was: it ends at its last position.
        end(e.pointerId, contact);
        return;
      }
      down.delete(e.pointerId);
      emit(e, contact.kind, 'up', [e]);
    };

    // The capture went without a lift (after a lift the contact is gone from `down` already):
    // the rest of the contact goes to other elements, so it ends here.
    const onLostCapture = (e: PointerEvent) => {
      const contact = down.get(e.pointerId);
      if (contact !== undefined) end(e.pointerId, contact);
    };

    // A pen in range, anywhere over the window: palm rejection needs it also over the bars.
    const onHover = (e: PointerEvent) => {
      if (e.pointerType !== 'pen' || !wanted(e) || down.has(e.pointerId) || e.buttons !== 0) return;
      learn({ pen: true });
      emit(e, kindOf(e), 'hover', [e]);
    };

    // `pointerout` without a related target: the pen left range or the window.
    const onOut = (e: PointerEvent) => {
      if (e.pointerType !== 'pen' || !wanted(e) || e.relatedTarget !== null) return;
      if (down.has(e.pointerId)) return;
      emit(e, kindOf(e), 'leave', [e]);
    };

    // The barrel button is a right click to the browser; the right mouse button erases.
    const onMenu = (e: Event) => e.preventDefault();

    target.addEventListener('pointerdown', onDown);
    target.addEventListener('pointermove', onMove);
    target.addEventListener('pointerup', onUp);
    target.addEventListener('pointercancel', onUp);
    target.addEventListener('lostpointercapture', onLostCapture);
    target.addEventListener('contextmenu', onMenu);
    target.addEventListener('auxclick', onMenu);
    if (useRaw) target.addEventListener('pointerrawupdate', onRaw);
    const view = target.ownerDocument.defaultView;
    view?.addEventListener('pointermove', onHover, { capture: true, passive: true });
    view?.addEventListener('pointerout', onOut, { capture: true, passive: true });
    view?.addEventListener('pointerdown', onAnyDown, { capture: true, passive: true });

    return () => {
      target.removeEventListener('pointerdown', onDown);
      target.removeEventListener('pointermove', onMove);
      target.removeEventListener('pointerup', onUp);
      target.removeEventListener('pointercancel', onUp);
      target.removeEventListener('lostpointercapture', onLostCapture);
      target.removeEventListener('contextmenu', onMenu);
      target.removeEventListener('auxclick', onMenu);
      target.removeEventListener('pointerrawupdate', onRaw);
      view?.removeEventListener('pointermove', onHover, { capture: true });
      view?.removeEventListener('pointerout', onOut, { capture: true });
      view?.removeEventListener('pointerdown', onAnyDown, { capture: true });
      for (const id of down.keys()) {
        try {
          target.releasePointerCapture(id);
        } catch {
          // Already released.
        }
      }
      down.clear();
    };
  }
}

/** The DOM Pointer Events source. */
export function createPointerSource(options: PointerSourceOptions = {}): InputSource {
  return new PointerSource(options);
}
