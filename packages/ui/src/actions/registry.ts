// The one list of actions (plan, Oberfläche: Aktionsregister, and ux-design §4). Bars, menus,
// popovers, the shortcut list and tooltips are generated from it. Labels come from
// @paigares/i18n, so the glossary check covers them.
//
// Test 1 (plan, "Releases statt großem Wurf") ships only what writing and saving need. Actions of
// later releases (Handschrift/Beides/Reinschrift, Inhalt, +, Suchen, Tafelfoto,
// Lesen als, Markieren, the study bar, the exercise sheet, the home server and the 0.3 import)
// join this list with their features, so no dead control can appear.
//
// Bars per width class since the Stift and the Textmarker replaced the four pens (19 December
// 2026):
//   compact (always writing; no Reinschrift to read yet):
//     ‹, Stift, Textmarker, Radierer, Rückgängig, (Wiederholen), ⋮               6, 7 with Redo
//   medium, expanded:
//     ‹ Kurs | Stift, Textmarker | Radierer, Lasso, Rückgängig, (Wiederholen) | ⋮   7, 8 with Redo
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
/** The tools that write on the page: none in Vollbild, where there is no page to write on. */
const onPage = (ctx: ActionContext) => canWrite(ctx) && ctx.panel !== 'full';
/** Headers of the list and detail screens carry ‹ and ⋮ where the editor has its bar. */
const headerOrBar = (ctx: ActionContext) => everywhere(ctx.screen === 'editor' ? 'bar' : 'header');

/**
 * The Stift and the Textmarker (owner decision of 19 December 2026; editor.md): one button each,
 * keys 1 and 2, in the bar at every width (phones kept two writing tools before, plan "Handy 2").
 * The bar draws the Stift's own kind icon and ink dot; `pen-tool` is the fallback.
 */
