// The one list of actions (plan, Oberfläche: Aktionsregister, and ux-design §4). Bars, menus,
// popovers, the shortcut list and tooltips are generated from it. Labels come from
// @paigares/i18n, so the glossary check covers them.
//
// Test 1 (plan, "Releases statt großem Wurf") ships only what writing and saving need. Actions of
// later releases (Handschrift/Beides/Reinschrift, Inhalt, +, Suchen, Tafelfoto,
// Lesen als, Markieren, the study bar, the exercise sheet, the home server and the 0.3 import)
// join this list with their features, so no dead control can appear.
//
// Bars per width class in Test 1:
//   compact (always writing; no Reinschrift to read yet):
//     ‹, Stift 1, Stift 2, Radierer, Rückgängig, (Wiederholen), ⋮               6, 7 with Redo
//   medium, expanded:
//     ‹ Kurs | Stift 1–4 | Radierer, Lasso, Rückgängig, (Wiederholen) | ⋮          9, 10 with Redo
// Until Test 3 brings the Reinschrift views, the bar has no Ansicht at any width: zoom and the
// page overview sit in ⋮ (plan, "Ansicht bis Test 3").

import { m } from '@paigares/i18n/messages';
import { perform } from './handlers';
import type { Action, ActionContext, Localized, ScreenId } from './types';
import { everywhere } from './types';

type Locale = keyof Localized;
type Message<I> = (inputs: I, options: { locale: Locale }) => string;

/** A label in both languages from a message. */
function both<I>(message: Message<I>, inputs: I): Localized {
  return { de: message(inputs, { locale: 'de' }), en: message(inputs, { locale: 'en' }) };
}

/** An action whose `run` calls the handler a mounted screen provides (handlers.ts). */
function action(spec: Omit<Action, 'run'> & Partial<Pick<Action, 'run'>>): Action {
  return { ...spec, run: spec.run ?? ((ctx: ActionContext) => perform(spec.id, ctx)) };
}

const on =
  (...screens: ScreenId[]) =>
  (ctx: ActionContext) =>
    screens.includes(ctx.screen);
const inEditor = on('editor');
const canWrite = (ctx: ActionContext) => inEditor(ctx) && !ctx.readOnly;
/** Headers of the list and detail screens carry ‹ and ⋮ where the editor has its bar. */
const headerOrBar = (ctx: ActionContext) => everywhere(ctx.screen === 'editor' ? 'bar' : 'header');

const pens: Action[] = ([1, 2, 3, 4] as const).map((n) =>
  action({
    id: `pen.${n}`,
    label: both(m.action_pen, { number: n }),
    // The bar draws the pen's own tool icon and ink dot; this is the fallback.
    icon: 'pen-tool',
    shortcut: String(n),
    scope: 'device',
    frequency: 'M',
    priority: n <= 2 ? 2 : 3,
    // Phones keep two pens (plan: "kompakt 2 Stifte").
    placement: n <= 2 ? everywhere('bar') : { c: 'none', m: 'bar', e: 'bar' },
    visibleWhen: canWrite,
  }),
);

