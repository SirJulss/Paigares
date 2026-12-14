// What the current screen adds to the action context (empty list, redo possible, items in the
// trash, strokes copied), so the bars, menus and shortcuts of App.svelte see the same state as
// the screen.

import type { ActionContext } from '../actions/types';

type Extras = Omit<Partial<ActionContext>, 'screen' | 'width'>;

class ScreenState {
  extras: Extras = $state({});
}

export const screen = new ScreenState();
