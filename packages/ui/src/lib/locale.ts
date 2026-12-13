// The UI language: German or English (plan, Oberfläche). An explicit choice in the settings wins;
// otherwise the system's languages decide, and every other system gets English.

import {
  defineCustomClientStrategy,
  getLocale,
  isLocale,
  overwriteGetLocale,
  type Locale,
} from '@paigares/i18n/runtime';

export type { Locale };

/** Where an explicit choice is kept until the private document's `prefs` arrive (M1). */
export const LOCALE_STORAGE_KEY = 'paigares.locale';

function storedChoice(): Locale | undefined {
  try {
    const value = localStorage.getItem(LOCALE_STORAGE_KEY);
    return value !== null && isLocale(value) ? value : undefined;
  } catch {
    return undefined;
  }
}

/**
 * Registers the explicit choice as the first source (see packages/i18n/scripts/compile.mjs),
 * resolves the language once and sets <html lang>. The settings screen (M1) stores a choice
 * under {@link LOCALE_STORAGE_KEY} and reloads; a language change is rare, and a reload
 * re-renders every text at once.
 */
export function startLocale(root: HTMLElement = document.documentElement): Locale {
  defineCustomClientStrategy('custom-choice', {
    getLocale: storedChoice,
    // Paraglide reports the detected locale here on first use; storing it would turn the system
    // language into a fixed choice, so nothing is stored.
    setLocale: () => {},
  });
  const locale = getLocale();
  // The language only changes with a reload, so message calls read it directly instead of
  // walking the strategies (storage, navigator.languages) on every call.
  overwriteGetLocale(() => locale);
  root.lang = locale;
  return locale;
}
