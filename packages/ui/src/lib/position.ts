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
