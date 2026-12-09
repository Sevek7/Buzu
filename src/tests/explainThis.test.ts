import {describe,it,expect} from 'vitest';
import {ChatRequest,explainCancelled,type ChatTransport} from '../chat/chatClient';
import {bigEnough,snipRect} from '../desktop/snipGeometry';
describe('Explain this',()=>{
 it('normalizes and clamps a drawn area in either direction',()=>{
  expect(snipRect(300,200,100,50,1920,1080)).toEqual({x:100,y:50,width:200,height:150});
  expect(snipRect(-20,10,5000,-40,800,600)).toEqual({x:0,y:0,width:800,height:10});
  expect(bigEnough(snipRect(10,10,20,40,800,600))).toBe(false);
  expect(bigEnough(snipRect(10,10,26,26,800,600))).toBe(true);
 });
 it('asks native to draw only when requested, and treats an undrawn area as no error',async()=>{
  const sent:Record<string,unknown>[]=[];
  const transport:ChatTransport={subscribe:async()=>()=>{},call:async<T>(_:string,args?:Record<string,unknown>)=>{sent.push(args??{});return {id:'c',messages:[]} as T}};
  const request=new ChatRequest(transport,()=>{});
  await request.start('c','Explain this',undefined,true);
  await request.start('c','hello');
  expect(sent[0].explain).toBe(true);
  expect('explain' in sent[1]).toBe(false);
  expect(explainCancelled(new Error('Cancelled'))).toBe(true);
  expect(explainCancelled('No area was chosen')).toBe(true);
  expect(explainCancelled('Privacy Shield is on')).toBe(false);
 });
});
