// The action registry (plan, Oberfläche: "Aktionsregister"). One list in @paigares/ui generates
// the bars, menus, the command palette, the shortcut list, tooltips and the data-action attributes
// the beauty round measures. Fields as in the plan: id, label {de, en}, icon, shortcut, scope,
// frequency, priority, placement {c, m, e}, run, enabled, visibleWhen.

import type { Frequency } from '@paigares/api';
import type { WidthClass } from '../lib/width';
import type { IconName } from './icons';

export type { Frequency, IconName, WidthClass };

/** A label in both UI languages. */
export interface Localized {
  de: string;
  en: string;
}

/**
 * Where an action lives at one width (ux-design §4 codes in brackets).
 *
 * Visible at rest and counted against the budget (plan, Zählregel: every focusable or tappable
 * element at rest counts):
 * - `bar` (B): the screen's bar;
 * - `slot`: the reserved slot (Redo), visible once it has something to do;
 * - `header`: the screen's header row;
 * - `content`: a control inside the page or list area, for example the actions of an empty state
 *   or "Abgeben" on an exercise sheet.
 *
 * Visible at rest but not counted, because the plan's rule exempts it: `row`, a list row (ink and
 * typeset blocks are not actions). Rows still take part in the duplicate-route check.
 *
 * Not visible at rest: `context` (C: selection toolbar, block sheet, popover), `menu` (S: ⋮,
 * Ansicht, +, a preset sheet), `palette` (P: command palette and keyboard only), `gesture` (G),
 * `none` (–).
 */
export type Place =
  | 'bar'
  | 'slot'
  | 'header'
  | 'content'
  | 'row'
  | 'context'
  | 'menu'
  | 'palette'
  | 'gesture'
  | 'none';

/** Placement per width class: compact, medium, expanded. */
export interface Placement {
  c: Place;
  m: Place;
  e: Place;
}

/** The screens of the plan's screen table. */
export type ScreenId =
  | 'library'
  | 'course'
  | 'editor'
  | 'sheet'
  | 'search'
  | 'review'
  | 'study'
  | 'photo'
  | 'export'
  | 'share'
  | 'settings'
  | 'pair'
  | 'trash';

/** What an action may depend on: the screen, the width and the state of the screen. */
export interface ActionContext {
  screen: ScreenId;
  width: WidthClass;
  /** Compact editor: reading (the phone's default) or writing. */
  mode?: 'read' | 'write';
  /** The list of the screen is empty, for example the library at the first start. */
  empty?: boolean;
  /** Undo was used, so Redo fills its reserved slot. */
  canRedo?: boolean;
  /** The person may only view: a viewer role, or the web UI in view mode. */
  readOnly?: boolean;
  /** The UI runs as the home server's web UI in a browser, not inside an app. */
  webUi?: boolean;
  /** Notes of Paigares 0.3 exist on this device (~/Paigares). */
  legacyNotes?: boolean;
  /** Study: the answer of the current card is shown. */
  revealed?: boolean;
  /** Kurs: the newest lecture is from today, so the main action goes on with it. */
  today?: boolean;
  /** The list of the screen has items (trash: Papierkorb leeren). */
  hasItems?: boolean;
  /** Editor: strokes were copied, so Einfügen has something to paste. */
  hasClipboard?: boolean;
  /** Verbinden: the home server answered who it is, so the button connects. */
  identified?: boolean;
  /** Verbinden: the device is connected (the form's last state). */
  paired?: boolean;
  /**
   * Editor: the Reinschrift panel (docs/screens/latex-panel.md). `open` is Beides, `full` its
   * Vollbild, `sheet` the full-screen sheet of compact and narrow medium windows (no Vollbild
   * there); absent while it is closed (Handschrift).
   */
  panel?: 'open' | 'full' | 'sheet';
}

/**
 * Where focus has to be for a key without a modifier to act (editor.md, "Keyboard map"): on the
 * page (anywhere outside the Reinschrift panel) or in the panel. Keys with Mod or Alt act
 * everywhere, and no key without a modifier acts in a text field.
 */
export type KeyScope = 'page' | 'panel';

/** A value, or a function of the context for values that differ by screen or state. */
export type Resolvable<T> = T | ((ctx: ActionContext) => T);

/** What an action works on; the ⋮ menu groups its items by scope. */
export type Scope =
  'app' | 'device' | 'library' | 'course' | 'lecture' | 'page' | 'selection' | 'block' | 'card';

export interface Action {
  /** Stable id, also the `data-action` attribute: `edit.undo`, `pen.1`. */
  id: string;
  /** Verb-first label in both languages; the tooltip and the accessible name use it. */
  label: Localized;
  /** A Lucide icon. Text-only actions (empty states, rating buttons) have none. */
  icon?: IconName;
  /** Platform-neutral: `Mod` is Ctrl, or ⌘ on macOS. Single letters work while the page has focus. */
  shortcut?: string;
  /** Where a shortcut without a modifier acts; the page by default ({@link KeyScope}). */
  keys?: readonly KeyScope[];
  scope: Scope;
  /** How often it is used. A function where it differs by screen (Suchen is L on phones). */
  frequency: Resolvable<Frequency>;
  /** Overflow order when a bar does not fit: higher numbers move into ⋮ first. */
  priority: number;
  placement: Resolvable<Placement>;
  run: (ctx: ActionContext) => void | Promise<void>;
  /** Whether it can run now. Prefer explaining a blocked action over disabling it (ux-design §8.13). */
  enabled?: (ctx: ActionContext) => boolean;
  /** Whether it exists in this context at all. Defaults to always. */
  visibleWhen?: (ctx: ActionContext) => boolean;
}

/** A state of a screen at rest that the budget check covers. */
export interface RestState {
  name: string;
  ctx: ActionContext;
}

/** Whether a shortcut has no modifier, so it acts only in its {@link KeyScope}s. */
export function plainKey(shortcut: string): boolean {
  return !/(^|\+)(Mod|Alt)\+/.test(shortcut);
}

/** The key scopes of an action's shortcut: the page unless it says otherwise. */
export function keyScopes(action: Action): readonly KeyScope[] {
  return action.keys ?? ['page'];
}

/** Resolves a {@link Resolvable} for a context. */
export function resolve<T>(value: Resolvable<T>, ctx: ActionContext): T {
  return typeof value === 'function' ? (value as (ctx: ActionContext) => T)(ctx) : value;
}

/** The place of an action in a context, or `none` when it does not exist there. */
export function placeOf(action: Action, ctx: ActionContext): Place {
  if (action.visibleWhen && !action.visibleWhen(ctx)) return 'none';
  const placement = resolve(action.placement, ctx);
  return ctx.width === 'compact' ? placement.c : ctx.width === 'medium' ? placement.m : placement.e;
}

/** The same place at every width. */
export function everywhere(place: Place): Placement {
  return { c: place, m: place, e: place };
}
