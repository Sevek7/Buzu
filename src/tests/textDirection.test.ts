import { describe, expect, it } from 'vitest';
import { textDirection } from '../desktop/textDirection';

describe('textDirection', () => {
  it('reads the first strong letter', () => {
    expect(textDirection('شريف وهجرس في ورطة - الحلقة الكاملة')).toBe('rtl');
    expect(textDirection('Midnight City')).toBe('ltr');
    expect(textDirection('2024 · شريف')).toBe('rtl');
    expect(textDirection('M83 – أغنية')).toBe('ltr');
    expect(textDirection('שלום')).toBe('rtl');
  });
  it('treats neutral text as left-to-right', () => {
    expect(textDirection('')).toBe('ltr');
    expect(textDirection('123 – 456')).toBe('ltr');
  });
});
