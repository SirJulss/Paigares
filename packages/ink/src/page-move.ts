// How fingers, the wheel and the trackpad move the page.
//
// The page stays where it is pushed sideways, so nothing may push it that does not mean to. A
// hand never moves straight down, and the point between two fingers that zoom moves by itself.
//
// Two fingers that zoom hold the page: what lies under them stays under them, past the edges and
// out of the middle. Only once they let go does it glide back to where a page belongs. Kept in
// its bounds meanwhile it slid away under the fingers, by 90 px within 0.1 s where a page gets
// as narrow as the window (the owner's second test on R1, 24 December 2026).

import {
  PAGE_WIDTH,
  clampHeld,
  clampView,
  panBy,
  scaleOf,
  zoomAround,
  type ViewLimits,
  type ViewState,
} from './units';

/** Travel in CSS px after which the direction of a drag is read. */
const READ_PX = 12;
/** Travel in CSS px over which a drag that keeps its column is watched for a turn. */
const TURN_PX = 40;
/** How far such a drag goes to the side, in CSS px, before it counts as a turn. */
const SIDE_PX = 20;
/** Sideways travel in CSS px from which two fingers that zoom also push the page. */
const PUSH_PX = 32;

/** The speed at which fingers let go is that of their last {@link FLICK_MS}. */
const FLICK_MS = 100;
/** Fingers that have rested this long before they lift leave the page where it is. */
const REST_MS = 60;
/** After a zoom the page rolls on only when its fingers have scrolled for this long since. */
const AFTER_ZOOM_MS = 200;
/** Slower than this, in CSS px per ms, or over a shorter way in CSS px, is no flick. */
const FLICK_MIN = 0.2;
const FLICK_MIN_PX = 24;
const FLICK_MAX = 6;
/** The page rolls out: its speed falls to 1/e in this time, and it stands below STOP. */
const ROLL_MS = 300;
const STOP = 0.03;
/** The way back to its place shrinks to 1/e in this time, and ends below half a pixel. */
const HOME_MS = 60;
const HOME_PX = 0.5;

/** What two fingers do besides moving. */
export interface Pinch {
  /** By how many CSS px their distance has changed since they came down. */
  spread: number;
  /** They zoom the page. */
  zooms: boolean;
}

export interface RailStep {
  /** The sideways part of the step that counts. */
  dx: number;
  /** The person pushes the page to the side: it may leave the middle, and stays there. */
  push: boolean;
}

/**
 * Which way one drag goes: fingers from touch to lift, or a run of wheel events. A drag that
 * begins mostly up or down keeps its column until it clearly turns to the side.
 */
export class Rail {
  #free = false;
  #kept = false;
  /** The whole travel. */
  #x = 0;
  #y = 0;
  /** The travel of about the last {@link TURN_PX}. */
  #lastX = 0;
  #lastY = 0;

  /** A new drag. (x, y) is what the fingers have already travelled before the page moves. */
  start(x = 0, y = 0): void {
    this.#free = false;
    this.#kept = false;
    this.#x = x;
    this.#y = y;
    this.#lastX = 0;
    this.#lastY = 0;
  }

