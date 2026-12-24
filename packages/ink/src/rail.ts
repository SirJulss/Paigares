// Which way a drag goes. The page stays where it is pushed sideways, so a scroll must not push
// it: a hand never moves straight down. A drag that begins mostly up or down keeps its column
// until it clearly turns to the side.

/** Travel in CSS px after which the direction of a drag is read. */
const READ_PX = 4;
/** Travel in CSS px over which a drag that keeps its column is watched for a turn. */
const TURN_PX = 40;
/** How far such a drag goes to the side, in CSS px, before it counts as a turn. */
const SIDE_PX = 20;
/** Sideways travel in CSS px from which two fingers that zoom also push the page. */
const PUSH_PX = 32;

export interface RailStep {
  /** The sideways part of the step that counts. */
  dx: number;
  /** The person pushes the page to the side: it may leave the middle, and stays there. */
  push: boolean;
}

/** One drag: fingers from touch to lift, or a run of wheel events. */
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
   * One step of the drag in CSS px. `lean` is the slope up to which it still counts as up or
   * down (1: 45 degrees). `pinch` is by how many px two fingers have changed their distance,
   * once they zoom: the point between them then moves by itself, up to half of that.
   */
  step(dx: number, dy: number, lean: number, pinch?: number): RailStep {
    this.#x += dx;
    this.#y += dy;
    if (this.#free) return { dx, push: true };
    if (pinch !== undefined) {
      const held = this.#held;
      this.#held = 0;
      this.#free = Math.abs(this.#x) >= Math.max(PUSH_PX, pinch);
      return { dx: dx + held, push: this.#free };
    }
    if (!this.#kept) {
      this.#held += dx;
      if (Math.hypot(this.#x, this.#y) < READ_PX) return { dx: 0, push: false };
      if (Math.abs(this.#x) > lean * Math.abs(this.#y)) {
        this.#free = true;
        return { dx: this.#held, push: true };
      }
      this.#kept = true;
      this.#held = 0;
      return { dx: 0, push: false };
    }
    const fade = Math.exp(-Math.hypot(dx, dy) / TURN_PX);
    this.#lastX = this.#lastX * fade + dx;
    this.#lastY = this.#lastY * fade + dy;
    const side = Math.abs(this.#lastX);
    if (side >= SIDE_PX && side > Math.abs(this.#lastY)) {
      this.#free = true;
      return { dx, push: true };
    }
    return { dx: 0, push: false };
  }
}
