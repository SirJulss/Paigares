import { describe, expect, it } from 'vitest';
import { widthClassOf } from './width';

describe('widthClassOf', () => {
  it('maps the plan’s reference sizes', () => {
    expect(widthClassOf(360, 800)).toBe('compact');
    expect(widthClassOf(412, 915)).toBe('compact');
    expect(widthClassOf(800, 1280)).toBe('medium');
    expect(widthClassOf(1280, 800)).toBe('expanded');
    expect(widthClassOf(1920, 1080)).toBe('expanded');
  });

  it('treats a phone held sideways as compact by its height', () => {
    expect(widthClassOf(915, 412)).toBe('compact');
    expect(widthClassOf(915, 480)).toBe('expanded');
  });

  it('switches exactly at 600 and 840', () => {
    expect(widthClassOf(599, 900)).toBe('compact');
    expect(widthClassOf(600, 900)).toBe('medium');
    expect(widthClassOf(839, 900)).toBe('medium');
    expect(widthClassOf(840, 900)).toBe('expanded');
  });
});
