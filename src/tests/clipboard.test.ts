import {describe,expect,it} from 'vitest';
import {appName,filterItems,itemLabel,timeAgo,type ClipboardItem} from '../desktop/clipboard';

const base:ClipboardItem={id:1,at:0,kind:'text',preview:'Hello\n  world',files:[],count:0,width:0,height:0,thumb:'',app:'notepad.exe'};
describe('clipboard history',()=>{
 it('says how long ago',()=>{
  const now=10*86_400_000;
  expect(timeAgo(now-20_000,now)).toBe('now');
  expect(timeAgo(now-5*60_000,now)).toBe('5 min ago');
  expect(timeAgo(now-3*3_600_000,now)).toBe('3 h ago');
  expect(timeAgo(now-30*3_600_000,now)).toBe('yesterday');
  expect(timeAgo(now-4*86_400_000,now)).toBe('4 days ago');
  expect(timeAgo(now+5000,now)).toBe('now');
 });
 it('describes text, pictures and files',()=>{
  expect(itemLabel(base)).toBe('Hello world');
  expect(itemLabel({...base,kind:'image',width:1920,height:1080})).toBe('Picture · 1920×1080');
  expect(itemLabel({...base,kind:'files',files:['a.txt'],count:1})).toBe('File: a.txt');
  expect(itemLabel({...base,kind:'files',files:['a.txt','b.png'],count:9})).toBe('9 files: a.txt, b.png, +7 more');
  expect(appName('Chrome.EXE')).toBe('Chrome');
 });
 it('searches by text, program or kind',()=>{
  const items=[base,{...base,id:2,kind:'image' as const,preview:'',app:'mspaint.exe'}];
  expect(filterItems(items,'  ')).toHaveLength(2);
  expect(filterItems(items,'WORLD').map(i=>i.id)).toEqual([1]);
  expect(filterItems(items,'paint').map(i=>i.id)).toEqual([2]);
  expect(filterItems(items,'picture').map(i=>i.id)).toEqual([2]);
 });
});
