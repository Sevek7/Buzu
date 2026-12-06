import {afterEach,describe,expect,it,vi} from 'vitest';
import {IslandEntrance,entranceDuration} from '../desktop/islandEntrance';

afterEach(()=>vi.useRealTimers());
describe('finite launch entrance',()=>{
 it('plays once, settles on animation completion and leaves no timer behind',()=>{
  vi.useFakeTimers();const changed=vi.fn(),entrance=new IslandEntrance(changed);
  expect(entrance.start(true)).toBe(true);expect(changed.mock.calls).toEqual([['playing']]);
  vi.advanceTimersByTime(entranceDuration-1);expect(changed).toHaveBeenCalledTimes(1);
  entrance.finish();expect(changed.mock.calls).toEqual([['playing'],['done']]);expect(vi.getTimerCount()).toBe(0);
  expect(entrance.start(true)).toBe(false);entrance.finish();expect(changed).toHaveBeenCalledTimes(2);
 });
 it('falls back to the normal island if animationend is missing',()=>{
  vi.useFakeTimers();const changed=vi.fn(),entrance=new IslandEntrance(changed);entrance.start(true);
  vi.advanceTimersByTime(entranceDuration+150);expect(changed.mock.calls).toEqual([['playing'],['done']]);expect(vi.getTimerCount()).toBe(0);
 });
 it('skips reduced-motion, private or unavailable starts without waiting or replaying later',()=>{
  vi.useFakeTimers();const changed=vi.fn(),entrance=new IslandEntrance(changed);
  expect(entrance.start(false)).toBe(false);expect(changed.mock.calls).toEqual([['done']]);expect(vi.getTimerCount()).toBe(0);
  expect(entrance.start(true)).toBe(false);
 });
 it('allows an explicit lifecycle cancellation before starting, without replaying later',()=>{
  vi.useFakeTimers();const changed=vi.fn(),entrance=new IslandEntrance(changed);entrance.finish();
  expect(entrance.start(true)).toBe(false);expect(changed.mock.calls).toEqual([['done']]);expect(vi.getTimerCount()).toBe(0);
 });
 it('cannot complete or restart after teardown',()=>{
  vi.useFakeTimers();const changed=vi.fn(),entrance=new IslandEntrance(changed);entrance.start(true);entrance.destroy();
  expect(vi.getTimerCount()).toBe(0);vi.advanceTimersByTime(10000);entrance.finish();expect(entrance.start(true)).toBe(false);
  expect(changed.mock.calls).toEqual([['playing']]);
 });
});
