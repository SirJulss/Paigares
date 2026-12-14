// A long press on an icon control shows its name on touch, where nothing hovers (P6: every icon
// control says what it is). The lift after it does not run the action; a shorter tap runs it at
// once, with no delay. The pen and the mouse hover, so they never start one, and nothing shows
// while the pen is down on the page (a palm resting on the bar). The timer runs only while a
// finger is on the control, so an idle screen runs none (budget row 12).

export const LONG_PRESS_MS = 500;

export interface LongPressOptions {
  /** Whether the pen is on the page right now. */
  penDown: () => boolean;
  show: () => void;
  hide: () => void;
}

export interface LongPress {
  /** A pointer went down on the control; `pointerType` as Pointer Events give it. */
  down(pointerType: string): void;
  /** The finger lifted. */
  up(): void;
  /** The press was cancelled or left the control. */
  cancel(): void;
  /** For the click that follows a press: true once, after a long press that showed the name. */
  swallowClick(): boolean;
}

export function longPress(options: LongPressOptions): LongPress {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let shown = false;
  let swallow = false;

  const stop = () => {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
  };

  return {
    down(pointerType) {
      stop();
      swallow = false;
      if (pointerType !== 'touch' || options.penDown()) return;
      timer = setTimeout(() => {
        timer = undefined;
        if (options.penDown()) return;
        shown = true;
        options.show();
      }, LONG_PRESS_MS);
    },
    up() {
      stop();
      if (!shown) return;
      shown = false;
      swallow = true;
      options.hide();
    },
    cancel() {
      stop();
      if (!shown) return;
      shown = false;
      options.hide();
    },
    swallowClick() {
      const was = swallow;
      swallow = false;
      return was;
    },
  };
}
