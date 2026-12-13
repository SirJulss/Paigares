// Helpers the screens use to show registry actions: the label in the UI language, the menu item
// of an action, and the shortcut dispatcher of the window.

import type { MenuItem } from '../components/Menu.svelte';
import type { Locale } from '../lib/locale';
import { matches, typingIn } from '../lib/shortcut';
import { REGISTRY } from './registry';
import type { Action, ActionContext } from './types';
import { placeOf } from './types';

/** The registry label of `action` in `locale`. */
export function labelOf(action: Action, locale: Locale): string {
  return action.label[locale];
}

/** A menu item that runs the action in `ctx`. */
export function menuItem(
  action: Action,
  ctx: ActionContext,
  locale: Locale,
  extra: Partial<MenuItem> = {},
): MenuItem {
  return {
    id: action.id,
    label: labelOf(action, locale),
    icon: action.icon,
    shortcut: action.shortcut,
    run: () => void action.run(ctx),
    ...extra,
  };
}

/** The actions of `ids` that exist in `ctx` at `place`, in the given order. */
export function placed(ids: readonly string[], ctx: ActionContext, place: string): Action[] {
  return ids
    .map((id) => REGISTRY.find((a) => a.id === id))
    .filter((a): a is Action => a !== undefined && placeOf(a, ctx) === place);
}

/**
 * The action whose shortcut a key event is, if it exists in `ctx`. A single key without a
 * modifier never fires while a text field has focus (WCAG 2.1.4).
 */
export function shortcutAction(event: KeyboardEvent, ctx: ActionContext): Action | undefined {
  const plain = !event.ctrlKey && !event.metaKey && !event.altKey;
  if (plain && typingIn(event.target)) return undefined;
  if (!plain && typingIn(event.target) && /^[zcv]$/i.test(event.key)) return undefined;
  return REGISTRY.find(
    (a) => a.shortcut !== undefined && placeOf(a, ctx) !== 'none' && matches(event, a.shortcut),
  );
}
