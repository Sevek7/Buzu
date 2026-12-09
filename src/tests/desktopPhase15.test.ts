import {describe,it,expect,vi} from 'vitest';
import {desktopDefaults,desktopFrameRate,ecoActive} from '../desktop/desktopState';
import {SettingsQueue,type SettingsPatch} from '../desktop/settingsSession';
import {exportSettings,importSettings,changedSettings} from '../desktop/settingsBackup';
import {findSections} from '../desktop/dashboardSections';
import {BuzuInteractionEngine} from '../interactions/BuzuInteractionEngine';

describe('portable preference backup',()=>{
 it('round trips all current portable choices without device, position, shortcut or secret fields',()=>{
  const s=desktopDefaults().settings;s.monitor='DISPLAY2';s.island.offsetX=-500;s.island.shortcut='Alt+F9';s.companion.colors.ninja='#25252b';
  s.dashboardTheme='frost';s.island.theme='copper';
  const text=exportSettings(s),values=importSettings(text);expect(values['companion.colors']).toEqual({ninja:'#25252b'});
  expect(values.dashboardTheme).toBe('frost');expect(values['island.theme']).toBe('copper');
  expect(changedSettings(s,values)).toEqual([]);
  for(const key of ['monitor','offsetX','offsetY','shortcut','DISPLAY2','secret'])expect(text).not.toContain(key);
 });
 it.each([
  '{','[]','null',JSON.stringify({format:'buzu-settings',version:99,values:{muted:true}}),
  JSON.stringify({format:'buzu-settings',version:1,values:{'api.key':'secret'}}),
  JSON.stringify({format:'buzu-settings',version:1,values:{'island.volume':-1}}),
  JSON.stringify({format:'buzu-settings',version:1,values:{dashboardTheme:'unknown'}}),
  JSON.stringify({format:'buzu-settings',version:1,values:{'fps':240}}),
  JSON.stringify({format:'buzu-settings',version:1,values:{'companion.privacy':'yes'}}),
  JSON.stringify({format:'buzu-settings',version:1,values:{'companion.colors':{ninja:'url(secret)'}}}),
  JSON.stringify({format:'buzu-settings',version:1,values:{'companion.colors':{bare:'#000000'}}}),
  JSON.stringify({format:'buzu-settings',version:1,values:{}}),
  ' '.repeat(524289)
 ])('rejects invalid packages before any state change',text=>{const s=desktopDefaults();const before=JSON.stringify(s);expect(()=>importSettings(text)).toThrow();expect(JSON.stringify(s)).toBe(before);});
 it('shows only actual changes in the import preview',()=>{
  const s=desktopDefaults().settings;expect(changedSettings(s,{outfit:'ninja',muted:false,'island.volume':30})).toEqual([['outfit','ninja'],['island.volume',30]]);
 });
});

describe('multi-window preference writes',()=>{
 it('rebases an explicit edit after a conflict without overwriting the other window',async()=>{
  let local=desktopDefaults(),remote=structuredClone(local);remote.settings.outfit='winter';remote.settingsRevision=1;
  const patch=vi.fn(async(updates:SettingsPatch,revision:number)=>{if(revision!==remote.settingsRevision)throw Error('SETTINGS_CONFLICT');expect(updates).toEqual({'island.volume':25});remote.settings.island.volume=25;remote.settingsRevision++;return structuredClone(remote);});
  const queue=new SettingsQueue({read:async()=>structuredClone(remote),patch},()=>local,s=>{local=s;});
  await queue.update({'island.volume':25});expect(patch).toHaveBeenCalledTimes(2);expect(local.settings.outfit).toBe('winter');expect(local.settings.island.volume).toBe(25);
 });
 it('serializes rapid edits and keeps the queue usable after a real failure',async()=>{
  let local=desktopDefaults();const order:string[]=[];
  const patch=vi.fn(async(updates:SettingsPatch,revision:number)=>{expect(revision).toBe(local.settingsRevision);if(updates.muted===true)throw Error('Disk full');const s=structuredClone(local);s.settingsRevision++;order.push(Object.keys(updates)[0]!);return s;});
  const queue=new SettingsQueue({read:async()=>local,patch},()=>local,s=>{local=s;});
  const failed=queue.update({muted:true});const next=queue.update({outfit:'ninja'});await expect(failed).rejects.toThrow('Disk full');await next;expect(order).toEqual(['outfit']);expect(local.settingsRevision).toBe(1);
 });
 it('does not retry indefinitely or apply a response after disposal',async()=>{
  const local=desktopDefaults(),accept=vi.fn(),patch=vi.fn(async()=>{throw Error('SETTINGS_CONFLICT');});
  const q=new SettingsQueue({read:async()=>local,patch},()=>local,accept);await expect(q.update({muted:true})).rejects.toThrow('SETTINGS_CONFLICT');expect(patch).toHaveBeenCalledTimes(3);
  q.dispose();await q.update({muted:false});expect(patch).toHaveBeenCalledTimes(3);
 });
 it('ignores an in-flight reply after a window is destroyed',async()=>{
  const s=desktopDefaults(),accept=vi.fn();let release!:(value:ReturnType<typeof desktopDefaults>)=>void;
  const q=new SettingsQueue({read:async()=>s,patch:()=>new Promise(resolve=>{release=resolve;})},()=>s,accept);
  const pending=q.update({muted:true});await Promise.resolve();q.dispose();release(s);await pending;expect(accept).not.toHaveBeenCalled();
 });
});

describe('desktop phase 1.5 policies',()=>{
 it('opts into Eco without destroying the chosen FPS or altering mute',()=>{
  const s=desktopDefaults();s.settings.fps=120;expect(desktopFrameRate(s)).toBe(120);
  s.settings.companion.ecoOnBattery=true;s.onBattery=true;expect(ecoActive(s)).toBe(true);expect(desktopFrameRate(s)).toBe(15);expect(s.settings.fps).toBe(120);expect(s.settings.muted).toBe(false);
  s.onBattery=false;expect(desktopFrameRate(s)).toBe(120);s.settings.companion.eco=true;expect(desktopFrameRate(s)).toBe(15);
 });
 it('searches actual setting groups using all terms',()=>{
  expect(findSections('outfit color').map(x=>x.id)).toEqual(['studio']);expect(findSections('voice')).not.toHaveLength(0);expect(findSections('never-a-setting')).toEqual([]);
  expect(findSections('taskbar auto hide').map(section=>section.id)).toEqual(['taskbar']);
 });
 it('quiet only suppresses optional approaches; direct taps retain immediate replacement',()=>{
  const engine=new BuzuInteractionEngine(()=>0);engine.approach(2,0,true,false,'quiet');expect(engine.approach(.5,20,true,false,'quiet')).toBeNull();
  expect(engine.tap(21)).toMatchObject({stage:'happy',interrupt:true,speak:true});
  engine.approach(2,40,true,false,'playful');expect(engine.approach(.5,60,true,false,'playful')).not.toBeNull();
 });
});
