import {describe,expect,it} from 'vitest';
import {desktopDefaults} from '../desktop/desktopState';
import {reportFeatures,reportSummary} from '../desktop/problemReport';

describe('report a problem',()=>{
 it('carries only switches and short modes',()=>{
  const s=desktopDefaults();s.desktop.activeApp='secret.exe';s.settings.monitor='DISPLAY9';
  const f=reportFeatures(s,{wakeWord:true,dictation:undefined});
  expect(f.wakeWord).toBe(true);expect('dictation' in f).toBe(false);
  const text=JSON.stringify(f);for(const secret of ['secret.exe','DISPLAY9'])expect(text).not.toContain(secret);
  for(const [key,value]of Object.entries(f)){expect(key).toMatch(/^[A-Za-z0-9.]{1,40}$/);if(typeof value==='string')expect(value).toMatch(/^[A-Za-z0-9-]{1,24}$/);}
 });
 it('summarizes a report for the preview',()=>{
  const lines=reportSummary(JSON.stringify({app:{version:'0.2.0',build:'release'},windows:{product:'Windows 11 Home',version:'24H2',build:'26300.1'},displays:[{width:2560,height:1440,dpi:144}],features:{a:true},recentLog:['x'],recentCrashes:[]}));
  expect(lines.find(l=>l.label==='Displays')?.detail).toBe('2560×1440 at 144 DPI');
  expect(lines.find(l=>l.label==='Windows')?.detail).toBe('Windows 11 Home · 24H2 · build 26300.1');
  expect(lines.find(l=>l.label==='Recent crashes')?.detail).toBe('None recorded');
  expect(reportSummary('nope')).toEqual([]);
 });
});
