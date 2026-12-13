// The one list of actions (plan, Oberfläche: Aktionsregister, and ux-design §4). Bars, menus, the
// command palette, the shortcut list and tooltips are generated from it. Labels come from
// @paigares/i18n, so the glossary check covers them.
//
// Bars per width class (plan):
//   compact, reading: ‹ Kurs, Ansicht | Schreiben, Inhalt, Suchen, Foto, Mehr       7 of 8
//   compact, writing: Fertig, Stift 1, Stift 2, Radierer, Rückgängig, (Wiederholen), ⋮   6, 7 with Redo
//   medium, expanded: ‹ Kurs | Stift 1–4 | Radierer, Lasso, Rückgängig, (Wiederholen) | +, Ansicht, ⋮
//                                                                                     11, 12 with Redo

import { m } from '@paigares/i18n/messages';
import { perform } from './handlers';
import type { Action, ActionContext, Localized } from './types';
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

const inEditor = (ctx: ActionContext) => ctx.screen === 'editor' || ctx.screen === 'sheet';
const canWrite = (ctx: ActionContext) => inEditor(ctx) && !ctx.readOnly;
/** Pens, eraser and undo: always on medium and expanded; on phones only in write mode. */
const writing = (ctx: ActionContext) =>
  canWrite(ctx) && (ctx.width !== 'compact' || ctx.mode === 'write');
/** Back, view, contents, search, photo: hidden while a phone is in write mode. */
const reading = (ctx: ActionContext) =>
  inEditor(ctx) && !(ctx.width === 'compact' && ctx.mode === 'write');
const firstStart = (ctx: ActionContext) => ctx.screen === 'library' && ctx.empty === true;

const pens: Action[] = (
  [
    [1, 'pen-tool'],
    [2, 'highlighter'],
    [3, 'pen'],
    [4, 'pen'],
  ] as const
).map(([n, icon]) =>
  action({
    id: `pen.${n}`,
    label: both(m.action_pen, { number: n }),
    icon,
    shortcut: String(n),
    scope: 'device',
    frequency: 'M',
    priority: n <= 2 ? 2 : 3,
    // Phones keep two pens (plan: "4 gespeicherte Stifte (Handy 2)").
    placement: n <= 2 ? everywhere('bar') : { c: 'none', m: 'bar', e: 'bar' },
    visibleWhen: writing,
  }),
);

