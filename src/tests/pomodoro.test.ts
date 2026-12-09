import {describe,expect,it} from 'vitest';
import {idlePomodoro,nudgeText,phaseLabel,pomodoroLeft,pomodoroProblem,sessionDots,defaultPomodoro} from '../desktop/pomodoro';

describe('pomodoro helpers',()=>{
 it('reports time left while running or paused',()=>{
  const view={...idlePomodoro(),phase:'work' as const,endsAt:10_000};
  expect(pomodoroLeft(view,4_000)).toBe(6_000);
  expect(pomodoroLeft(view,20_000)).toBe(0);
  expect(pomodoroLeft({...view,endsAt:null,remainingMs:3_000},0)).toBe(3_000);
  expect(pomodoroLeft(idlePomodoro(),0)).toBeNull();
 });
 it('labels phases and counts sessions in the set',()=>{
  expect(phaseLabel('shortBreak')).toBe('Short break');
  expect(sessionDots({...idlePomodoro(),phase:'work',completed:0})).toBe('○○○○');
  expect(sessionDots({...idlePomodoro(),phase:'shortBreak',completed:2})).toBe('●●○○');
  expect(sessionDots({...idlePomodoro(),phase:'longBreak',completed:4})).toBe('●●●●');
  expect(sessionDots({...idlePomodoro(),phase:'work',completed:4})).toBe('○○○○');
 });
 it('writes gentle nudges',()=>{
  expect(nudgeText({kind:'break',phase:'shortBreak',minutes:5})).toContain('5 min');
  expect(nudgeText({kind:'break',phase:'longBreak',minutes:15})).toContain('long break');
  expect(nudgeText({kind:'focus',phase:'ready',minutes:null})).toContain('Ready');
 });
 it('validates settings like native code',()=>{
  expect(pomodoroProblem(defaultPomodoro)).toBe('');
  expect(pomodoroProblem({...defaultPomodoro,work:0})).not.toBe('');
  expect(pomodoroProblem({...defaultPomodoro,longEvery:1})).not.toBe('');
 });
});
