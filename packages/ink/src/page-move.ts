// How fingers, the wheel and the trackpad move the page.
//
// The page stays where it is pushed sideways, so nothing may push it that does not mean to. A
// hand never moves straight down, and the point between two fingers that zoom moves by itself.

import { PAGE_WIDTH, clampView, panBy, scaleOf, type ViewLimits, type ViewState } from './units';

/** Travel in CSS px after which the direction of a drag is read. */
const READ_PX = 12;
/** Travel in CSS px over which a drag that keeps its column is watched for a turn. */
const TURN_PX = 40;
/** How far such a drag goes to the side, in CSS px, before it counts as a turn. */
const SIDE_PX = 20;
/** Sideways travel in CSS px from which two fingers that zoom also push the page. */
const PUSH_PX = 32;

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
  /** The whole travel, and the sideways part that waits until the direction is read. */
  #x = 0;
  #y = 0;
  #held = 0;
  /** The travel of about the last {@link TURN_PX}. */
  #lastX = 0;
  #lastY = 0;

  /** A new drag. (x, y) is what the fingers have already travelled before the page moves. */
  start(x = 0, y = 0): void {
    this.#free = false;
    this.#kept = false;
    this.#x = x;
    this.#y = y;
    this.#held = 0;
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
   * to half of that, if one rests: only what goes beyond the whole change is a push.
   */
  step(dx: number, dy: number, lean: number, pinch?: Pinch): RailStep {
    this.#x += dx;
    this.#y += dy;
    if (this.#free) return { dx, push: true };
    const side = Math.abs(this.#x);
    const spread = pinch?.spread ?? 0;
    if (pinch?.zooms) {
      this.#free = side > Math.max(PUSH_PX, spread);
      return { dx: dx + this.#release(), push: this.#free };
    }
    if (!this.#kept) {
      this.#held += dx;
      if (Math.hypot(this.#x, this.#y) < READ_PX) return { dx: 0, push: false };
      if (side > lean * Math.abs(this.#y)) {
        // To the side, or fingers that begin to zoom: until that shows, the page follows.
        this.#free = side > spread;
        return { dx: this.#release(), push: this.#free };
      }
      this.#kept = true;
      this.#held = 0;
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

  #release(): number {
    const held = this.#held;
    this.#held = 0;
    return held;
  }
}

/** Where the page is, and whether the person has pushed it out of the middle. */
export class PageMove {
  readonly rail = new Rail();
  #aside = false;

  /** The page was pushed to the side: it stays where it is put, at every zoom. */
  get aside(): boolean {
    return this.#aside;
  }

  /** Back to the middle, with the next {@link clamp}. */
  centre(): void {
    this.#aside = false;
  }

  clamp(view: ViewState, limits: ViewLimits): ViewState {
    return clampView(view, limits, this.#aside);
  }

  /** The view after one step of a drag. */
  pan(view: ViewState, dx: number, dy: number, limits: ViewLimits, pinch?: Pinch): ViewState {
    const fits = limits.width >= PAGE_WIDTH * scaleOf(view.zoom);
    const step = this.rail.step(dx, dy, fits ? 1 : 0.5, pinch);
    const next = panBy(view, step.dx, dy);
    if (step.push && !this.#aside) {
      this.#aside = Math.abs(clampView(next, limits).x - next.x) > 1e-6;
    }
    return this.clamp(next, limits);
  }
}
