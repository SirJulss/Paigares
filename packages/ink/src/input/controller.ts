// The input state machine: decides what every contact does. It takes the batches of an
// InputSource and calls back with strokes, navigation and tap gestures. It owns the palm
// rejection of the plan ("Was die App kann › Schreiben › Handfläche"):
//
// 1. After the first pen contact fingers never draw; they scroll and zoom.
// 2. While the pen touches the screen and for 500 ms after, every touch is dropped. The
//    exception is a touch of the free hand more than 60 mm from the tip. While the pen only
//    hovers (and for 500 ms after it left), a touch is dropped where the writing hand rests:
//    beside and below the tip. Two fingers that spread or close there by 8 mm are no palm, and
//    fingers that move the page together go on until the pen touches it. Contacts over 35 px
//    never count.
// 3. Without a pen one finger writes and two scroll.
//    A group of touches with such a contact in it is a palm and no tap, and so is one that
//    another touch joins after one has lifted: a hand that settles does both, two fingers
//    that tap do neither.
// 4. If the screen rotates during a stroke, the stroke ends before the rotation
//    ({@link InputController.endStroke}; the engine listens for the rotation).
//
// Ink is never thrown away because a contact ended in an unusual way. A pen or mouse contact the
// system takes away (`cancel`), one that is still open when the next pen or mouse contact starts
// (its lift was lost) and one the engine pauses (the window lost the focus or was hidden,
// {@link InputController.pauseStroke}) all end their stroke where it was and keep it. A finger's stroke is dropped: when the system cancels
// the touch, when a second finger turns writing into scrolling, and when the pen arrives. So is
// the dot of a mouse contact that turns out to be the pen's own emulated mouse.
//
// The machine has no DOM and no clock of its own: "now" is the time of the sample it is given,
// so it can be tested with plain data.

import { Buttons, SAMPLE_STRIDE, SampleField, type SampleBatch, type SampleKind } from './source';
import type { Pinch } from '../page-move';
import { mmToPx } from '../units';

/** Touches are dropped for this long after the pen left range, in ms. */
export const PALM_QUIET_MS = 500;
/** A touch further than this from the pen tip may be the free hand, in CSS px (60 mm). */
export const FREE_HAND_PX = mmToPx(60);
/**
 * How far the writing hand reaches past the tip of a hovering pen, in CSS px: towards the free
 * hand (25 mm), and above the tip for a right-hander (15 mm). A left-hander's hand may lie above
 * the line it writes.
 */
export const PALM_BESIDE_PX = mmToPx(25);
export const PALM_ABOVE_PX = mmToPx(15);
/** Two fingers next to a hovering pen are a pinch once their distance changed by this (8 mm). */
export const PINCH_NEAR_PX = mmToPx(8);
/** A touch under the writing hand rests while it has moved by less than this (5 mm). */
const PINCH_REST_PX = mmToPx(5);
/** A press on a button shorter than this is a tap and no resting hand, in ms. */
export const PRESS_MS = 500;
/** How long after a touch the mouse events that WebKitGTK makes of it may come, in ms. */
const ECHO_MS = 300;
/** How far from the touch they may lie, in CSS px. */
const ECHO_PX = 12;
/** How long a touch that never reported its lift may hold back such mouse events, in ms. */
const HELD_MS = 10_000;
/** A contact wider or taller than this never counts, in CSS px. */
export const MAX_CONTACT_PX = 35;
/** A tap lasts less than this, in ms, and moves less than {@link TAP_SLOP_PX}. */
export const TAP_MS = 250;
export const TAP_SLOP_PX = 10;
/** Two fingers zoom once their distance changed by this share; until then they only scroll. */
export const PINCH_SLOP = 0.08;
/**
 * A mouse contact that began less than this many ms before a pen contact is that pen's own
 * emulated mouse (WebKitGTK reports the pen as a mouse, and the pen helper's first message may
 * arrive after it): the pen takes over and the mouse's stroke is dropped.
 */
export const PEN_MOUSE_MS = 150;

/** What a contact does. `draw` uses the active tool; `erase` is the eraser end or barrel button. */
export type StrokeRole = 'draw' | 'erase';

