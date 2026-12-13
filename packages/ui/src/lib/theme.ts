// Themes (plan, Designsystem). A theme is one `data-theme` attribute on <html>: themes.css holds
// one block of tokens per variant, so switching costs one attribute and, in the editor, one canvas
// redraw. The person picks System, Hell or Dunkel, plus one light and one dark theme; System
// follows the operating system's light or dark setting, live.

export type Tone = 'light' | 'dark';
export type Appearance = 'system' | Tone;

/** One theme variant as listed by @paigares/design. */
export interface ThemeVariant {
  id: string;
  family: string;
  name: { de: string; en: string };
  tone: Tone;
  /** Shown as "angepasst" in the picker: the resolver moved a colour to pass the contrast gate. */
  adjusted: boolean;
  /** Opacity per highlighter colour (themes.json); the ink engine needs it, CSS does not carry it. */
  highlighterAlpha?: Record<string, number>;
}

export interface ThemeIndex {
  defaults: Record<Tone, string>;
  variants: ThemeVariant[];
}

/** The person's choice. Missing fields mean the defaults. */
export interface ThemePrefs {
  appearance: Appearance;
  light: string;
  dark: string;
}

/** Where the choice is kept until the private document's `prefs` arrive with the core (M1). */
export const THEME_STORAGE_KEY = 'paigares.theme';

/** The theme to show. A stored id that no longer exists, or has the wrong tone, falls back. */
export function resolveTheme(
  prefs: Partial<ThemePrefs>,
  systemDark: boolean,
  index: ThemeIndex,
): string {
  const tone: Tone =
    prefs.appearance === 'light' || prefs.appearance === 'dark'
      ? prefs.appearance
      : systemDark
        ? 'dark'
        : 'light';
  const wanted = prefs[tone];
  const known = index.variants.some((v) => v.id === wanted && v.tone === tone);
  return known && wanted !== undefined ? wanted : index.defaults[tone];
}

/** Reads the stored choice; anything unreadable counts as no choice. */
export function readThemePrefs(raw: string | null): Partial<ThemePrefs> {
  if (raw === null) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== 'object' || value === null) return {};
    const v = value as Record<string, unknown>;
    const prefs: Partial<ThemePrefs> = {};
    if (v['appearance'] === 'system' || v['appearance'] === 'light' || v['appearance'] === 'dark') {
      prefs.appearance = v['appearance'];
    }
    if (typeof v['light'] === 'string') prefs.light = v['light'];
    if (typeof v['dark'] === 'string') prefs.dark = v['dark'];
    return prefs;
  } catch {
    return {};
  }
}

function storedPrefs(): Partial<ThemePrefs> {
  try {
    return readThemePrefs(localStorage.getItem(THEME_STORAGE_KEY));
  } catch {
    // Storage can be blocked (private browsing, a locked-down WebView): use the defaults.
    return {};
  }
}

/**
 * Applies the theme to `root` now and again whenever the system switches between light and dark
 * or another window changes the choice. Event-driven only: nothing runs while idle.
 */
export function startTheme(index: ThemeIndex, root: HTMLElement = document.documentElement) {
  const dark = matchMedia('(prefers-color-scheme: dark)');
  const apply = () => {
    root.dataset['theme'] = resolveTheme(storedPrefs(), dark.matches, index);
  };
  const onStorage = (e: StorageEvent) => {
    if (e.key === THEME_STORAGE_KEY) apply();
  };
  apply();
  dark.addEventListener('change', apply);
  addEventListener('storage', onStorage);
  return () => {
    dark.removeEventListener('change', apply);
    removeEventListener('storage', onStorage);
  };
}
