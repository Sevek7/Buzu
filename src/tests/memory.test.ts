import {describe,expect,it} from 'vitest';
import {memoryDate} from '../desktop/memory';

describe("Buzu's memory",()=>{
 it('dates memories in plain words',()=>{
  const now=new Date(2026,11,10,15).getTime();
  expect(memoryDate(new Date(2026,11,10,9).getTime(),now)).toBe('today');
  expect(memoryDate(new Date(2026,11,9,23).getTime(),now)).toBe('yesterday');
  expect(memoryDate(new Date(2026,10,1).getTime(),now)).not.toBe('today');
 });
});