/** The settings the machine follows; change them with {@link InputController.configure}. */
export interface InputConfig {
  /** `on`: a finger writes even after a pen was seen ("Mit dem Finger schreiben"). */
  fingerMode: 'auto' | 'on';
  /** A pen has touched or hovered on this device before. */
  penSeen: boolean;
  /** The writing hand; the free hand is the other one. */
  handedness: 'right' | 'left';
  /** Two-finger tap undoes, three-finger tap redoes. */
  twoFingerUndo: boolean;
  /** The pen's eraser end and its barrel button erase. */
  barrelErase: boolean;
}

/** What the machine asks its owner to do. All positions are CSS px relative to the viewport. */
export interface InputActions {
  /** A contact starts a stroke; `batch` is its `down` batch. */
  strokeStart(kind: SampleKind, role: StrokeRole, batch: SampleBatch): void;
  /** More samples of the stroke. */
  strokeMove(batch: SampleBatch): void;
  /**
   * The stroke ends and is kept. `batch` is the `up` batch of a contact that lifted; without
   * it the contact ended some other way and the stroke ends at its last sample.
   */
  strokeEnd(batch?: SampleBatch): void;
  /** The stroke is dropped: a finger's, when it turns out not to be writing. */
  strokeCancel(): void;
  /** Fingers moved the page by (dx, dy) at `time`. `pinch` comes with two fingers. */
  pan(dx: number, dy: number, time: number, pinch?: Pinch): void;
  /**
   * Fingers scaled the page by `factor` around (x, y), relative to the step before. Two
   * fingers report one at a time, so the factors of a plain two-finger scroll wobble around 1.
   */
  zoom(factor: number, x: number, y: number, time: number): void;
  /** A finger that may move the page came down: a page that rolls on by itself stands still. */
  navHold?(): void;
  /**
   * One or two fingers move the page from here on: the reference for the steps that follow.
   * `from` is what they have travelled since they came down, which does not move the page;
   * without it, fingers that were already moving it go on with one more or less.
   */
  navStart?(from?: { dx: number; dy: number }): void;
  /**
   * After a {@link navHold}: the last finger lifted at `time`. Without it the finger turned out
   * to be a palm, or the system took it away.
   */
  navEnd?(time?: number): void;
  /** A tap with two or three fingers. */
  tap(fingers: 2 | 3): void;
  /** The first pen contact or hover on this device. */
  penSeen(): void;
  /** The pen hovers at (x, y), or left (`undefined`); for the eraser's outline. */
  hover?(at: { x: number; y: number; eraser: boolean } | undefined): void;
}

interface Touch {
  id: number;
  x: number;
  y: number;
  /** Where it landed. */
  x0: number;
  y0: number;
  /** Dropped: a palm, too large, or landed next to the pen. */
  rejected: boolean;
  /** Dropped only because a hovering pen is close: with a second one it may still pinch. */
  maybe: boolean;
}

function last(batch: SampleBatch, field: number): number {
  return batch.samples[batch.samples.length - SAMPLE_STRIDE + field] ?? Number.NaN;
}

function first(batch: SampleBatch, field: number): number {
  return batch.samples[field] ?? Number.NaN;
}

/** The largest contact width or height in a batch, or 0 when the source reports no size. */
function contactSize(batch: SampleBatch): number {
  if (!batch.contactSize) return 0;
  let max = 0;
  const s = batch.samples;
  for (let o = 0; o < s.length; o += SAMPLE_STRIDE) {
    const w = s[o + SampleField.width] ?? 0;
    const h = s[o + SampleField.height] ?? 0;
    if (w > max) max = w;
    if (h > max) max = h;
  }
  return max;
}

/** See the top of this file. */
export class InputController {
  #cfg: InputConfig;
  readonly #act: InputActions;

  // The pen.
  #penInRange = false;
  #penDown = false;
  #penX = 0;
  #penY = 0;
  /** Time of the last pen sample or of its leaving; touches are dropped until 500 ms later. */
  #penTime = Number.NEGATIVE_INFINITY;
  /** When the pen last touched the screen. */
  #inkTime = Number.NEGATIVE_INFINITY;
  /** Whether this source reports a hovering pen; without hover the pen leaves range at `up`. */
  #hoverSeen = false;
  #penSeenTold = false;