export const REGISTRY: readonly Action[] = [
  // Back: the editor's bar, the header of the other screens. Not on the library, the top level.
  action({
    id: 'nav.back',
    label: both(m.action_nav_back, {}),
    icon: 'chevron-left',
    shortcut: 'Alt+ArrowLeft',
    scope: 'app',
    frequency: 'L',
    priority: 1,
    placement: headerOrBar,
    visibleWhen: on('editor', 'course', 'settings', 'trash'),
  }),

  // Editor bar
  ...pens,
  action({
    id: 'pen.edit',
    label: both(m.action_pen_edit, {}),
    scope: 'device',
    frequency: 'W',
    priority: 5,
    // Tapping the active pen opens its popover: colour, width and pen type.
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'tool.eraser',
    label: both(m.action_tool_eraser, {}),
    icon: 'eraser',
    shortcut: 'E',
    scope: 'page',
    frequency: 'M',
    priority: 2,
    placement: everywhere('bar'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'eraser.edit',
    label: both(m.action_eraser_edit, {}),
    scope: 'device',
    frequency: 'R',
    priority: 5,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'tool.lasso',
    label: both(m.action_tool_lasso, {}),
    // The lasso loop with a pointer: the plain lasso read as a speech bubble (beauty round of
    // 13 December 2026).
    icon: 'lasso-select',
    shortcut: 'L',
    scope: 'page',
    frequency: 'L',
    priority: 4,
    placement: { c: 'menu', m: 'bar', e: 'bar' },
    visibleWhen: canWrite,
  }),
  action({
    id: 'edit.undo',
    label: both(m.action_edit_undo, {}),
    icon: 'undo-2',
    shortcut: 'Mod+Z',
    scope: 'lecture',
    frequency: 'M',
    priority: 2,
    // One journal per window: Ctrl+Z also works on the other screens (keyboard only there).
    placement: (ctx) => everywhere(ctx.screen === 'editor' ? 'bar' : 'palette'),
    visibleWhen: (ctx) => ctx.screen !== 'editor' || canWrite(ctx),
  }),
  action({
    id: 'edit.redo',
    label: both(m.action_edit_redo, {}),
    icon: 'redo-2',
    shortcut: 'Mod+Shift+Z',
    scope: 'lecture',
    frequency: 'L',
    priority: 3,
    // The reserved slot: empty until an Undo, so nothing shifts when Redo appears.
    placement: (ctx) => everywhere(ctx.screen === 'editor' ? 'slot' : 'palette'),
    visibleWhen: (ctx) => ctx.screen !== 'editor' || (canWrite(ctx) && ctx.canRedo === true),
  }),
  action({
    // The Reinschrift button (owner decision 4 of 19 December 2026, plan "Entscheidungen beim
    // Bau"): it replaces the Ansicht menu. Panel closed is Handschrift, open is Beides, its
    // Vollbild is Reinschrift. Directly left of ⋮ on medium and expanded; in ⋮ on phones, where
    // 8 targets of 48 dp would not fit 360 px (editor.md). V opens and closes it from the page
    // and from inside the panel.
    id: 'view.typeset',
    label: both(m.action_typeset, {}),
    icon: 'sigma',
    shortcut: 'V',
    keys: ['page', 'panel'],
    scope: 'device',
    frequency: 'L',
    priority: 3,
    placement: { c: 'menu', m: 'bar', e: 'bar' },
    visibleWhen: inEditor,
  }),
  action({
    id: 'more.open',
    label: both(m.action_more, {}),
    icon: 'ellipsis-vertical',
    scope: 'app',
    frequency: 'L',
    priority: 1,
    placement: headerOrBar,
    visibleWhen: (ctx) =>
      ['editor', 'library', 'course'].includes(ctx.screen) ||
      (ctx.screen === 'trash' && ctx.hasItems === true),
  }),

  // ⋮ of the editor, its first group (Ansicht from Test 3)
  action({
    id: 'view.pages',
    label: both(m.action_pages_overview, {}),
    icon: 'layout-grid',
    shortcut: 'G',
    scope: 'lecture',
    frequency: 'W',
    priority: 6,
    placement: everywhere('menu'),
    visibleWhen: inEditor,
  }),
  action({
    id: 'zoom.out',
    label: both(m.action_zoom_out, {}),
    icon: 'zoom-out',
    shortcut: 'Mod+-',
    scope: 'device',
    frequency: 'L',
    priority: 6,
    placement: everywhere('menu'),
    visibleWhen: inEditor,
  }),
  action({
    id: 'zoom.fit',
    label: both(m.action_zoom_fit, {}),
    icon: 'move-horizontal',
    shortcut: 'Mod+0',
    scope: 'device',
    frequency: 'L',
    priority: 6,
    placement: everywhere('menu'),
    visibleWhen: inEditor,
  }),
  action({
    id: 'zoom.in',
    label: both(m.action_zoom_in, {}),
    icon: 'zoom-in',
    shortcut: 'Mod+=',
    scope: 'device',
    frequency: 'L',
    priority: 6,
    placement: everywhere('menu'),
    visibleWhen: inEditor,
  }),

  // ⋮ of the editor
  action({
    id: 'edit.paste',
    label: both(m.action_edit_paste, {}),
    icon: 'clipboard-paste',
    shortcut: 'Mod+V',
    scope: 'page',
    frequency: 'L',
    priority: 5,
    placement: everywhere('menu'),
    visibleWhen: (ctx) => canWrite(ctx) && ctx.hasClipboard === true,
  }),
  action({
    id: 'input.finger',
    label: both(m.action_finger_mode, {}),
    icon: 'hand',
    scope: 'device',
    frequency: 'R',
    priority: 6,
    placement: everywhere('menu'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'page.trash',
    label: both(m.action_page_trash, {}),
    // The object, not the bin: the page and the lecture entry sit in one menu.
    icon: 'file-x',
    scope: 'page',
    frequency: 'W',
    priority: 7,
    placement: everywhere('menu'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'lecture.trash',
    label: both(m.action_lecture_trash, {}),
    icon: 'book-x',
    scope: 'lecture',
    frequency: 'W',
    priority: 7,
    placement: everywhere('menu'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'app.settings',
    label: both(m.action_settings, {}),
    icon: 'settings',
    shortcut: 'Mod+,',
    scope: 'device',
    frequency: 'R',
    priority: 8,
    placement: everywhere('menu'),
    visibleWhen: on('editor', 'library'),
  }),

  // The Reinschrift panel (docs/screens/latex-panel.md): its header, its count row and the
  // actions of an expanded block. The block's keys act only while focus is in the panel.
  action({
    id: 'typeset.fullscreen',
    label: both(m.action_typeset_fullscreen, {}),
    icon: 'maximize-2',
    shortcut: 'F',
    keys: ['page', 'panel'],
    scope: 'device',
    frequency: 'L',
    priority: 3,
    // No Vollbild where the panel already is a full-screen sheet.
    placement: { c: 'none', m: 'header', e: 'header' },
    visibleWhen: (ctx) => inEditor(ctx) && (ctx.panel === 'open' || ctx.panel === 'full'),
  }),
  action({
    id: 'typeset.close',
    label: both(m.action_close, {}),
    icon: 'x',
    scope: 'device',
    frequency: 'L',
    priority: 3,
    placement: everywhere('header'),
    visibleWhen: (ctx) => inEditor(ctx) && ctx.panel !== undefined,
  }),
  action({
    // "7 Lesarten prüfen": a list row of the panel, absent when nothing is uncertain (P7).
    id: 'typeset.check',
    label: both(m.action_typeset_check, {}),
    scope: 'lecture',
    frequency: 'L',
    priority: 4,
    placement: everywhere('row'),
    visibleWhen: (ctx) => inEditor(ctx) && ctx.panel !== undefined,
  }),
  // The status row of the reader and the panel's error: passive states with one way out each,
  // like a toast's action, so they are context and never part of the resting panel.
  action({
    id: 'typeset.settings',
    label: both(m.action_open_settings, {}),
    scope: 'device',
    frequency: 'R',
    priority: 6,
    placement: everywhere('context'),
    visibleWhen: inEditor,
  }),
  action({
    id: 'typeset.download',
    label: both(m.action_model_download, {}),
    scope: 'device',
    frequency: 'R',
    priority: 6,
    placement: everywhere('context'),
    visibleWhen: inEditor,
  }),
  action({
    id: 'typeset.reload',
    label: both(m.action_retry, {}),
    scope: 'lecture',
    frequency: 'R',
    priority: 6,
    placement: everywhere('context'),
    visibleWhen: inEditor,
  }),
  action({
    id: 'block.next',
    label: both(m.action_block_next, {}),
    shortcut: 'J',
    keys: ['panel'],
    scope: 'block',
    frequency: 'L',
    priority: 5,
    placement: everywhere('palette'),
    visibleWhen: (ctx) => inEditor(ctx) && ctx.panel !== undefined,
  }),
  action({
    id: 'block.previous',
    label: both(m.action_block_previous, {}),
    shortcut: 'K',
    keys: ['panel'],
    scope: 'block',
    frequency: 'L',
    priority: 5,
    placement: everywhere('palette'),
    visibleWhen: (ctx) => inEditor(ctx) && ctx.panel !== undefined,
  }),
  action({
    // Up to 3 rendered alternatives as 48 dp chips; 1 to 3 pick them while focus is in the
    // panel (the panel's own keys: they never reach the Stift and the Textmarker).
    id: 'block.alt',
    label: both(m.block_alternatives, {}),
    scope: 'block',
    frequency: 'L',
    priority: 4,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'block.accept',
    label: both(m.action_accept_reading, {}),
    icon: 'check',
    scope: 'block',
    frequency: 'L',
    priority: 4,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'block.edit',
    label: both(m.action_edit_latex, {}),
    shortcut: 'E',
    keys: ['panel'],
    scope: 'block',
    frequency: 'L',
    priority: 4,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'block.readAs',
    label: both(m.action_read_as, {}),
    scope: 'block',
    frequency: 'W',
    priority: 5,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'block.cancel',
    label: both(m.action_cancel, {}),
    scope: 'block',
    frequency: 'L',
    priority: 4,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'block.sameFix',
    label: both(m.same_fix_offer, { count: 2 }),
    scope: 'course',
    frequency: 'W',
    priority: 5,
    // Offered once under a saved correction, like a toast's action.
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'block.retry',
    label: both(m.action_read_again, {}),
    icon: 'rotate-cw',
    scope: 'block',
    frequency: 'R',
    priority: 6,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),

  // Export (docs/screens/export.md): a modal slide-over opened from ⋮, so everything on it is
  // context; the format options and the page thumbnails are its content choices.
  action({
    id: 'export.open',
    label: both(m.action_export, {}),
    icon: 'file-down',
    shortcut: 'Mod+Shift+E',
    scope: 'lecture',
    frequency: 'W',
    priority: 6,
    placement: everywhere('menu'),
    visibleWhen: inEditor,
  }),
  ...(
    [
      ['export.format', both(m.export_format, {}), undefined, 'W'],
      ['export.all', both(m.export_all, {}), undefined, 'W'],
      ['export.page', both(m.export_pages, {}), undefined, 'W'],
      ['export.run', both(m.action_export_pdf, {}), 'Mod+Enter', 'W'],
      ['export.checkFirst', both(m.action_check_first, {}), undefined, 'W'],
      ['export.close', both(m.action_close, {}), undefined, 'W'],
      ['export.cancel', both(m.action_cancel, {}), undefined, 'W'],
      ['export.retry', both(m.action_retry, {}), undefined, 'R'],
      ['export.inkInstead', both(m.action_export_ink_instead, {}), undefined, 'R'],
    ] as const
  ).map(([id, label, shortcut, frequency]) =>
    action({
      id,
      label,
      ...(shortcut ? { shortcut } : {}),
      scope: 'lecture',
      frequency,
      priority: 6,
      placement: everywhere('context'),
      // The surface and the progress card live outside the editor's resting state.
      visibleWhen: on('export'),
    }),
  ),

  // Selection toolbar (at most 6), next to a lasso selection
  action({
    id: 'sel.colour',
    label: both(m.action_colour, {}),
    icon: 'palette',
    scope: 'selection',
    frequency: 'L',
    priority: 5,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'sel.copy',
    label: both(m.action_copy, {}),
    icon: 'copy',
    shortcut: 'Mod+C',
    scope: 'selection',
    frequency: 'L',
    priority: 5,
    placement: everywhere('context'),
    visibleWhen: inEditor,
  }),
  action({
    id: 'sel.move',
    label: both(m.action_move_to_page, {}),
    // A page with an arrow: the action picks a page. The four arrows of `move` read as dragging
    // (fresh beauty round of 13 December 2026); the label and tooltip say "Auf Seite verschieben".
    icon: 'file-input',
    scope: 'selection',
    frequency: 'W',
    priority: 6,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'sel.delete',
    label: both(m.action_delete, {}),
    icon: 'trash-2',
    shortcut: 'Delete',
    scope: 'selection',
    frequency: 'L',
    priority: 5,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),

  // Library. The first start is the empty state inside the list frame (plan: "Erster Start").
  action({
    id: 'course.create',
    label: both(m.action_course_create, {}),
    icon: 'plus',
    scope: 'library',
    frequency: 'R',
    priority: 2,
    // Primary in the empty state; afterwards the first row of ⋮.
    placement: (ctx) => everywhere(ctx.empty ? 'content' : 'menu'),
    visibleWhen: (ctx) => ctx.screen === 'library' && !ctx.readOnly,
  }),
  action({
    id: 'trash.open',
    label: both(m.action_trash_open, {}),
    icon: 'trash-2',
    scope: 'library',
    frequency: 'R',
    priority: 7,
    placement: everywhere('menu'),
    visibleWhen: on('library'),
  }),

  // Kurs
  action({
    id: 'lecture.start',
    label: both(m.action_take_notes, {}),
    icon: 'notebook-pen',
    shortcut: 'N',
    scope: 'course',
    frequency: 'L',
    priority: 1,
    // The primary action: in the header, on phones at the foot of the screen in thumb reach. It
    // keeps that place in the empty lecture list too, so it never jumps between states.
    placement: { c: 'content', m: 'header', e: 'header' },
    visibleWhen: (ctx) => ctx.screen === 'course' && !ctx.readOnly,
  }),
  action({
    id: 'course.rename',
    label: both(m.action_course_rename, {}),
    icon: 'text-cursor-input',
    scope: 'course',
    frequency: 'R',
    priority: 5,
    placement: everywhere('menu'),
    visibleWhen: (ctx) => ctx.screen === 'course' && !ctx.readOnly,
  }),
  action({
    // The ✓ inside the rename field: only while renaming, so the commit is visible for touch and
    // pen too, where Enter and Esc have no key (fresh round, loop 2).
    id: 'course.rename.save',
    label: both(m.action_course_rename_save, {}),
    icon: 'check',
    scope: 'course',
    frequency: 'R',
    priority: 5,
    placement: everywhere('context'),
    visibleWhen: (ctx) => ctx.screen === 'course' && !ctx.readOnly,
  }),
  action({
    id: 'course.paper',
    label: both(m.action_course_paper, {}),
    icon: 'grid-3x3',
    scope: 'course',
    frequency: 'R',
    priority: 5,
    placement: everywhere('menu'),
    visibleWhen: (ctx) => ctx.screen === 'course' && !ctx.readOnly,
  }),
  action({
    id: 'course.trash',
    label: both(m.action_course_trash, {}),
    icon: 'trash-2',
    scope: 'course',
    frequency: 'R',
    priority: 7,
    placement: everywhere('menu'),
    visibleWhen: (ctx) => ctx.screen === 'course' && !ctx.readOnly,
  }),

  // Papierkorb
  action({
    id: 'trash.restore',
    label: both(m.action_trash_restore, {}),
    icon: 'rotate-ccw',
    scope: 'library',
    frequency: 'R',
    priority: 1,
    // One per row; list rows are content and do not count (plan, Zählregel).
    placement: everywhere('row'),
    visibleWhen: on('trash'),
  }),
  action({
    id: 'trash.purge',
    label: both(m.action_trash_purge, {}),
    icon: 'trash-2',
    scope: 'library',
    frequency: 'R',
    priority: 2,
    // The row's ⋮; a named confirmation follows.
    placement: everywhere('context'),
    visibleWhen: on('trash'),
  }),
  action({
    id: 'trash.empty',
    label: both(m.action_trash_empty, {}),
    icon: 'trash-2',
    scope: 'library',
    frequency: 'R',
    priority: 7,
    placement: everywhere('menu'),
    visibleWhen: (ctx) => ctx.screen === 'trash' && ctx.hasItems === true,
  }),
];

/** The registry entry `id`; throws for an unknown id, so a typo fails the first test run. */
export function actionById(id: string, registry: readonly Action[] = REGISTRY): Action {
  const found = registry.find((a) => a.id === id);
  if (!found) throw new Error(`unknown action ${id}`);
  return found;
}
