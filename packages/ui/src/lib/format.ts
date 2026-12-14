// Dates and numbers through Intl (ux-design §9.6). German writes the day as "06.12.2026"; English
// names the month ("6 Dec 2026"), because 06/12/2026 reads as 6 December in Britain and as 12 June
// in the United States. Dates are prose: callers set them in the UI face with its default
// (proportional) figures; tabular figures are only for counters that change in place (plan,
// Designsystem: "Zähler mit Tabellenziffern").

import type { Locale } from './locale';

const tag = (locale: Locale) => (locale === 'de' ? 'de-DE' : 'en-GB');

const DATE: Readonly<Record<Locale, Intl.DateTimeFormatOptions>> = {
  de: { day: '2-digit', month: '2-digit', year: 'numeric' },
  en: { day: 'numeric', month: 'short', year: 'numeric' },
};

/** A day: "06.12.2026" or "6 Dec 2026". */
export function formatDate(ms: number, locale: Locale): string {
  return new Intl.DateTimeFormat(tag(locale), DATE[locale]).format(ms);
}

/** A number with the locale's decimal sign: 0,5 or 0.5. */
export function formatNumber(value: number, locale: Locale, digits = 1): string {
  return new Intl.NumberFormat(tag(locale), {
    maximumFractionDigits: digits,
    minimumFractionDigits: 0,
  }).format(value);
}
