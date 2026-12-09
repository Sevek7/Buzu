import {describe,expect,it} from 'vitest';
import {desktopDefaults} from '../desktop/desktopState';
import {buildSettingsPackage,extrasSummary,newMacros,portableMacros,readSettingsPackage,type SettingsExtras} from '../desktop/settingsBackup';

const extras:SettingsExtras={
 taskbar:{theme:'aurora',contextControls:true,keepOpenAppsInModes:false,magnifyIcons:true,suggestions:false},
 focusTimer:{work:50,shortBreak:10,longBreak:20,longEvery:3,autoStartWork:true},
 notificationReactions:{enabled:true,allApps:false,showText:false,apps:[{id:'5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App',name:'WhatsApp'}]},
 voiceAssistant:{wakeWord:true,sensitivity:'high',cueSound:false,denyList:['bank','keepass.exe']},
 speech:{language:'ar',shortcutEnabled:true,shortcutMode:'hold',dictationEnabled:false},
 chat:{retentionDays:14,runtimeIdleSeconds:120},
 macros:[{name:'Work mode',steps:[{kind:'taskbarMode',mode:'focus'},{kind:'pomodoro',action:'start'}]}],
};
const build=(x:SettingsExtras=extras)=>buildSettingsPackage({settings:desktopDefaults().settings,extras:x,app:'0.2.0',created:new Date('2026-12-08T10:00:00Z')});
describe('settings file backup',()=>{
 it('round-trips every non-secret section',()=>{
  const pkg=readSettingsPackage(build());
  expect(pkg.version).toBe(2);expect(pkg.app).toBe('0.2.0');
  expect(pkg.extras).toEqual(extras);
  expect(pkg.values.outfit).toBe(desktopDefaults().settings.outfit);
 });
 it('never writes secrets, positions, shortcuts or private details by default',()=>{
  const s=desktopDefaults().settings;s.monitor='\\.\DISPLAY7';s.island.offsetX=1234;
  const text=buildSettingsPackage({settings:s,extras,app:'0.2.0',created:new Date()});
  for(const secret of ['DISPLAY7','1234','offsetX','shortcut"','monitor','seenVersion','onboardingVersion','aboutYou','weatherCity','apiKey'])expect(text).not.toContain(secret);
 });
 it('includes About You and the weather city only when given',()=>{
  const pkg=readSettingsPackage(build({...extras,aboutYou:{name:'Sam',likes:['tea'],birthday:{month:2,day:29},shareWithCloud:false},weatherCity:{name:'Cairo',detail:'Egypt',latitude:30.06,longitude:31.25}}));
  expect(pkg.extras.aboutYou?.name).toBe('Sam');expect(pkg.extras.weatherCity?.name).toBe('Cairo');
 });
 it('drops macro steps that depend on this PC',()=>{
  const {macros,skippedSteps}=portableMacros([
   {name:'Start',steps:[{kind:'openApp'},{kind:'openWebsite',url:'https://example.com'} as {kind:string}]},
   {name:'Tools only',steps:[{kind:'tool'},{kind:'checkResource'}]},
  ]);
  expect(macros).toEqual([{name:'Start',steps:[{kind:'openWebsite',url:'https://example.com'}]}]);
  expect(skippedSteps).toBe(3);
 });
 it.each([
  [{macros:[{name:'x',steps:[{kind:'openApp',app:{}}]}]},'step'],
  [{macros:[{name:'x',steps:[{kind:'openWebsite',url:'file:///c:/x'}]}]},'step'],
  [{focusTimer:{work:0,shortBreak:5,longBreak:15,longEvery:4,autoStartWork:false}},'focus'],
  [{voiceAssistant:{wakeWord:true,sensitivity:'max',cueSound:true,denyList:[]}},'Voice'],
  [{chat:{retentionDays:30,runtimeIdleSeconds:5}},'chat'],
  [{apiKey:'sk-123'},'recognize'],
  [{aboutYou:{name:'x',likes:[],birthday:{month:13,day:1},shareWithCloud:false}},'About'],
 ])('rejects invalid section %#',(extra,message)=>{
  const base=JSON.parse(build({})) as Record<string,unknown>;
  expect(()=>readSettingsPackage(JSON.stringify({...base,...extra}))).toThrow(new RegExp(message,'i'));
 });
 it('explains a backup from a newer Buzu and still restores version 1 files',()=>{
  expect(()=>readSettingsPackage(JSON.stringify({format:'buzu-settings',version:3,app:'0.9.0',values:{}}))).toThrow(/newer Buzu \(0\.9\.0\)/);
  expect(readSettingsPackage(JSON.stringify({format:'buzu-settings',version:1,values:{muted:true}})).values).toEqual({muted:true});
  expect(()=>readSettingsPackage(JSON.stringify({format:'other',version:1}))).toThrow(/not a Buzu/);
 });
 it('summarizes sections and keeps existing macros',()=>{
  const lines=extrasSummary(extras,['work MODE']);
  expect(lines.map(l=>l.section)).toEqual(['taskbar','focusTimer','notificationReactions','voiceAssistant','speech','chat','macros']);
  expect(lines.find(l=>l.section==='macros')?.detail).toBe('You already have these macros');
  expect(lines.find(l=>l.section==='focusTimer')?.detail).toContain('50 min focus');
  expect(newMacros(extras.macros!,['Other'])).toHaveLength(1);
 });
});