export const REGISTRY: readonly Action[] = [
  // Editor bar
  action({
    id: 'nav.back',
    label: both(m.action_nav_back, {}),
    icon: 'chevron-left',
    shortcut: 'Alt+ArrowLeft',
    scope: 'app',
    frequency: 'L',
    priority: 1,
    placement: everywhere('bar'),
    visibleWhen: (ctx) => reading(ctx) || ctx.screen === 'study',
  }),
  ...pens,
  action({
    id: 'tool.eraser',
    label: both(m.action_tool_eraser, {}),
    icon: 'eraser',
    shortcut: 'E',
    scope: 'page',
    frequency: 'M',
    priority: 2,
    placement: everywhere('bar'),
    visibleWhen: writing,
  }),
  action({
    id: 'tool.lasso',
    label: both(m.action_tool_lasso, {}),
    icon: 'lasso',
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
    placement: everywhere('bar'),
    visibleWhen: writing,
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
    placement: everywhere('slot'),
    visibleWhen: (ctx) => writing(ctx) && ctx.canRedo === true,
  }),
  action({
    id: 'insert.sheet',
    label: both(m.action_insert, {}),
    icon: 'plus',
    shortcut: 'I',
    scope: 'lecture',
    frequency: 'L',
    priority: 4,
    placement: { c: 'menu', m: 'bar', e: 'bar' },
    visibleWhen: canWrite,
  }),
  action({
    id: 'view.menu',
    label: both(m.action_view, {}),
    icon: 'columns-2',
    shortcut: 'V',
    scope: 'device',
    frequency: 'L',
    priority: 3,
    // Compact: a toggle between Reinschrift and Handschrift; medium and expanded: a menu.
    placement: everywhere('bar'),
    visibleWhen: reading,
  }),
  action({
    id: 'nav.contents',
    label: both(m.action_contents, {}),
    icon: 'list-tree',
    shortcut: 'O',
    scope: 'course',
    frequency: 'L',
    priority: 4,
    placement: { c: 'bar', m: 'menu', e: 'menu' },
    visibleWhen: reading,
  }),
  action({
    id: 'find.open',
    label: both(m.action_search, {}),
    icon: 'search',
    shortcut: 'Mod+K',
    scope: 'course',
    // Every lecture on a phone, weekly elsewhere (plan: "L am Handy, sonst W").
    frequency: (ctx) => (ctx.width === 'compact' ? 'L' : 'W'),
    priority: 4,
    placement: { c: 'bar', m: 'menu', e: 'menu' },
    visibleWhen: reading,
  }),
  action({
    id: 'photo.board',
    label: both(m.action_board_photo, {}),
    icon: 'camera',
    scope: 'lecture',
    frequency: 'L',
    priority: 4,
    // Phones only in the bar; elsewhere inside the + sheet.
    placement: { c: 'bar', m: 'menu', e: 'menu' },
    visibleWhen: (ctx) => reading(ctx) && !ctx.readOnly,
  }),
  action({
    id: 'mode.write',
    label: both(m.action_write, {}),
    icon: 'pen-line',
    shortcut: 'W',
    scope: 'device',
    frequency: 'L',
    priority: 2,
    placement: { c: 'bar', m: 'none', e: 'none' },
    visibleWhen: (ctx) => canWrite(ctx) && ctx.mode !== 'write',
  }),
  action({
    id: 'mode.done',
    label: both(m.action_write_done, {}),
    icon: 'check',
    shortcut: 'Escape',
    scope: 'device',
    frequency: 'L',
    priority: 1,
    placement: { c: 'bar', m: 'none', e: 'none' },
    visibleWhen: (ctx) => canWrite(ctx) && ctx.mode === 'write',
  }),
  action({
    id: 'more.open',
    label: both(m.action_more, {}),
    icon: 'ellipsis-vertical',
    scope: 'app',
    frequency: 'L',
    priority: 1,
    placement: everywhere('bar'),
    visibleWhen: inEditor,
  }),

  // Selection toolbar (at most 6) and the menus behind it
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
    id: 'sel.readas',
    label: both(m.action_read_as, {}),
    icon: 'scan-text',
    scope: 'selection',
    frequency: 'L',
    priority: 5,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'sel.mark',
    label: both(m.action_mark, {}),
    icon: 'star',
    shortcut: 'M',
    scope: 'block',
    frequency: 'L',
    priority: 5,
    placement: everywhere('context'),
    visibleWhen: inEditor,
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
    id: 'sel.delete',
    label: both(m.action_delete, {}),
    icon: 'trash',
    shortcut: 'Delete',
    scope: 'selection',
    frequency: 'L',
    priority: 5,
    placement: everywhere('context'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'sel.more',
    label: both(m.action_more, {}),
    icon: 'ellipsis-vertical',
    scope: 'selection',
    frequency: 'L',
    priority: 5,
    placement: everywhere('context'),
    visibleWhen: inEditor,
  }),
  action({
    id: 'sel.straighten',
    label: both(m.action_straighten, {}),
    icon: 'shapes',
    scope: 'selection',
    frequency: 'W',
    priority: 6,
    placement: everywhere('menu'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'sel.move',
    label: both(m.action_move_to_page, {}),
    icon: 'file-input',
    scope: 'selection',
    frequency: 'W',
    priority: 6,
    placement: everywhere('menu'),
    visibleWhen: canWrite,
  }),
  action({
    id: 'edit.paste',
    label: both(m.action_edit_paste, {}),
    icon: 'clipboard-paste',
    shortcut: 'Mod+V',
    scope: 'page',
    frequency: 'L',
    priority: 5,
    // Long-press or right-click menu on the paper.
    placement: everywhere('context'),
    visibleWhen: canWrite,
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

  // Exercise sheet: "Abgeben" in the sheet header on the paper (content)
  action({
    id: 'sheet.handin',
    label: both(m.action_hand_in, {}),
    scope: 'lecture',
    frequency: (ctx) => (ctx.screen === 'sheet' ? 'L' : 'W'),
    priority: 3,
    placement: everywhere('content'),
    visibleWhen: (ctx) => ctx.screen === 'sheet' && !ctx.readOnly,
  }),

  // Study (Karten lernen): the study bar in the thumb zone
  action({
    id: 'card.reveal',
    label: both(m.action_show_answer, {}),
    shortcut: 'Space',
    scope: 'card',
    frequency: 'M',
    priority: 1,
    placement: everywhere('bar'),
    visibleWhen: (ctx) => ctx.screen === 'study' && ctx.revealed !== true,
  }),
  action({
    id: 'card.rate.again',
    label: both(m.action_rate_again, {}),
    shortcut: '1',
    scope: 'card',
    frequency: 'M',
    priority: 1,
    placement: everywhere('bar'),
    visibleWhen: (ctx) => ctx.screen === 'study' && ctx.revealed === true,
  }),
  action({
    id: 'card.rate.good',
    label: both(m.action_rate_good, {}),
    shortcut: '2',
    scope: 'card',
    frequency: 'M',
    priority: 1,
    placement: everywhere('bar'),
    visibleWhen: (ctx) => ctx.screen === 'study' && ctx.revealed === true,
  }),

  // Library. The first start is the empty state inside the list frame (plan: "Erster Start").
  action({
    id: 'course.create',
    label: both(m.action_course_create, {}),
    icon: 'plus',
    scope: 'library',
    frequency: 'R',
    priority: 2,
    // Primary in the empty state; afterwards the last row of the start sheet.
    placement: (ctx) => everywhere(ctx.empty ? 'content' : 'menu'),
    visibleWhen: (ctx) => ctx.screen === 'library' && !ctx.readOnly,
  }),
  action({
    id: 'server.connect',
    label: both(m.action_server_connect, {}),
    icon: 'server',
    scope: 'device',
    frequency: 'R',
    priority: 3,
    // In the apps only: the web UI is already on the home server. Later in Einstellungen too.
    placement: everywhere('content'),
    visibleWhen: (ctx) => firstStart(ctx) && !ctx.webUi,
  }),
  action({
    id: 'import.v03',
    label: both(m.action_import_v03, {}),
    scope: 'library',
    frequency: 'R',
    priority: 4,
    placement: everywhere('content'),
    // Only when ~/Paigares exists on this device.
    visibleWhen: (ctx) => firstStart(ctx) && ctx.legacyNotes === true && !ctx.readOnly,
  }),
  action({
    id: 'example.open',
    label: both(m.action_example_open, {}),
    scope: 'library',
    frequency: 'R',
    priority: 5,
    placement: everywhere('content'),
    visibleWhen: firstStart,
  }),
];

/** The registry entry `id`; throws for an unknown id, so a typo fails the first test run. */
export function actionById(id: string, registry: readonly Action[] = REGISTRY): Action {
  const found = registry.find((a) => a.id === id);
  if (!found) throw new Error(`unknown action ${id}`);
  return found;
}
