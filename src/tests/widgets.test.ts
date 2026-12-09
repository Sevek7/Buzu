import {describe,expect,it} from 'vitest';
import {finishDelay,gigabytes,memoryPercent,remaining,temperature,weatherIcon,weatherKind,weatherLabel,weatherMood} from '../desktop/widgets';

describe('weather widget',()=>{
 it('maps WMO codes',()=>{
  expect([0,1,2,3,45,48,51,61,65,80,71,77,85,95,99].map(weatherKind)).toEqual(['clear','clear','partly','cloudy','fog','fog','drizzle','rain','rain','rain','snow','snow','snow','storm','storm']);
  expect(weatherLabel(0,true)).toBe('Sunny');expect(weatherLabel(0,false)).toBe('Clear');
  expect(weatherIcon(0,false)).toBe('🌙');
 });
 it('feeds the mood with precipitation before temperature',()=>{
  expect(weatherMood(null)).toBeNull();
  expect(weatherMood({code:0,temperature:20})).toBe('clear');
  expect(weatherMood({code:3,temperature:20})).toBe('cloudy');
  expect(weatherMood({code:0,temperature:32})).toBe('hot');
  expect(weatherMood({code:2,temperature:5})).toBe('cold');
  expect(weatherMood({code:63,temperature:35})).toBe('rain');
  expect(weatherMood({code:73,temperature:-2})).toBe('snow');
 });
 it('formats temperature units',()=>{
  expect(temperature(17.4,'c')).toBe('17°');expect(temperature(17.4,'f')).toBe('63°');expect(temperature(-0.4,'c')).toBe('0°');
 });
});

describe('system and countdown widgets',()=>{
 it('formats remaining time',()=>{
  expect(remaining(0)).toBe('00:00');expect(remaining(299_001)).toBe('05:00');
  expect(remaining(3_725_000)).toBe('1:02:05');expect(remaining(90_061_000)).toBe('1d 1h 01m');
 });
 it('formats memory',()=>{
  expect(gigabytes(8*1024**3)).toBe('8.0 GB');expect(gigabytes(16*1024**3)).toBe('16 GB');
  expect(memoryPercent({cpu:null,memoryUsed:4,memoryTotal:16})).toBe(25);expect(memoryPercent({cpu:1,memoryUsed:0,memoryTotal:0})).toBe(0);
 });
 it('caps the one-shot finish timer',()=>{
  expect(finishDelay(5000,1000)).toBe(4000);expect(finishDelay(0,1000)).toBe(0);expect(finishDelay(1e13,0)).toBe(2**31-1);
 });
});
