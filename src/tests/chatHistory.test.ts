import {describe,expect,it} from 'vitest';
import {splitHistory,VOICE_DAYS} from '../chat/chatClient';

describe('chat history groups',()=>{
 it('lists voice requests apart from typed chats',()=>{
  const list=[{id:'a',title:'Plan',updated:3},{id:'b',title:'What is X',updated:2,kind:'voice'},{id:'c',title:'Notes',updated:1,kind:''}];
  const {chats,voice}=splitHistory(list);
  expect(chats.map(c=>c.id)).toEqual(['a','c']);
  expect(voice.map(c=>c.id)).toEqual(['b']);
  expect(VOICE_DAYS).toBe(7);
 });
});