  // The stroke in progress.
  #stroke: { pointerId: number; kind: SampleKind; role: StrokeRole; time: number } | undefined;
  /** A pointer whose stroke was ended early (rotation); its remaining samples are ignored. */
  #ended: number | undefined;
  /**
   * A pen or mouse contact whose stroke was paused ({@link pauseStroke}). If the contact sends
   * more samples it is alive, and they start a new stroke of the same kind.
   */
  #paused: { pointerId: number; role: StrokeRole } | undefined;

  // Fingers.
  readonly #touches = new Map<number, Touch>();
  /** Start of the current group of accepted touches; a tap is judged when the last one lifts. */
  #sessionStart = 0;
  #sessionMax = 0;
  /** This group is no tap: a finger moved, or it is a palm that settles. */
  #sessionMoved = false;
  /** One of the group has lifted. */
  #sessionLifted = false;
  /** Navigation started: the slop is exceeded or the tap time is over. */
  #navigating = false;
  /** The page was told that a finger is on it ({@link InputActions.navHold}). */
  #holding = false;
  /** Centre and spread of the navigating fingers at the last step. */
  #navX = 0;
  #navY = 0;
  #navSpread = 0;
  #navCount = 0;
  /** Fingers that have reported since the last navigation step. */
  readonly #fresh = new Set<number>();
  /** The finger that moves alone while the other one rests. */
  #solo: number | undefined;
  /** The spread when two fingers started to navigate; a pinch begins once it changed by 8 %. */
  #pinchBase = 0;
  /** The distance of the two fingers when they came down, or when one joined. */
  #landSpread = 0;
  #pinching = false;

  constructor(config: InputConfig, actions: InputActions) {
    this.#cfg = { ...config };
    this.#act = actions;
    this.#penSeenTold = config.penSeen;
  }

  /** Changes settings. Takes effect with the next contact. */
  configure(config: Partial<InputConfig>): void {
    this.#cfg = { ...this.#cfg, ...config };
    if (this.#cfg.penSeen) this.#penSeenTold = true;
  }

  get config(): Readonly<InputConfig> {
    return this.#cfg;
  }

  /** Whether a pen, finger or mouse is drawing or erasing right now. */
  get strokeActive(): boolean {
    return this.#stroke !== undefined;
  }

  /** Whether the pen touches the screen. */
  get penDown(): boolean {
    return this.#penDown;
  }

  /** Whether the pen is in range at `time` or left less than 500 ms ago. */
  penNear(time: number): boolean {
    return this.#penInRange || time - this.#penTime < PALM_QUIET_MS;
  }

  /** Whether the pen has said nothing for 500 ms at `time`, wherever it is. */
  penSilent(time: number): boolean {
    return time - this.#penTime >= PALM_QUIET_MS;
  }

  /** Whether the pen touches the screen or did less than 500 ms before `time`. */
  #writes(time: number): boolean {
    return this.#penDown || time - this.#inkTime < PALM_QUIET_MS;
  }

  /**
   * Whether a touch at (x, y) at `time` is dropped by rule 2. The app uses the same test for
   * touches outside the canvas ({@link guardTouches}).
   */
  touchBlocked(x: number, y: number, time: number): boolean {
    if (!this.penNear(time)) return false;
    return this.#writes(time) ? !this.#freeHand(x, y) : this.#underHand(x, y);
  }

  /**
   * Whether a touch that lasted from `from` to `to` is a tap on a button although the pen
   * hovers over it: short, and the pen was not writing. A resting hand stays longer.
   */
  isPress(from: number, to: number): boolean {
    return to - from < PRESS_MS && !this.#writes(from) && !this.#writes(to);
  }

