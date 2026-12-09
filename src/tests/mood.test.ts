import {describe,expect,it} from 'vitest';
import {MoodActing,ambientInterval,batteryLow,decideMood,nextMoodBoundary,timeMood,type MoodDecision} from '../desktop/mood';
import type {Mood} from '../character/characterTypes';

const input=(hour:number,extra:Partial<Parameters<typeof decideMood>[0]>={})=>({enabled:true,hour,onBattery:false,batteryPercent:null,...extra});

describe('time of day mood',()=>{
 it('maps every hour boundary',()=>{
  expect([22,23,0,4].map(timeMood)).toEqual(['calm','sleepy','sleepy','sleepy']);
  expect([5,6,10,11,17,18].map(timeMood)).toEqual(['neutral','bright','bright','neutral','neutral','calm']);
 });
 it('uses existing idle moods and expressions',()=>{
  expect(decideMood(input(2))).toMatchObject({mood:'sleepy',idle:'sleepy',ambient:{expression:'sleepy'}});
  expect(decideMood(input(8))).toMatchObject({mood:'bright',idle:'happy',ambient:{expression:'grin'}});
  expect(decideMood(input(20))).toMatchObject({mood:'calm',idle:'neutral',ambient:null});
  expect(decideMood(input(14)).mood).toBe('neutral');
 });
 it('schedules the next boundary, crossing midnight',()=>{
  expect(nextMoodBoundary(new Date(2026,11,8,7,30)).getHours()).toBe(11);
  expect(nextMoodBoundary(new Date(2026,11,8,11,0)).getHours()).toBe(18);
  const late=nextMoodBoundary(new Date(2026,11,8,23,10));
  expect([late.getDate(),late.getHours()]).toEqual([9,5]);
 });
});

describe('battery and priority',()=>{
 it('is low only on battery at or below 20%',()=>{
  expect(batteryLow({onBattery:true,batteryPercent:20})).toBe(true);
  expect(batteryLow({onBattery:true,batteryPercent:21})).toBe(false);
  expect(batteryLow({onBattery:false,batteryPercent:5})).toBe(false);
  expect(batteryLow({onBattery:true,batteryPercent:null})).toBe(false);
 });
 it('low battery outranks night, night outranks weather, disabled is neutral',()=>{
  expect(decideMood(input(1,{onBattery:true,batteryPercent:10})).mood).toBe('tired');
  expect(decideMood(input(1,{weather:'clear'})).mood).toBe('sleepy');
  expect(decideMood(input(14,{weather:'clear'})).mood).toBe('bright');
  expect(decideMood(input(8,{weather:'rain'})).mood).toBe('calm');
  expect(decideMood(input(14,{weather:null})).mood).toBe('neutral');
  expect(decideMood({...input(1,{onBattery:true,batteryPercent:5}),enabled:false}).mood).toBe('neutral');
 });
});

function acting(state:{act?:boolean;quiet?:boolean;reduced?:boolean;busy?:boolean}={}){
 let now=0;const idle:Mood[]=[],applied:[string,number,boolean][]=[];
 const mood=new MoodActing({setIdle:m=>idle.push(m),apply:(e,s,v)=>{if(state.busy)return false;applied.push([e,s,v]);return true;},now:()=>now,
  canAct:()=>state.act!==false,canSound:()=>true,reducedMotion:()=>state.reduced===true,personality:()=>state.quiet?'quiet':'balanced',random:()=>.5});
 return {mood,idle,applied,advance:(s:number)=>{now+=s;}};
}

describe('mood acting',()=>{
 it('reacts once when charging after a low battery',()=>{
  const t=acting();t.mood.battery({onBattery:true,batteryPercent:15},true);t.mood.battery({onBattery:false,batteryPercent:16},true);
  t.mood.update();t.mood.update();
  expect(t.applied).toEqual([['happy',1,true]]);
  t.mood.battery({onBattery:false,batteryPercent:17},true);t.mood.update();
  expect(t.applied.length).toBe(1);
 });
 it('never reacts to charging without a prior low, and Quiet stays silent',()=>{
  const t=acting({quiet:true});t.mood.battery({onBattery:true,batteryPercent:60},true);t.mood.battery({onBattery:false,batteryPercent:60},true);t.mood.update();
  expect(t.applied).toEqual([]);
  t.mood.battery({onBattery:true,batteryPercent:8},true);t.mood.battery({onBattery:false,batteryPercent:8},true);t.mood.update();
  expect(t.applied).toEqual([['happy',1,false]]);
 });
 it('drops a pending reaction while inactive and keeps idle neutral',()=>{
  const state={act:false},t=acting(state);t.mood.set(decideMood(input(2)));
  t.mood.battery({onBattery:true,batteryPercent:5},true);t.mood.battery({onBattery:false,batteryPercent:5},true);
  t.advance(31);t.mood.update();state.act=true;t.mood.update();
  expect(t.applied).toEqual([]);expect(t.idle[0]).toBe('neutral');expect(t.idle.at(-1)).toBe('sleepy');
 });
 it('plays ambient beats on a personality cadence, retries when busy, skips reduced motion',()=>{
  const state={busy:true,reduced:false},t=acting(state),night:MoodDecision=decideMood(input(1));t.mood.set(night);
  t.advance(ambientInterval(240,'balanced')*.5-1);t.mood.update();expect(t.applied).toEqual([]);
  t.advance(2);t.mood.update();expect(t.applied).toEqual([]);
  state.busy=false;t.advance(19);t.mood.update();expect(t.applied).toEqual([]);
  t.advance(2);t.mood.update();expect(t.applied).toEqual([['sleepy',.85,false]]);
  state.reduced=true;t.advance(1000);t.mood.update();expect(t.applied.length).toBe(1);
 });
});
