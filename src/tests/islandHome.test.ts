import {describe,expect,it} from 'vitest';
import {glanceTiles,homeNow,timerTile,validMinutes} from '../desktop/islandHome';
import {idlePomodoro} from '../desktop/pomodoro';
import type {Notice} from '../desktop/contextClient';

const notice=(id:number,over:Partial<Notice>={}):Notice=>({id,title:`n${id}`,detail:'',source:'App',createdAt:id*1000,read:false,reminder:false,...over});

describe('island Home "Now" line',()=>{
 it('is hidden when nothing is unread',()=>{
  expect(homeNow(null)).toBeNull();
  expect(homeNow({items:[],unread:0})).toBeNull();
  expect(homeNow({items:[notice(1,{read:true}),notice(2,{read:true,reminder:true})],unread:0})).toBeNull();
 });
 it('shows the newest unread notification and counts the rest',()=>{
  const now=homeNow({items:[notice(3),notice(5),notice(4,{read:true})],unread:2});
  expect(now).toMatchObject({kind:'notice',more:1});
  expect(now?.notice.id).toBe(5);
 });
 it('lets a due reminder win over newer notifications',()=>{
  const now=homeNow({items:[notice(9),notice(2,{reminder:true}),notice(8)],unread:3});
  expect(now).toMatchObject({kind:'reminder',more:2});
  expect(now?.notice.id).toBe(2);
 });
 it('trusts the native unread total when the list is truncated',()=>{
  expect(homeNow({items:[notice(1)],unread:7})?.more).toBe(6);
 });
});

describe('island Timer tile',()=>{
 const countdown={label:'10-minute timer',targetMs:70_000};
 it('is idle with nothing running',()=>{
  expect(timerTile(idlePomodoro(),null,0)).toEqual({kind:'idle'});
  expect(timerTile(null,null,0)).toEqual({kind:'idle'});
 });
 it('shows a running countdown, never below zero',()=>{
  expect(timerTile(idlePomodoro(),countdown,10_000)).toEqual({kind:'countdown',label:'10-minute timer',remainingMs:60_000});
  expect(timerTile(null,countdown,99_000)).toMatchObject({remainingMs:0});
 });
 it('prefers a running focus cycle and mentions the countdown',()=>{
  const focus={...idlePomodoro(),phase:'work' as const,endsAt:25_000};
  expect(timerTile(focus,countdown,10_000)).toMatchObject({kind:'focus',label:'Focus',remainingMs:15_000,timed:true,also:60_000});
  expect(timerTile({...focus,endsAt:null,remainingMs:4_000,paused:true},null,0)).toMatchObject({paused:true,remainingMs:4_000,also:null});
 });
 it('treats "break over" as waiting, not timed',()=>{
  expect(timerTile({...idlePomodoro(),phase:'ready'},null,0)).toMatchObject({kind:'focus',timed:false,remainingMs:null});
 });
 it('validates custom minutes like native',()=>{
  expect([0,1,1440,1441,Number.NaN].map(validMinutes)).toEqual([false,true,true,false,false]);
 });
});

describe('island glance row',()=>{
 const all={widgetWeather:true,widgetSystem:true,widgetCountdown:true};
 it('keeps enabled tiles in order',()=>{
  expect(glanceTiles(all,{kind:'idle'})).toEqual(['weather','system','timer']);
  expect(glanceTiles({...all,widgetSystem:false},{kind:'idle'})).toEqual(['weather','timer']);
 });
 it('always shows a running timer, even when its tile is off',()=>{
  const off={widgetWeather:false,widgetSystem:false,widgetCountdown:false};
  expect(glanceTiles(off,{kind:'idle'})).toEqual([]);
  expect(glanceTiles(off,{kind:'countdown',label:'x',remainingMs:1})).toEqual(['timer']);
 });
});
