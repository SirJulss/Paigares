import { describe, expect, it } from 'vitest';
import { formatBytes, formatDate, formatNumber } from './format';

// 6 December 2026, noon UTC, so every time zone sees the same day.
const SIXTH = Date.UTC(2026, 11, 6, 12);

describe('formatDate', () => {
  it('writes German days with two-digit day and month', () => {
    expect(formatDate(SIXTH, 'de')).toBe('06.12.2026');
  });

  it('names the month in English, so day and month cannot swap', () => {
    expect(formatDate(SIXTH, 'en')).toBe('6 Dec 2026');
    expect(formatDate(SIXTH, 'en')).not.toMatch(/\d+\/\d+\/\d+/);
  });
});

describe('formatNumber', () => {
  it('uses the decimal sign of the language', () => {
    expect(formatNumber(0.5, 'de')).toBe('0,5');
    expect(formatNumber(0.5, 'en')).toBe('0.5');
  });
});

describe('formatBytes', () => {
  it('says sizes in decimal units with the locale’s decimal sign', () => {
    expect(formatBytes(2_680_000_000, 'de')).toBe('2,7 GB');
    expect(formatBytes(2_680_000_000, 'en')).toBe('2.7 GB');
    expect(formatBytes(640_000_000, 'de')).toBe('640 MB');
    expect(formatBytes(512, 'en')).toBe('512 B');
  });
});