  /**
   * The drag goes on with one finger more or less. What was not to the side stays so until the
   * fingers turn: after a pinch the last finger wobbles before it lifts.
   */
  goOn(): void {
    if (this.#free) return;
    this.start();
    this.#kept = true;
  }

  /**
   * One step of the drag in CSS px. `lean` is the slope up to which it still counts as up or
   * down (1: 45 degrees). Two fingers whose distance changes move the point between them by up
   * to half of that, if one rests: only what goes beyond the whole change is a push. What was
   * travelled to the side before the direction is read does not move the page: given to it in
   * one step it was a jump.
   */
  step(dx: number, dy: number, lean: number, pinch?: Pinch): RailStep {
    this.#x += dx;
    this.#y += dy;
    if (this.#free) return { dx, push: true };
    const side = Math.abs(this.#x);
    const spread = pinch?.spread ?? 0;
    if (pinch?.zooms) {
      this.#free = side > Math.max(PUSH_PX, spread);
      return { dx, push: this.#free };
    }
    if (!this.#kept) {
      if (Math.hypot(this.#x, this.#y) < READ_PX) return { dx: 0, push: false };
      if (side > lean * Math.abs(this.#y)) {
        // To the side, or fingers that begin to zoom: until that shows, the page follows.
        this.#free = side > spread;
        return { dx, push: this.#free };
      }
      this.#kept = true;
      return { dx: 0, push: false };
    }
    const fade = Math.exp(-Math.hypot(dx, dy) / TURN_PX);
    this.#lastX = this.#lastX * fade + dx;
    this.#lastY = this.#lastY * fade + dy;
    const turn = Math.abs(this.#lastX);
    if (turn >= SIDE_PX && turn > Math.abs(this.#lastY) && side > spread) {
      this.#free = true;
      return { dx, push: true };
    }
    return { dx: 0, push: false };
  }
}

/** How fast the page went when the fingers let it go. */
class Flick {
  #steps: { time: number; dx: number; dy: number }[] = [];
  #zoomed = Number.NEGATIVE_INFINITY;

  clear(): void {
    this.#steps.length = 0;
    this.#zoomed = Number.NEGATIVE_INFINITY;
  }

  add(time: number, dx: number, dy: number): void {
    const steps = this.#steps;
    steps.push({ time, dx, dy });
    while (steps.length > 2 && time - (steps[0] as { time: number }).time > FLICK_MS) steps.shift();
  }

  zoom(time: number): void {
    this.#zoomed = time;
  }

  /** CSS px per ms at `time`, when the last finger lifts; nothing if this was no flick. */
  speed(time: number): { x: number; y: number } | undefined {
    const first = this.#steps[0];
    const last = this.#steps.at(-1);
    if (!first || !last || last.time - first.time < 8) return undefined;
    if (time - last.time > REST_MS || time - this.#zoomed < AFTER_ZOOM_MS) return undefined;
    // The first step was made in the time before it, which is not counted.
    const way = { x: -first.dx, y: -first.dy };
    for (const s of this.#steps) {
      way.x += s.dx;
      way.y += s.dy;
    }
    const px = Math.hypot(way.x, way.y);
    const fast = px / (last.time - first.time);
    if (fast < FLICK_MIN || px < FLICK_MIN_PX) return undefined;
    const by = Math.min(fast, FLICK_MAX) / px;
    return { x: way.x * by, y: way.y * by };
  }
}

/** Where the page is, and whether the person has pushed it out of the middle. */
export class PageMove {
  readonly #rail = new Rail();
  readonly #flick = new Flick();
  #aside = false;
  /** Fingers that zoom have moved the page past its bounds, or may have. */
  #held = false;
  /** It is on its way back into them. */
  #homing = false;
  /** Its speed after a flick, in CSS px per ms. */
  #vx = 0;
  #vy = 0;

  /** The page was pushed to the side: it stays where it is put, at every zoom. */
  get aside(): boolean {
    return this.#aside;
  }

  /** The page moves by itself: {@link roll} goes on with it. */
  get rolls(): boolean {
    return this.#homing || this.#vx !== 0 || this.#vy !== 0;
  }

  /** Fingers that zoomed may have left the page out of its bounds: {@link letGo} is owed. */
  get held(): boolean {
    return this.#held;
  }

  /** Back to the middle, with the next {@link clamp}. */
  centre(): void {
    this.#aside = false;
    this.settle();
  }

  /** The page stands where the next {@link clamp} puts it. */
  settle(): void {
    this.stop();
    this.#held = false;
  }

  /** The page stands where it is: something touched it. */
  stop(): void {
    this.#homing = false;
    this.#vx = 0;
    this.#vy = 0;
  }

  /** A new drag; (x, y) is what it has already travelled without moving the page. */
  start(x = 0, y = 0): void {
    this.#rail.start(x, y);
    this.#flick.clear();
  }

  /** The drag goes on with one finger more or less. */
  goOn(): void {
    this.#rail.goOn();
  }

  clamp(view: ViewState, limits: ViewLimits): ViewState {
    return this.#held ? clampHeld(view, limits) : clampView(view, limits, this.#aside);
  }

  /** The view after one step of a drag at `time`. */
  pan(
    view: ViewState,
    dx: number,
    dy: number,
    limits: ViewLimits,
    time: number,
    pinch?: Pinch,
  ): ViewState {
    if (pinch?.zooms) this.#held = true;
    const fits = limits.width >= PAGE_WIDTH * scaleOf(view.zoom);
    const step = this.#rail.step(dx, dy, fits ? 1 : 0.5, pinch);
    this.#flick.add(time, step.dx, dy);
    const next = panBy(view, step.dx, dy);
    if (step.push && !this.#aside) {
      this.#aside = Math.abs(clampView(next, limits).x - next.x) > 1e-6;
    }
    return this.clamp(next, limits);
  }

  /** The view after fingers scaled it by `factor` around a point of the host (CSS px). */
  zoom(
    view: ViewState,
    factor: number,
    x: number,
    y: number,
    limits: ViewLimits,
    time: number,
  ): ViewState {
    this.#held = true;
    this.#flick.zoom(time);
    return this.clamp(zoomAround(view, factor, x, y), limits);
  }

  /**
   * The last finger lifts at `time`: the page rolls on if they flicked it, and goes back into
   * its bounds if they held it outside. {@link rolls} says whether there is anything to do.
   */
  letGo(time: number): void {
    const speed = this.#flick.speed(time);
    this.#flick.clear();
    this.stop();
    this.#homing = this.#held;
    this.#vx = speed?.x ?? 0;
    this.#vy = speed?.y ?? 0;
  }

  /** The view after the page has moved by itself for `ms`. */
  roll(view: ViewState, ms: number, limits: ViewLimits): ViewState {
    const fade = Math.exp(-ms / ROLL_MS);
    const way = ROLL_MS * (1 - fade);
    const want = panBy(view, this.#vx * way, this.#vy * way);
    let next = this.clamp(want, limits);
    // It has reached an edge: there it stands.
    this.#vx = Math.abs(next.x - want.x) > 1e-6 ? 0 : this.#vx * fade;
    this.#vy = Math.abs(next.y - want.y) > 1e-6 ? 0 : this.#vy * fade;
    if (Math.hypot(this.#vx, this.#vy) < STOP) {
      this.#vx = 0;
      this.#vy = 0;
    }
    if (this.#homing) {
      const home = clampView(next, limits, this.#aside);
      const [x, y] = [home.x - next.x, home.y - next.y];
      if (Math.hypot(x, y) * scaleOf(next.zoom) < HOME_PX) {
        this.#homing = false;
        this.#held = false;
        next = home;
      } else {
        const by = 1 - Math.exp(-ms / HOME_MS);
        next = { x: next.x + x * by, y: next.y + y * by, zoom: next.zoom };
      }
    }
    return next;
  }
}
