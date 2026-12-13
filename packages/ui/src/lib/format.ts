// Dates and numbers through Intl (ux-design §9.6): de "15.12.2026", en in the locale's own form.

import type { Locale } from './locale';

const tag = (locale: Locale) => (locale === 'de' ? 'de-DE' : 'en-GB');

/** A day: 15.12.2026 or 15/12/2026. */
export function formatDate(ms: number, locale: Locale): string {
  return new Intl.DateTimeFormat(tag(locale), {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
  }).format(ms);
}

/** A number with the locale's decimal sign: 0,5 or 0.5. */
export function formatNumber(value: number, locale: Locale, digits = 1): string {
  return new Intl.NumberFormat(tag(locale), {
    maximumFractionDigits: digits,
    minimumFractionDigits: 0,
  }).format(value);
}
