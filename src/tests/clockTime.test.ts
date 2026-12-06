import { describe, expect, it } from 'vitest';
import { clockTime } from '../desktop/clockTime';

describe('hourly clock display', () => {
  it('uses an English whole hour for midnight, noon and afternoon', () => {
    expect(clockTime(0)).toEqual({ time: '12:00', period: 'AM' });
    expect(clockTime(12)).toEqual({ time: '12:00', period: 'PM' });
    expect(clockTime(13)).toEqual({ time: '1:00', period: 'PM' });
  });
});
