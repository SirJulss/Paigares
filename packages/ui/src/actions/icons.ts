// The Lucide 1.91.0 icons (ISC) the UI uses: canonical names from lucide-static. The build turns
// this list into one module of SVG shapes (vite-plugins.ts, `iconSet`), so only these ship; one
// family, 24 px in bars, 20 px in menus, stroke 1.75 (ux-design §8.11).

export const ICONS = [
  'book-x',
  'check',
  'chevron-left',
  'chevron-right',
  'clipboard-paste',
  'copy',
  'ellipsis-vertical',
  'eraser',
  'file-input',
  'file-x',
  'grid-3x3',
  'hand',
  'highlighter',
  'lasso-select',
  'layout-grid',
  'move-horizontal',
  'notebook-pen',
  'palette',
  'panels-top-left',
  'pen',
  'pen-tool',
  'pencil-line',
  'plus',
  'redo-2',
  'rotate-ccw',
  'settings',
  'text-cursor-input',
  'trash-2',
  'undo-2',
  'x',
  'zoom-in',
  'zoom-out',
] as const;

export type IconName = (typeof ICONS)[number];
