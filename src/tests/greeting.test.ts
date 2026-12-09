import {describe,expect,it} from 'vitest';
import {greetingPeriod,greetingText} from '../desktop/greeting';
describe('island greeting',()=>{
 it('switches at each hour boundary',()=>{
  expect([4,5,11,12,16,17,21,22,0].map(greetingPeriod)).toEqual(['late','morning','morning','afternoon','afternoon','evening','evening','late','late']);
 });
 it('names the user only when a name exists',()=>{
  expect(greetingText({name:'Sevek',hour:8})).toBe('Good morning, Sevek!');
  expect(greetingText({name:'  ',hour:14})).toBe('Good afternoon!');
  expect(greetingText({name:null,hour:19})).toBe('Good evening!');
  expect(greetingText({name:'Sevek',hour:2})).toBe('Still up, Sevek?');
  expect(greetingText({hour:23})).toBe('Still up?');
 });
 it('puts a birthday first at any hour',()=>{
  expect(greetingText({name:'Sevek',hour:2,birthday:true})).toBe('Happy birthday, Sevek!');
  expect(greetingText({hour:9,birthday:true})).toBe('Happy birthday!');
 });
});
