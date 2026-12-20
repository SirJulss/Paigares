// Helpers the screens use to show registry actions: the label in the UI language, the menu item
// of an action, and the shortcut dispatcher of the window.

import type { MenuItem } from '../components/Menu.svelte';
import type { Locale } from '../lib/locale';
import { matches, typingIn } from '../lib/shortcut';
import { REGISTRY } from './registry';
import type { Action, ActionContext, KeyScope } from './types';
import { keyScopes, placeOf, plainKey } from './types';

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

/** The key scope focus is in: the Reinschrift panel marks itself, everything else is the page. */
export function focusScope(target: EventTarget | null): KeyScope {
  // Duck-typed: the registry tests run without a DOM.
  const closest = (target as Partial<Element> | null)?.closest;
  const scoped =
    typeof closest === 'function'
      ? (closest.call(target, '[data-key-scope]') as HTMLElement | null)
      : null;
  return scoped?.dataset['keyScope'] === 'panel' ? 'panel' : 'page';
}

/**
 * The action whose shortcut a key event is, if it exists in `ctx`. A single key without a
 * modifier never fires while a text field has focus (WCAG 2.1.4), and only in its key scope:
 * 1 and E on the page are the Stift and the Radierer, in the panel they are the panel's.
 */
export function shortcutAction(event: KeyboardEvent, ctx: ActionContext): Action | undefined {
  const plain = !event.ctrlKey && !event.metaKey && !event.altKey;
  if (plain && typingIn(event.target)) return undefined;
  if (!plain && typingIn(event.target) && /^[zcv]$/i.test(event.key)) return undefined;
  const scope = focusScope(event.target);
  return REGISTRY.find(
    (a) =>
      a.shortcut !== undefined &&
      placeOf(a, ctx) !== 'none' &&
      (!plainKey(a.shortcut) || keyScopes(a).includes(scope)) &&
      matches(event, a.shortcut),
  );
}
