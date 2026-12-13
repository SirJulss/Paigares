// The Lucide 1.91.0 icons (ISC) the registry uses: canonical names from the package's tags.json.
// `cargo xtask` builds the sprite of about 70 icons from this list; one family, 24 px in bars,
// 20 px in menus, stroke 1.75 (ux-design §8.11). Recognition uses scan-text, never a sparkle.

export const ICONS = [
  'camera',
  'check',
  'chevron-left',
  'clipboard-paste',
  'columns-2',
  'copy',
  'ellipsis-vertical',
  'eraser',
  'file-input',
  'highlighter',
  'lasso',
  'list-tree',
  'move-horizontal',
  'palette',
  'pen',
  'pen-line',
  'pen-tool',
  'pencil',
  'plus',
  'redo-2',
  'scan-text',
  'search',
  'server',
  'shapes',
  'star',
  'trash',
  'undo-2',
  'zoom-in',
  'zoom-out',
] as const;

export type IconName = (typeof ICONS)[number];
