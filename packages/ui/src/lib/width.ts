// Width classes (plan, Oberfläche): compact below 600 dp wide or below 480 dp high, medium from
// 600 to 839 dp, expanded from 840 dp. CSS px equal dp in the Android WebView. The same limits
// are written out in the components' media queries, which cannot read custom properties.

export type WidthClass = 'compact' | 'medium' | 'expanded';

export const MEDIUM_MIN_WIDTH = 600;
export const EXPANDED_MIN_WIDTH = 840;
export const COMPACT_MAX_HEIGHT = 479;

/** The width class of a window of `width` × `height` CSS px. */
export function widthClassOf(width: number, height: number): WidthClass {
  if (width < MEDIUM_MIN_WIDTH || height <= COMPACT_MAX_HEIGHT) return 'compact';
  return width < EXPANDED_MIN_WIDTH ? 'medium' : 'expanded';
}
