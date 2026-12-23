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

/**
 * How close a panel may come to each edge of the window, in px: a bar's edge plus a gap where a
 * bar sits there, the page's margins on a phone. An edge that is not given keeps the placement's
 * gap.
 */
export interface Edges {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

/**
 * The side of `anchor` a panel of `height` px opens on, and the free height there inside `edges`:
 * the preferred side when it fits, else the other when that fits, else the one with more room.
 * A panel that is taller than its room scrolls inside it (Floating.svelte).
 */
export function roomNear(
  anchor: Rect,
  height: number,
  view: { width: number; height: number },
  preferred: Placement['side'],
  gap = 4,
  edges: Partial<Edges> = {},
): { side: Placement['side']; room: number } {
  const top = edges.top ?? gap;
  const bottom = view.height - (edges.bottom ?? gap);
  const room = {
    above: Math.max(0, Math.min(anchor.y - gap, bottom) - top),
    below: Math.max(0, bottom - Math.max(anchor.y + anchor.height + gap, top)),
  };
  const other = preferred === 'below' ? 'above' : 'below';
  const side = height > room[preferred] && room[other] > room[preferred] ? other : preferred;
  return { side, room: room[side] };
}

/**
 * The top-left corner of a `panel` × `size` box next to `anchor` in a `view`, inside `edges`: on
 * the preferred side when it fits there, else on the other side when that fits, else pushed
 * inside the edges.
 */
export function placeNear(
  anchor: Rect,
  size: { width: number; height: number },
  view: { width: number; height: number },
  preferred: Placement,
  gap = 4,
  edges: Partial<Edges> = {},
): { x: number; y: number; side: Placement['side'] } {
  const top = edges.top ?? gap;
  const bottom = view.height - (edges.bottom ?? gap);
  const left = edges.left ?? gap;
  const right = view.width - (edges.right ?? gap);
  const below = anchor.y + anchor.height + gap;
  const above = anchor.y - gap - size.height;
  const fitsBelow = below + size.height <= bottom;
  const fitsAbove = above >= top;
  let side = preferred.side;
  if (side === 'below' && !fitsBelow && fitsAbove) side = 'above';
  if (side === 'above' && !fitsAbove && fitsBelow) side = 'below';
  const y = side === 'below' ? below : above;
  let x = preferred.align === 'start' ? anchor.x : anchor.x + anchor.width - size.width;
  x = Math.min(Math.max(left, x), Math.max(left, right - size.width));
  return { x, y: Math.min(Math.max(top, y), Math.max(top, bottom - size.height)), side };
}