  /** Where the writing hand can rest while the pen hovers. */
  #underHand(x: number, y: number): boolean {
    const right = this.#cfg.handedness === 'right';
    const beside = right ? this.#penX - x : x - this.#penX;
    if (beside > PALM_BESIDE_PX) return false;
    return !right || this.#penY - y <= PALM_ABOVE_PX;
  }

  #freeHand(x: number, y: number): boolean {
    const far = Math.hypot(x - this.#penX, y - this.#penY) > FREE_HAND_PX;
    const freeSide = this.#cfg.handedness === 'right' ? x < this.#penX : x > this.#penX;
    return far && freeSide;
  }

  #fingersWrite(): boolean {
    return this.#cfg.fingerMode === 'on' || !this.#cfg.penSeen;
  }

  /** Feeds a batch from the input source. */
  batch(batch: SampleBatch): void {
    if (batch.samples.length < SAMPLE_STRIDE) return;
    switch (batch.kind) {
      case 'pen':
      case 'eraser':
        this.#pen(batch);
        break;
      case 'touch':
        this.#touch(batch);
        break;
      case 'mouse':
        this.#mouse(batch);
        break;
    }
  }

  /**
   * Ends the stroke in progress now and keeps it (rule 4: the screen rotates). The rest of
   * that contact is ignored.
   */
  endStroke(): void {
    if (!this.#stroke) return;
    this.#ended = this.#stroke.pointerId;
    this.#keepOpenStroke();
  }

  /**
   * Ends the stroke in progress now and keeps it, because its contact may never report its end:
   * the window lost the focus or was hidden. The pen counts as lifted from here on. A pen or
   * mouse contact that is alive after all writes on in a new stroke with its next samples, so
   * nothing the person writes is left out; the rest of a finger's contact is ignored.
   */
  pauseStroke(): void {
    const open = this.#stroke;
    if (!open) return;
    if (open.kind === 'touch') this.#ended = open.pointerId;
    else this.#paused = { pointerId: open.pointerId, role: open.role };
    this.#keepOpenStroke();
  }

  /** Whether a `move` batch comes from a paused contact, which then writes again. */
  #resumes(batch: SampleBatch): StrokeRole | undefined {
    const paused = this.#paused;
    if (!paused || paused.pointerId !== batch.pointerId || this.#stroke) return undefined;
    this.#paused = undefined;
    return paused.role;
  }

  /** Ends the stroke in progress where it is and keeps it. */
  #keepOpenStroke(): void {
    const open = this.#stroke;
    if (!open) return;
    this.#stroke = undefined;
    if (open.kind === 'pen') {
      this.#penDown = false;
      // A pen without hover is in range only while it touches. If it is in fact still down,
      // its next sample says so.
      if (!this.#hoverSeen) this.#penInRange = false;
    }
    this.#act.strokeEnd();
  }

  /**
   * A pen or mouse goes down at `time` while another contact still draws. A writing finger
   * gives way and its stroke is dropped, and so is a mouse contact that has only just begun
   * when the pen arrives ({@link PEN_MOUSE_MS}). Any other pen or mouse contact that is still
   * open never reported its end (WebKitWebDriver's pen sends no `pointerup`): its stroke is
   * kept, and whatever that contact still sends is no stroke.
   */
  #closeOpenStroke(next: SampleKind, time: number): void {
    const open = this.#stroke;
    if (!open) return;
    const ownMouse = open.kind === 'mouse' && next !== 'mouse' && time - open.time < PEN_MOUSE_MS;
    if (open.kind === 'touch' || ownMouse) {
      this.#stroke = undefined;
      this.#act.strokeCancel();
    } else {
      this.#keepOpenStroke();
    }
  }

  // ----- pen -----

  #pen(batch: SampleBatch): void {
    const time = last(batch, SampleField.time);
    if (batch.phase === 'leave') {
      this.#penInRange = false;
      this.#penTime = time;
      this.#act.hover?.(undefined);
      return;
    }
    this.#penX = last(batch, SampleField.x);
    this.#penY = last(batch, SampleField.y);
    this.#penTime = time;
    this.#penInRange = true;
    if (!this.#cfg.penSeen) this.#cfg = { ...this.#cfg, penSeen: true };
    const writes = batch.phase !== 'hover';
    if (writes) this.#inkTime = time;
    this.#dropTouchesNearPen(writes);

    const eraserEnd = batch.kind === 'eraser' || (batch.buttons & Buttons.eraser) !== 0;
    switch (batch.phase) {
      case 'hover':
        this.#hoverSeen = true;
        this.#tellPenSeen();
        this.#act.hover?.({ x: this.#penX, y: this.#penY, eraser: eraserEnd });
        break;
      case 'down': {
        if (this.#ended === batch.pointerId) this.#ended = undefined;
        this.#paused = undefined;
        this.#closeOpenStroke('pen', time);
        const barrel = (batch.buttons & Buttons.barrel) !== 0;
        const role = this.#cfg.barrelErase && (eraserEnd || barrel) ? 'erase' : 'draw';
        this.#penDown = true;
        this.#stroke = { pointerId: batch.pointerId, kind: 'pen', role, time };
        this.#act.strokeStart('pen', role, batch);
        break;
      }
      case 'move': {
        if (this.#isStroke(batch)) {
          this.#act.strokeMove(batch);
          break;
        }
        const role = this.#resumes(batch);
        if (role === undefined) break;
        this.#penDown = true;
        this.#stroke = { pointerId: batch.pointerId, kind: 'pen', role, time };
        this.#act.strokeStart('pen', role, { ...batch, phase: 'down' });
        break;
      }
      case 'up':
        if (this.#otherPenWrites(batch)) break;
        this.#penDown = false;
        if (!this.#hoverSeen) this.#penInRange = false;
        if (this.#ended === batch.pointerId) this.#ended = undefined;
        if (this.#paused?.pointerId === batch.pointerId) this.#paused = undefined;
        if (this.#isStroke(batch)) {
          this.#stroke = undefined;
          this.#act.strokeEnd(batch);
        }
        // The first stroke is over: now the app may store that this device has a pen.
        this.#tellPenSeen();
        break;
      case 'cancel':
        if (this.#otherPenWrites(batch)) break;
        this.#penDown = false;
        if (!this.#hoverSeen) this.#penInRange = false;
        if (this.#ended === batch.pointerId) this.#ended = undefined;
        if (this.#paused?.pointerId === batch.pointerId) this.#paused = undefined;
        // The system took the contact away. The stroke stays, up to the last sample before:
        // a cancelled contact often reports no position of its own.
        if (this.#isStroke(batch)) this.#keepOpenStroke();
        break;
    }
  }

  #tellPenSeen(): void {
    if (this.#penSeenTold) return;
    this.#penSeenTold = true;
    this.#act.penSeen();
  }

  #isStroke(batch: SampleBatch): boolean {
    return this.#stroke?.pointerId === batch.pointerId && this.#stroke.kind !== 'touch';
  }

  /**
   * Whether a pen batch is the late end of a contact that was closed for the pen contact that
   * writes now: it must not lift that one.
   */
  #otherPenWrites(batch: SampleBatch): boolean {
    return this.#stroke?.kind === 'pen' && this.#stroke.pointerId !== batch.pointerId;
  }

  /**
   * The pen is here: fingers on the screen are a palm unless they are the free hand. Two that
   * move the page go on while the pen only hovers.
   */
  #dropTouchesNearPen(writes: boolean): void {
    let changed = false;
    const moving = !writes && this.#navigating && this.#accepted().length === 2;
    for (const t of this.#touches.values()) {
      if (writes) t.maybe = false;
      if (t.rejected || moving) continue;
      if (writes ? this.#freeHand(t.x, t.y) : !this.#underHand(t.x, t.y)) continue;
      t.rejected = true;
      t.maybe = !writes;
      changed = true;
      if (this.#stroke?.kind === 'touch' && this.#stroke.pointerId === t.id) {
        this.#stroke = undefined;
        this.#act.strokeCancel();
      }
    }
    if (!changed) return;
    this.#resetNav();
    this.#letGo();
  }

  // ----- mouse -----

  #mouse(batch: SampleBatch): void {
    switch (batch.phase) {
      case 'down': {
        // A finger that writes keeps writing; an open pen or mouse contact has lost its end.
        if (this.#stroke?.kind === 'touch') return;
        const time = first(batch, SampleField.time);
        this.#closeOpenStroke('mouse', time);
        if (this.#ended === batch.pointerId) this.#ended = undefined;
        this.#paused = undefined;
        const role = (batch.buttons & Buttons.barrel) !== 0 ? 'erase' : 'draw';
        this.#stroke = { pointerId: batch.pointerId, kind: 'mouse', role, time };
        this.#act.strokeStart('mouse', role, batch);
        break;
      }
      case 'move': {
        if (this.#isStroke(batch)) {
          this.#act.strokeMove(batch);
          break;
        }
        const role = this.#resumes(batch);
        if (role === undefined) break;
        const time = first(batch, SampleField.time);
        this.#stroke = { pointerId: batch.pointerId, kind: 'mouse', role, time };
        this.#act.strokeStart('mouse', role, { ...batch, phase: 'down' });
        break;
      }
      case 'up':
        if (this.#paused?.pointerId === batch.pointerId) this.#paused = undefined;
        if (this.#isStroke(batch)) {
          this.#stroke = undefined;
          this.#act.strokeEnd(batch);
        }
        break;
      case 'cancel':
        if (this.#paused?.pointerId === batch.pointerId) this.#paused = undefined;
        if (this.#isStroke(batch)) this.#keepOpenStroke();
        break;
      default:
        break;
    }
  }

  // ----- fingers -----

  #accepted(): Touch[] {
    const out: Touch[] = [];
    for (const t of this.#touches.values()) if (!t.rejected) out.push(t);
    return out;
  }

  #touch(batch: SampleBatch): void {
    const id = batch.pointerId;
    const x = last(batch, SampleField.x);
    const y = last(batch, SampleField.y);
    const time = last(batch, SampleField.time);
    switch (batch.phase) {
      case 'down': {
        const x0 = first(batch, SampleField.x);
        const y0 = first(batch, SampleField.y);
        const large = contactSize(batch) > MAX_CONTACT_PX;
        const rejected = large || this.touchBlocked(x0, y0, time) || this.#penDown;
        const maybe = rejected && !large && !this.#writes(time);
        const touch: Touch = { id, x, y, x0, y0, rejected, maybe };
        const palm = [...this.#touches.values()].some((t) => t.rejected);
        this.#touches.set(id, touch);
        if (rejected) {
          this.#sessionMoved = true;
          return;
        }
        const count = this.#accepted().length;
        if (count === 1) {
          this.#sessionStart = time;
          this.#sessionMax = 1;
          this.#sessionMoved = palm;
          this.#sessionLifted = false;
          this.#navigating = false;
          if (this.#fingersWrite() && !this.#stroke) {
            this.#stroke = { pointerId: id, kind: 'touch', role: 'draw', time };
            this.#act.strokeStart('touch', 'draw', batch);
          }
        } else {
          this.#sessionMax = Math.max(this.#sessionMax, count);
          if (this.#sessionLifted) this.#sessionMoved = true;
          // A second finger turns writing into scrolling.
          if (this.#stroke?.kind === 'touch') {
            this.#stroke = undefined;
            this.#act.strokeCancel();
          }
        }
        if (!this.#stroke) this.#hold();
        this.#resetNav();
        break;
      }
      case 'move': {
        const touch = this.#touches.get(id);
        if (!touch || (touch.rejected && !touch.maybe)) return;
        if (contactSize(batch) > MAX_CONTACT_PX) {
          this.#reject(touch);
          return;
        }
        touch.x = x;
        touch.y = y;
        if ([...this.#touches.values()].some((t) => t.maybe)) this.#takePinch(time);
        if (touch.rejected) return;
        if (this.#stroke?.kind === 'touch' && this.#stroke.pointerId === id) {
          this.#act.strokeMove(batch);
          return;
        }
        if (this.#ended === id) return;
        this.#navigate(time, id);
        break;
      }
      case 'up':
      case 'cancel': {
        const touch = this.#touches.get(id);
        this.#touches.delete(id);
        if (this.#ended === id) this.#ended = undefined;
        if (!touch || touch.rejected) return;
        if (this.#stroke?.kind === 'touch' && this.#stroke.pointerId === id) {
          this.#stroke = undefined;
          if (batch.phase === 'up') this.#act.strokeEnd(batch);
          else this.#act.strokeCancel();
          return;
        }
        this.#sessionLifted = true;
        if (batch.phase === 'cancel') this.#sessionMoved = true;
        if (Math.hypot(x - touch.x0, y - touch.y0) >= TAP_SLOP_PX) this.#sessionMoved = true;
        if (this.#accepted().length === 0) {
          const quick = time - this.#sessionStart < TAP_MS;
          const fingers = this.#sessionMax;
          if (
            quick &&
            !this.#sessionMoved &&
            !this.#navigating &&
            !this.#penDown &&
            this.#cfg.twoFingerUndo &&
            (fingers === 2 || fingers === 3)
          ) {
            this.#act.tap(fingers);
          }
          this.#navigating = false;
        }
        this.#resetNav();
        this.#letGo(batch.phase === 'up' ? time : undefined);
        break;
      }
      default:
        break;
    }
  }

  /**
   * Two touches next to a hovering pen, and no third one: a pinch once their distance changed
   * far enough. A hand that settles or slides keeps its shape. Next to a finger that already
   * moves the page, a touch under the writing hand is a second one only if it moves as well.
   */
  #takePinch(time: number): void {
    const [a, b, more] = this.#touches.values();
    if (!a || !b || more) return;
    if ((a.rejected && !a.maybe) || (b.rejected && !b.maybe)) return;
    const was = Math.hypot(a.x0 - b.x0, a.y0 - b.y0);
    const now = Math.hypot(a.x - b.x, a.y - b.y);
    if (Math.abs(now - was) < PINCH_NEAR_PX) return;
    const rests = (t: Touch) => Math.hypot(t.x - t.x0, t.y - t.y0) < PINCH_REST_PX;
    if (a.rejected !== b.rejected && rests(a.rejected ? a : b)) return;
    for (const t of [a, b]) {
      t.rejected = false;
      t.maybe = false;
    }
    if (this.#stroke?.kind === 'touch') {
      this.#stroke = undefined;
      this.#act.strokeCancel();
    }
    this.#sessionStart = time;
    this.#sessionMax = 2;
    this.#sessionMoved = true;
    this.#navigating = true;
    this.#hold();
    this.#resetNav();
  }

  #reject(touch: Touch): void {
    touch.rejected = true;
    touch.maybe = false;
    this.#sessionMoved = true;
    if (this.#stroke?.kind === 'touch' && this.#stroke.pointerId === touch.id) {
      this.#stroke = undefined;
      this.#act.strokeCancel();
    }
    this.#resetNav();
    this.#letGo();
  }

  /** A finger is on the page: it stands still under it. */
  #hold(): void {
    if (this.#holding) return;
    this.#holding = true;
    this.#act.navHold?.();
  }

  /** The page is let go once no finger is left on it. */
  #letGo(time?: number): void {
    if (!this.#holding || this.#accepted().length > 0) return;
    this.#holding = false;
    this.#act.navEnd?.(time);
  }

  /** Forgets the reference of the navigating fingers, so a changed finger count does not jump. */
  #resetNav(): void {
    this.#navCount = 0;
    this.#fresh.clear();
    this.#solo = undefined;
  }

  #navigate(time: number, id: number): void {
    const fingers = this.#accepted();
    if (fingers.length === 0) return;
    const a = fingers[0] as Touch;
    const b = fingers[1];
    // Two fingers report one after the other. A step is taken when both have reported, or
    // when one reports while the other rests; so a scroll with two fingers never looks like a
    // pinch.
    if (b) {
      const other = a.id === id ? b.id : a.id;
      if (this.#solo !== id) {
        if (this.#fresh.has(other)) {
          this.#solo = undefined;
        } else if (this.#fresh.has(id)) {
          // The second report in a row: the other finger rests.
          this.#solo = id;
        } else {
          this.#fresh.add(id);
          this.#solo = undefined;
          return;
        }
      }
    }
    this.#fresh.clear();
    const first = !this.#navigating;
    if (first) {
      this.#hold();
      const moved = fingers.some((t) => Math.hypot(t.x - t.x0, t.y - t.y0) >= TAP_SLOP_PX);
      if (!moved && time - this.#sessionStart < TAP_MS) return;
      this.#navigating = true;
      this.#sessionMoved = true;
      this.#navCount = 0;
    }
    const cx = b ? (a.x + b.x) / 2 : a.x;
    const cy = b ? (a.y + b.y) / 2 : a.y;
    const spread = b ? Math.hypot(a.x - b.x, a.y - b.y) : 0;
    const count = b ? 2 : 1;
    if (this.#navCount !== count) {
      this.#pinchBase = spread;
      this.#pinching = false;
      if (first) {
        const x0 = b ? (a.x0 + b.x0) / 2 : a.x0;
        const y0 = b ? (a.y0 + b.y0) / 2 : a.y0;
        this.#landSpread = b ? Math.hypot(a.x0 - b.x0, a.y0 - b.y0) : 0;
        this.#act.navStart?.({ dx: cx - x0, dy: cy - y0 });
      } else {
        this.#landSpread = spread;
        this.#act.navStart?.();
      }
    } else if (!this.#penDown) {
      const dx = cx - this.#navX;
      const dy = cy - this.#navY;
      const pinch = b && {
        spread: Math.abs(spread - this.#landSpread),
        zooms: this.#pinching,
      };
      if (dx !== 0 || dy !== 0) this.#act.pan(dx, dy, time, pinch);
      if (count === 2 && spread > 0 && this.#pinchBase > 0) {
        if (this.#pinching) {
          if (spread !== this.#navSpread) this.#act.zoom(spread / this.#navSpread, cx, cy, time);
        } else if (Math.abs(spread / this.#pinchBase - 1) > PINCH_SLOP) {
          // The zoom starts here, without a jump.
          this.#pinching = true;
        }
      }
    }
    this.#navX = cx;
    this.#navY = cy;
    this.#navSpread = spread;
    this.#navCount = count;
  }
}

/**
 * Applies rule 2 to the rest of the app: while the controller drops touches, touch input on
 * `root` (buttons, lists) is stopped before it reaches its target. A short press on something
 * that takes clicks counts all the same while the pen only hovers
 * ({@link InputController.isPress}). Touches on `canvas` pass: the controller hears those itself
 * and may still find a pinch in them. Returns the function that removes the listeners. Call it
 * once for the app's root element.
 */
export function guardTouches(
  root: HTMLElement,
  controller: InputController,
  canvas?: HTMLElement,
): () => void {
  /** The last touch: where it is, whether it was held back, and once it lifted, when and as what. */
  interface Last {
    id: number;
    from: number;
    held: boolean;
    at: { x: number; y: number }[];
    lift?: number;
    press?: boolean;
  }
  let last: Last | undefined;
  /**
   * Whether an event is what WebKitGTK makes of a hand that rested: a mouse, where the hand came
   * down or lifted. The pen, which it reports as a mouse too, and the keyboard go on working.
   */
  const echo = (e: PointerEvent) => {
    if (e.pointerType !== 'mouse' && e.type !== 'contextmenu') return false;
    if (!last?.held || last.press) return false;
    if (!last.at.some((p) => Math.hypot(e.clientX - p.x, e.clientY - p.y) <= ECHO_PX)) return false;
    if (last.lift !== undefined) return e.timeStamp - last.lift < ECHO_MS;
    return e.timeStamp - last.from < HELD_MS && !controller.isPress(last.from, e.timeStamp);
  };
  const drop = (e: Event) => {
    e.preventDefault();
    e.stopImmediatePropagation();
  };
  const stop = (e: Event) => {
    const p = e as PointerEvent;
    if (canvas?.contains(e.target as Node | null)) return;
    const time = p.timeStamp;
    if (p.pointerType !== 'touch') {
      // WebKitGTK makes the click of a touch after the lift, and calls it a mouse.
      if (echo(p)) drop(e);
      return;
    }
    const blocked = controller.touchBlocked(p.clientX, p.clientY, time);
    if (e.type === 'pointerdown') {
      last = { id: p.pointerId, from: time, held: blocked, at: [{ x: p.clientX, y: p.clientY }] };
    }
    const mine = last?.id === p.pointerId ? last : undefined;
    if (mine && blocked) mine.held = true;
    const press = mine !== undefined && controller.isPress(mine.from, time);
    if (mine && (e.type === 'pointerup' || e.type === 'pointercancel')) {
      mine.lift = time;
      mine.at.push({ x: p.clientX, y: p.clientY });
      mine.press = press;
    }
    if (!blocked) return;
    if (e.type === 'click' && press) return;
    // While it is still open whether this is a press, the browser may go on with it: WebKitGTK
    // makes no click of a touch whose events were cancelled.
    if (press) e.stopImmediatePropagation();
    else drop(e);
  };
  const types = ['pointerdown', 'pointerup', 'pointercancel', 'click', 'contextmenu'] as const;
  for (const type of types) root.addEventListener(type, stop, { capture: true });
  return () => {
    for (const type of types) root.removeEventListener(type, stop, { capture: true });
  };
}
