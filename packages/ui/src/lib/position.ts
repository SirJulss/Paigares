// Places a floating panel (menu, popover, selection toolbar) next to an anchor rectangle, inside
// the window: below or above, aligned to the start or end edge, and flipped when it would not
// fit. Pure arithmetic, so it is tested without a browser.

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface Placement {
  side: 'below' | 'above';
  align: 'start' | 'end';
}

/**
 * Which side of a lasso selection its toolbar takes. Medium and expanded: above, away from the
 * writing hand. Compact: on the thumb's side, so below a selection in the upper half of the
 * window and above one in the lower half.
 */
export function selectionSide(
  selection: Rect,
  view: { width: number; height: number },
  compact: boolean,
): Placement['side'] {
  if (!compact) return 'above';
  return selection.y + selection.height / 2 < view.height / 2 ? 'below' : 'above';
}

/**
 * Compact: the y at which the selection toolbar docks `gap` px above the bottom bar (whose top is
 * at `barTop`), in thumb reach. Undefined when the docked bar would cover the selection; the
 * thumb-side rule of `selectionSide` takes over then.
 */
export function dockAboveBar(
  selection: Rect,
  size: { width: number; height: number },
  barTop: number,
  gap: number,
): number | undefined {
  const y = barTop - gap - size.height;
  return selection.y + selection.height + gap > y ? undefined : y;
}

/** The top-left corner of a `panel` × `size` box next to `anchor` in a `view`. */
export function placeNear(
  anchor: Rect,
  size: { width: number; height: number },
  view: { width: number; height: number },
  preferred: Placement,
  gap = 4,
): { x: number; y: number; side: Placement['side'] } {
  const below = anchor.y + anchor.height + gap;
  const above = anchor.y - gap - size.height;
  let side = preferred.side;
  if (side === 'below' && below + size.height > view.height && above >= 0) side = 'above';
  if (side === 'above' && above < 0 && below + size.height <= view.height) side = 'below';
  const y = side === 'below' ? below : above;
  let x = preferred.align === 'start' ? anchor.x : anchor.x + anchor.width - size.width;
  x = Math.min(Math.max(gap, x), Math.max(gap, view.width - size.width - gap));
  return { x, y: Math.min(Math.max(gap, y), Math.max(gap, view.height - size.height - gap)), side };
}
