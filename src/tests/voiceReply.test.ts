import {describe,expect,it} from 'vitest';
import {fitsCompact,voiceReplyMs,voiceReplyView} from '../desktop/voiceReply';

// Same cases as native chat::answer tests: both sides must agree.
describe('voice answers',()=>{
 it('keeps short plain answers on the island',()=>{
  expect(fitsCompact("It's 3:45 PM.")).toBe(true);
  expect(fitsCompact('Paris is the capital of France. It has about 2.1 million people.')).toBe(true);
  expect(fitsCompact('Done! Volume is 40%. Anything else?')).toBe(true);
  expect(fitsCompact('Sure')).toBe(true);
  expect(fitsCompact('Version 2.5 is out... finally.')).toBe(true);
 });
 it('sends long or structured answers to the chat',()=>{
  expect(fitsCompact('word '.repeat(60))).toBe(false);
  expect(fitsCompact('One. Two. Three. Four.')).toBe(false);
  expect(fitsCompact('Try this:\n```\nls\n```')).toBe(false);
  expect(fitsCompact('Steps:\n1. Open it\n2. Click Save')).toBe(false);
  expect(fitsCompact('- milk\n- eggs')).toBe(false);
  expect(fitsCompact('| a | b |\n|---|---|')).toBe(false);
  expect(fitsCompact('# Title\nText')).toBe(false);
 });
 it('picks bubble, card or chat',()=>{
  expect(voiceReplyView('Volume is 40%.')).toBe('bubble');
  expect(voiceReplyView('Paris is the capital of France. It has about 2.1 million people, and the wider Paris region is home to about 12 million in total.')).toBe('card');
  expect(voiceReplyView('- a\n- b')).toBe('chat');
 });
 it('keeps short answers up long enough to read',()=>{
  expect(voiceReplyMs('ok')).toBe(6000);
  expect(voiceReplyMs('x'.repeat(1000))).toBe(20000);
 });
});
