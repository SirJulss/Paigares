// Page units and the view: where the page column sits on screen.
//
// A page is 1000 units wide (A4: 210 mm), so one unit is 0.21 mm. At 100 % zoom a page has its
// physical size on a 96 dpi screen: 793.7 CSS px wide, and the 5 mm grid is 5 mm.

/** Width of every page in units. */
export const PAGE_WIDTH = 1000;
/** Height of an A4 page in units (297 mm). */
export const A4_HEIGHT = (PAGE_WIDTH * 297) / 210;
/** Millimetres per unit. */
export const MM_PER_UNIT = 210 / PAGE_WIDTH;
/** CSS px per unit at 100 % zoom (96 px per inch). */
export const PX_PER_UNIT = (MM_PER_UNIT * 96) / 25.4;
/** Quanta of the stroke format per unit. */
export const QUANTA_PER_UNIT = 20;
/** The zoom range of the plan: 0.25 to 6. */
export const MIN_ZOOM = 0.25;
export const MAX_ZOOM = 6;

/** Millimetres as CSS px (96 px per inch), for the rules given in mm. */
export function mmToPx(mm: number): number {
  return (mm * 96) / 25.4;
}

/** What is on screen: the column point at the host's top-left corner and the zoom. */
export interface ViewState {
  /** Column x in units at the left edge of the host. */
  x: number;
  /** Column y in units at the top edge of the host. */
  y: number;
  /** 0.25 to 6; 1 shows a page at its physical size. */
  zoom: number;
}

/** The extent the view may show: the page column and the host's size. */
export interface ViewLimits {
  /** Height of the page column in units. */
  columnHeight: number;
  /** Host size in CSS px. */
  width: number;
  height: number;
}

/** CSS px per unit at a zoom. */
export function scaleOf(zoom: number): number {
  return zoom * PX_PER_UNIT;
}

export function clampZoom(zoom: number): number {
  if (!Number.isFinite(zoom)) return 1;
  return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom));
}

/** The zoom at which the page width fills the host, with `margin` CSS px on each side. */
export function fitWidthZoom(hostWidth: number, margin = 0): number {
  return clampZoom((hostWidth - 2 * margin) / (PAGE_WIDTH * PX_PER_UNIT));
}

/** The share of the screen, or of a page narrower than it, that a page pushed aside keeps. */
export const ASIDE_KEEP = 1 / 4;

/**
 * Keeps the column on screen. A page that fits into the host's width is centred, with the same
 * desk on both sides whatever the zoom; a wider one cannot leave the host and shows at most
 * `slack` units of desk beside it, less while it is hardly wider, so that it does not jump where
 * the one becomes the other. Once the person has pushed the page to the side (`aside`) it
 * stays there at every zoom, and only leaves the screen up to {@link ASIDE_KEEP}. Vertically the
 * view stops at the first and last page, with `slack` units of desk.
 */
export function clampView(
  view: ViewState,
  limits: ViewLimits,
  aside = false,
  slack = 24,
): ViewState {
  const zoom = clampZoom(view.zoom);
  const s = scaleOf(zoom);
  const visibleW = limits.width / s;
  const visibleH = limits.height / s;
  let x: number;
  // The tolerance is for a page fitted exactly: its width divided by the scale may come out a
  // rounding error below the page width.
  if (aside) {
    const keep = Math.min(PAGE_WIDTH, visibleW) * ASIDE_KEEP;
    x = Math.min(PAGE_WIDTH - keep, Math.max(keep - visibleW, view.x));
  } else if (visibleW >= PAGE_WIDTH - 1e-6) {
    x = (PAGE_WIDTH - visibleW) / 2;
  } else {
    const desk = Math.min(slack, PAGE_WIDTH - visibleW);
    x = Math.min(PAGE_WIDTH + desk - visibleW, Math.max(-desk, view.x));
  }
  const maxY = Math.max(-slack, limits.columnHeight + slack - visibleH);
  const y = Math.min(maxY, Math.max(-slack, view.y));
  return { x, y, zoom };
}

/**
 * The bounds of a page that two fingers hold: it goes where they go, and only a share of
 * {@link ASIDE_KEEP} stays on the screen, across and down.
 */
export function clampHeld(view: ViewState, limits: ViewLimits): ViewState {
  const zoom = clampZoom(view.zoom);
  const s = scaleOf(zoom);
  const within = (at: number, size: number, visible: number) => {
    const keep = Math.min(size, visible) * ASIDE_KEEP;
    return Math.min(size - keep, Math.max(keep - visible, at));
  };
  return {
    x: within(view.x, PAGE_WIDTH, limits.width / s),
    y: within(view.y, limits.columnHeight, limits.height / s),
    zoom,
  };
}

/** The view after zooming by `factor` around a point of the host (CSS px from its corner). */
export function zoomAround(view: ViewState, factor: number, px: number, py: number): ViewState {
  const zoom = clampZoom(view.zoom * factor);
  const before = scaleOf(view.zoom);
  const after = scaleOf(zoom);
  // The column point under (px, py) stays there.
  const ux = view.x + px / before;
  const uy = view.y + py / before;
  return { x: ux - px / after, y: uy - py / after, zoom };
}

/** The view moved by a drag of (dx, dy) CSS px: the content follows the finger. */
export function panBy(view: ViewState, dx: number, dy: number): ViewState {
  const s = scaleOf(view.zoom);
  return { x: view.x - dx / s, y: view.y - dy / s, zoom: view.zoom };
}
