import {describe,expect,it} from 'vitest';
import {flameExpressions} from '../flame/flameDesign';
import {ONBOARDING_VERSION,clampStep,closedTour,isLastStep,shouldOfferTour,tourSteps,tourTransition} from '../desktop/onboarding';
import {addLike,withBirthdayMonth} from '../desktop/profileForm';
const gate={onboardingVersion:0,visible:true,peeked:false,paused:false,suspended:false,privacy:false};
describe('first-run tour',()=>{
 it('has seven steps from hello to done using existing expressions',()=>{
  expect(tourSteps.map(step=>step.id)).toEqual(['hello','about','chat','taskbar','widgets','privacy','done']);
  for(const step of tourSteps)expect(flameExpressions).toContain(step.expression);
 });
 it('keeps Back/Next inside the steps',()=>{
  expect(clampStep(-1)).toBe(0);
  expect(clampStep(99)).toBe(tourSteps.length-1);
  expect(clampStep(Number.NaN)).toBe(0);
  expect(isLastStep(tourSteps.length-1)).toBe(true);
  expect(isLastStep(2)).toBe(false);
 });
 it('opens once for new and upgrading users while Buzu is on screen',()=>{
  expect(shouldOfferTour(gate)).toBe(true);
  expect(shouldOfferTour({...gate,onboardingVersion:ONBOARDING_VERSION})).toBe(false);
  for(const key of ['peeked','paused','suspended','privacy'] as const)expect(shouldOfferTour({...gate,[key]:true})).toBe(false);
  expect(shouldOfferTour({...gate,visible:false})).toBe(false);
 });
});
describe('tour pause and resume',()=>{
 it('pauses on the current step without recording, then resumes there',()=>{
  const open=tourTransition(closedTour,{type:'open',step:0}).state;
  const paused=tourTransition({...open,step:2},{type:'pause',step:2});
  expect(paused).toEqual({state:{phase:'paused',step:2},record:false});
  const resumed=tourTransition(paused.state,{type:'resume'});
  expect(resumed).toEqual({state:{phase:'open',step:2},record:false});
 });
 it('records only when the tour is finished or skipped, including from the pill',()=>{
  const paused=tourTransition({phase:'open',step:4},{type:'pause',step:4}).state;
  expect(tourTransition(paused,{type:'finish'})).toEqual({state:closedTour,record:true});
  expect(tourTransition({phase:'open',step:6},{type:'finish'}).record).toBe(true);
  expect(tourTransition(closedTour,{type:'finish'}).record).toBe(false);
 });
 it('ignores pause/resume when there is nothing to pause or resume, and clamps steps',()=>{
  expect(tourTransition(closedTour,{type:'pause',step:3}).state).toEqual(closedTour);
  expect(tourTransition({phase:'open',step:1},{type:'resume'}).state).toEqual({phase:'open',step:1});
  expect(tourTransition({phase:'open',step:1},{type:'pause',step:99}).state.step).toBe(tourSteps.length-1);
  expect(tourTransition({phase:'paused',step:3},{type:'open'}).state).toEqual({phase:'open',step:0});
 });
});
describe('profile form helpers',()=>{
 it('adds trimmed unique likes up to twelve and keeps birthdays valid',()=>{
  expect(addLike(['Coffee'],'  coffee ')).toEqual(['Coffee']);
  expect(addLike([],'  long   walks ')).toEqual(['long walks']);
  expect(addLike(Array.from({length:12},(_,i)=>`x${i}`),'more')).toHaveLength(12);
  expect(withBirthdayMonth({month:1,day:31},2)).toEqual({month:2,day:29});
  expect(withBirthdayMonth({month:1,day:31},0)).toBeNull();
 });
});
