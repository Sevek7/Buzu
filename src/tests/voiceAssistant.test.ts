import {describe,expect,it} from 'vitest';
import {addDenied,splitDenied,sensitivityOptions,wakeSummary} from '../desktop/voiceAssistant';
const status={enabled:true,listening:false,reason:'',error:'',testing:false};
describe('Hey Buzu settings',()=>{
 it('says plainly whether the microphone is listening and why it is paused',()=>{
  expect(wakeSummary({...status,listening:true},true)).toContain('microphone is in use');
  expect(wakeSummary({...status,reason:'Privacy Shield is on'},true)).toBe('Paused · Privacy Shield is on');
  expect(wakeSummary({...status,enabled:false},false)).toContain('getting the wake word model ready');
  expect(wakeSummary({...status,enabled:false},true)).toBe('Off');
  expect(wakeSummary({...status,error:'The microphone stopped'},true)).toBe('The microphone stopped');
  expect(wakeSummary({...status,enabled:false,testing:true,listening:true},true)).toContain('say “Buzu”');
 });
 it('offers three sensitivities with Normal recommended',()=>{
  expect(sensitivityOptions.map(o=>o.value)).toEqual(['low','normal','high']);
  expect(sensitivityOptions.find(o=>o.value==='normal')?.help).toBe('Recommended.');
 });
 it('keeps the blocked list trimmed, lowercase, unique and bounded',()=>{
  expect(addDenied(['bank'],'  Bank ')).toEqual(['bank']);
  expect(addDenied([],' KeePass.EXE ')).toEqual(['keepass.exe']);
  expect(addDenied([],'   ')).toEqual([]);
  expect(addDenied(Array.from({length:40},(_,i)=>`a${i}`),'more')).toHaveLength(40);
 });
});

it('the block list shows apps and title words as separate groups', () => {
  expect(splitDenied(['keepass.exe','bank','1password.exe','wallet'])).toEqual({apps:['keepass.exe','1password.exe'],words:['bank','wallet']});
  expect(splitDenied([])).toEqual({apps:[],words:[]});
});