const writing: Action[] = [
  action({
    id: 'pen.main',
    label: both(m.action_pen, {}),
    icon: 'pen-tool',
    shortcut: '1',
    scope: 'device',
    frequency: 'M',
    priority: 2,
    placement: everywhere('bar'),
    visibleWhen: onPage,
  }),
  action({
    id: 'pen.marker',
    label: both(m.action_highlighter, {}),
    icon: 'highlighter',
    shortcut: '2',
    scope: 'device',
    frequency: 'M',
    priority: 2,
    placement: everywhere('bar'),
    visibleWhen: onPage,
  }),
];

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
    visibleWhen: on('editor', 'course', 'settings', 'trash', 'pair'),
  }),

  // Editor bar
  ...writing,
  action({
    id: 'pen.edit',
    label: both(m.action_pen_edit, {}),
    scope: 'device',
    frequency: 'W',
    priority: 5,
    // Tapping the active Stift opens its popover: Stiftart, colour and width.
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'marker.edit',
    label: both(m.action_highlighter_edit, {}),
    scope: 'device',
    frequency: 'W',
    priority: 5,
    // Tapping the active Textmarker opens its popover: colour and width.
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
    visibleWhen: onPage,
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
    visibleWhen: onPage,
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
  // "+" (owner decision 2 of 19 December 2026, editor.md): in the bar on medium and expanded,
  // where the owner wants it although it holds only the PDF until the templates of 0.6 make it
  // L (REST_EXCEPTIONS); in ⋮ on phones, where 8 targets of 48 dp would not fit 360 px. I opens
  // it at every width.
  action({
    id: 'insert.sheet',
    label: both(m.action_insert, {}),
    icon: 'plus',
    shortcut: 'I',
    scope: 'lecture',
    frequency: 'W',
    priority: 3,
    placement: { c: 'palette', m: 'bar', e: 'bar' },
    visibleWhen: onPage,
  }),
  action({
    id: 'insert.menu',
    label: both(m.action_insert_menu, {}),
    icon: 'plus',
    scope: 'lecture',
    frequency: 'W',
    priority: 5,
    placement: { c: 'menu', m: 'none', e: 'none' },
    visibleWhen: canWrite,
  }),
  action({
    // The PDF of "+": the import of pdf-import.md, appended to this lecture. While it is the only
    // thing to add, "+" and its row in ⋮ run it directly, under this name (editor.md).
    id: 'insert.pdf',
    label: both(m.action_insert_pdf, {}),
    icon: 'file-plus',
    scope: 'lecture',
    frequency: 'W',
    priority: 5,
    placement: everywhere('menu'),
    visibleWhen: canWrite,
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

  // PDF import (docs/screens/pdf-import.md): "PDF importieren…" in Kurs's ⋮ ("Datei wählen");
  // in the editor the "+" popover's PDF… (insert.pdf) and Mod+O. The card's controls live on a
  // short-lived surface (context).
  action({
    id: 'pdf.import',
    label: both(m.action_pdf_import, {}),
    icon: 'file-plus',
    shortcut: 'Mod+O',
    scope: 'course',
    frequency: 'W',
    priority: 5,
    placement: (ctx) => everywhere(ctx.screen === 'course' ? 'menu' : 'palette'),
    visibleWhen: (ctx) => (ctx.screen === 'course' && !ctx.readOnly) || canWrite(ctx),
  }),
  ...(
    [
      ['pdf.cancel', both(m.action_cancel, {}), 'W'],
      ['pdf.retry', both(m.action_retry, {}), 'R'],
      // The error card, where only another file helps.
      ['pdf.other', both(m.action_pdf_choose, {}), 'R'],
      ['pdf.dismiss', both(m.action_close, {}), 'R'],
    ] as const
  ).map(([id, label, frequency]) =>
    action({
      id,
      label,
      scope: 'app',
      frequency,
      priority: 6,
      placement: everywhere('context'),
      visibleWhen: on('editor', 'course', 'library'),
    }),
  ),

  // The Reinschrift panel (docs/screens/latex-panel.md): its header and the actions of an
  // expanded block. The block's keys act only while focus is in the panel.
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
    // Only the sheet, which covers the bar: beside or below the page Σ in the bar closes the
    // panel, and one way is enough.
    visibleWhen: (ctx) => inEditor(ctx) && ctx.panel === 'sheet',
  }),
  action({
    // "7 Lesarten prüfen" in the panel's header, absent when nothing is uncertain (P7). While
    // the readings are checked it is the header's way back to the whole document.
    id: 'typeset.check',
    label: both(m.action_typeset_check, {}),
    scope: 'lecture',
    frequency: 'L',
    priority: 4,
    placement: everywhere('header'),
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
    // "Modell laden (1,5 GB)" while this device has no model.
    id: 'reader.download',
    label: {
      de: m.action_model_download({ size: '1,5 GB' }, { locale: 'de' }),
      en: m.action_model_download({ size: '1.5 GB' }, { locale: 'en' }),
    },
    scope: 'device',
    frequency: 'R',
    priority: 6,
    placement: everywhere('context'),
    visibleWhen: inEditor,
  }),
  action({
    // The command that loads the model, where the app cannot do it itself.
    id: 'reader.copyCommand',
    label: both(m.action_copy_command, {}),
    scope: 'device',
    frequency: 'R',
    priority: 6,
    placement: everywhere('context'),
    visibleWhen: inEditor,
  }),
  action({
    // The program that runs the model kept failing.
    id: 'reader.retry',
    label: both(m.action_retry, {}),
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
    // The other readings as a list of rows; 1 to 3 pick them while focus is in the panel (the
    // panel's own keys: they never reach the Stift and the Textmarker).
    id: 'block.alt',
    label: both(m.block_alternatives, {}),
    scope: 'block',
    frequency: 'L',
    priority: 4,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    // "Stimmt so": the shown reading of an uncertain block is right (`reading.accept`).
    id: 'block.confirm',
    label: both(m.action_confirm_reading, {}),
    icon: 'check',
    scope: 'block',
    frequency: 'L',
    priority: 4,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    // "Übernehmen": saves what stands in the LaTeX field (`reading.correct`).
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
    // A page with an arrow into it: the selection goes onto another page of the lecture. The
    // four arrows of `move` read as dragging (fresh beauty round of 13 December 2026), the page
    // with an arrow of `file-input` as opening a file and the stacked boxes of
    // `between-horizontal-start` as nothing (bar rounds of 20 December 2026); the label, and the
    // tooltip on hover, focus and a long press, say "Auf Seite verschieben".
    icon: 'file-symlink',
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
    visibleWhen: (ctx) => ctx.screen === 'course' && !ctx.readOnly && !ctx.today,
  }),
  action({
    // Mitschreiben's place when the newest lecture is from today (design round of 23 December
    // 2026): it opens that lecture where the writing stopped. Before, a second press started an
    // empty lecture.
    id: 'lecture.continue',
    label: both(m.action_continue_notes, {}),
    icon: 'notebook-pen',
    shortcut: 'N',
    scope: 'course',
    frequency: 'L',
    priority: 1,
    placement: { c: 'content', m: 'header', e: 'header' },
    visibleWhen: (ctx) => ctx.screen === 'course' && !ctx.readOnly && ctx.today === true,
  }),
  action({
    // A second lecture on the same day; on every other day that is Mitschreiben.
    id: 'lecture.new',
    label: both(m.action_lecture_new, {}),
    icon: 'plus',
    scope: 'course',
    frequency: 'R',
    priority: 4,
    placement: everywhere('menu'),
    visibleWhen: (ctx) => ctx.screen === 'course' && !ctx.readOnly && ctx.today === true,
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

  // Heimserver (docs/screens/pair.md). All rare. The entries in Einstellungen are rows of the
  // Settings pattern; the buttons of the Verbinden form are form content like the controls of
  // Einstellungen, so they carry the place `row` too and do not count (docs/screens/pair.md,
  // "Registry actions"). The buttons of the Gerät koppeln surface are context.
  action({
    id: 'server.connect',
    label: both(m.action_server_connect, {}),
    icon: 'server',
    scope: 'device',
    frequency: 'R',
    priority: 5,
    placement: everywhere('row'),
    visibleWhen: on('settings'),
  }),
  action({
    id: 'device.pair',
    label: both(m.action_device_pair, {}),
    icon: 'monitor-smartphone',
    scope: 'device',
    frequency: 'R',
    priority: 5,
    placement: everywhere('row'),
    visibleWhen: on('settings'),
  }),
  action({
    id: 'device.revoke',
    label: both(m.action_device_revoke, {}),
    icon: 'unplug',
    scope: 'device',
    frequency: 'R',
    priority: 6,
    placement: everywhere('row'),
    visibleWhen: on('settings'),
  }),
  action({
    id: 'pair.check',
    label: both(m.action_pair_check, {}),
    icon: 'search-check',
    scope: 'device',
    frequency: 'R',
    priority: 1,
    placement: everywhere('row'),
    visibleWhen: (ctx) => ctx.screen === 'pair' && !ctx.identified && !ctx.paired,
  }),
  action({
    id: 'pair.connect',
    // The button names the home server; this is the label without one.
    label: both(m.pair_title, {}),
    icon: 'link',
    scope: 'device',
    frequency: 'R',
    priority: 1,
    placement: everywhere('row'),
    visibleWhen: (ctx) => ctx.screen === 'pair' && ctx.identified === true && !ctx.paired,
  }),
  action({
    id: 'pair.retry',
    label: both(m.action_retry, {}),
    icon: 'rotate-cw',
    scope: 'device',
    frequency: 'R',
    priority: 2,
    // The form's one button after a failure, and inside the surface and the section.
    placement: (ctx) => everywhere(ctx.screen === 'pair' ? 'row' : 'context'),
    visibleWhen: on('pair', 'settings'),
  }),
  action({
    id: 'pair.done',
    label: both(m.action_pair_done, {}),
    icon: 'arrow-right',
    scope: 'device',
    frequency: 'R',
    priority: 1,
    placement: everywhere('row'),
    visibleWhen: (ctx) => ctx.screen === 'pair' && ctx.paired === true,
  }),
  action({
    id: 'pair.link.copy',
    label: both(m.action_pair_link_copy, {}),
    icon: 'copy',
    scope: 'device',
    frequency: 'R',
    priority: 1,
    placement: everywhere('context'),
    visibleWhen: on('settings'),
  }),
  action({
    id: 'pair.code.new',
    label: both(m.action_pair_code_new, {}),
    icon: 'refresh-cw',
    scope: 'device',
    frequency: 'R',
    priority: 2,
    placement: everywhere('context'),
    visibleWhen: on('settings'),
  }),
  action({
    id: 'pair.close',
    label: both(m.action_close, {}),
    icon: 'x',
    shortcut: 'Escape',
    scope: 'device',
    frequency: 'R',
    priority: 3,
    placement: everywhere('context'),
    visibleWhen: on('settings'),
  }),
];

/** The registry entry `id`; throws for an unknown id, so a typo fails the first test run. */
export function actionById(id: string, registry: readonly Action[] = REGISTRY): Action {
  const found = registry.find((a) => a.id === id);
  if (!found) throw new Error(`unknown action ${id}`);
  return found;
}
