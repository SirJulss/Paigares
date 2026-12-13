import json from '@paigares/design/themes.json';
import { describe, expect, it } from 'vitest';
import index from 'virtual:paigares/themes';
import { readThemePrefs, resolveTheme, type ThemeIndex } from './theme';

const themes: ThemeIndex = index;

describe('the theme index', () => {
  it('lists the variants of @paigares/design with the house theme as default', () => {
    expect(themes.defaults).toEqual(json.default);
    expect(themes.variants.map((v) => v.id)).toEqual(json.variants.map((v) => v.id));
    expect(themes.variants.map((v) => v.tone)).toEqual(json.variants.map((v) => v.tone));
    expect(themes.defaults).toEqual({ light: 'paigares-light', dark: 'paigares-dark' });
  });

  it('carries no colours', () => {
    expect(JSON.stringify(themes)).not.toMatch(/#[0-9a-f]{6}/i);
  });
});

describe('resolveTheme', () => {
  it('follows the system by default', () => {
    expect(resolveTheme({}, false, themes)).toBe('paigares-light');
    expect(resolveTheme({}, true, themes)).toBe('paigares-dark');
  });

  it('uses the chosen light and dark themes', () => {
    const prefs = { light: 'catppuccin-latte', dark: 'gruvbox-dark' };
    expect(resolveTheme(prefs, false, themes)).toBe('catppuccin-latte');
    expect(resolveTheme(prefs, true, themes)).toBe('gruvbox-dark');
  });

  it('lets Hell and Dunkel override the system', () => {
    expect(resolveTheme({ appearance: 'dark', dark: 'nord' }, false, themes)).toBe('nord');
    expect(resolveTheme({ appearance: 'light' }, true, themes)).toBe('paigares-light');
  });

  it('falls back when a stored theme is unknown or has the wrong tone', () => {
    expect(resolveTheme({ light: 'solarized-light' }, false, themes)).toBe('paigares-light');
    expect(resolveTheme({ dark: 'catppuccin-latte' }, true, themes)).toBe('paigares-dark');
  });
});

describe('readThemePrefs', () => {
  it('reads a stored choice and ignores anything else', () => {
    expect(readThemePrefs('{"appearance":"dark","dark":"nord","x":1}')).toEqual({
      appearance: 'dark',
      dark: 'nord',
    });
    expect(readThemePrefs('{"appearance":"blue"}')).toEqual({});
    expect(readThemePrefs('not json')).toEqual({});
    expect(readThemePrefs(null)).toEqual({});
  });
});
