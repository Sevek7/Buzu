import {describe,expect,it} from 'vitest';
import {checkinBubble,checkinOutcome,defaultCheckin,fromTime,toTime} from '../desktop/checkin';

describe('check-ins',()=>{
 it('are off by default with quiet hours at night',()=>{
  expect(defaultCheckin.enabled).toBe(false);
  expect(toTime(defaultCheckin.quietStart)).toBe('22:00');
  expect(toTime(defaultCheckin.quietEnd)).toBe('08:00');
 });
 it('round-trips times of day',()=>{
  expect(fromTime('07:45')).toBe(465);
  expect(toTime(465)).toBe('07:45');
  expect(fromTime('nope')).toBe(0);
 });
 it('explains each log outcome in plain words',()=>{
  expect(checkinOutcome('shown')).toBe('Buzu said');
  expect(checkinOutcome('held: quiet hours')).toBe('Stayed quiet (quiet hours)');
 });
 it('keeps the bubble to one bounded line',()=>{
  const bubble=checkinBubble(`a\n${'b'.repeat(300)}`);
  expect(bubble).not.toContain('\n');
  expect(bubble.length).toBeLessThanOrEqual(183);
 });
});
