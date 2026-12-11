import {describe,expect,it} from 'vitest';
import island from '../desktop/island.css?raw';
import chat from '../chat/chat.css?raw';

describe('island cursor',()=>{
 it('a disabled control never shows the busy spinner',()=>{
  // An empty composer disables Send; a wait cursor there looked like Buzu was still working.
  for(const css of [island,chat])expect(css).not.toMatch(/cursor:\s*(wait|progress)/);
 });
});
