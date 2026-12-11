import {describe,expect,it} from 'vitest';
import {NOTICE_PREVIEW_MS,inboxGroups,newestNoticeId,noticeTime,previewDelay,readSeenNotice,unreadBadge,unseenGlow,writeSeenNotice} from '../desktop/islandInbox';

const notice=(id:number,createdAt:number)=>({id,title:`n${id}`,detail:'',source:'Test',createdAt,read:false,reminder:false});
describe('island notifications',()=>{
 const now=new Date(2026,11,10,15,0).getTime();
 it('groups by day, newest first',()=>{
  const groups=inboxGroups([notice(1,new Date(2026,11,8,9).getTime()),notice(2,now-60_000),notice(3,new Date(2026,11,9,20).getTime()),notice(4,now-3_600_000)],now);
  expect(groups.map(g=>g.label)).toEqual(['Today','Yesterday','Earlier']);
  expect(groups[0].items.map(n=>n.id)).toEqual([2,4]);
 });
 it('says how long ago in a few characters',()=>{
  expect(noticeTime(now-10_000,now)).toBe('now');
  expect(noticeTime(now-5*60_000,now)).toBe('5m');
  expect(noticeTime(now-2*3_600_000,now)).toBe('2h');
 });
 it('caps the badge',()=>{
  expect(unreadBadge(3)).toBe('3');
  expect(unreadBadge(12)).toBe('9+');
 });
 it('glows only for unread notices newer than the last opened bell panel',()=>{
  const items=[notice(3,now),{...notice(2,now),read:true},notice(1,now)];
  expect(unseenGlow({items,attention:true},0,false)).toBe(true);
  expect(unseenGlow({items,attention:true},2,false)).toBe(true);
  expect(unseenGlow({items,attention:true},3,false)).toBe(false);
  expect(unseenGlow({items:items.map(n=>({...n,read:true})),attention:true},0,false)).toBe(false);
  expect(unseenGlow({items,attention:true},0,true)).toBe(false);
  expect(unseenGlow({items,attention:false},0,false)).toBe(false);
  expect(unseenGlow(undefined,0,false)).toBe(false);
  expect(newestNoticeId({items})).toBe(3);
  expect(newestNoticeId({items:[]})).toBe(0);
 });
 it('keeps the preview short and never past the native deadline',()=>{
  expect(previewDelay(now+7_000,now)).toBe(NOTICE_PREVIEW_MS);
  expect(NOTICE_PREVIEW_MS).toBeGreaterThanOrEqual(2000);
  expect(NOTICE_PREVIEW_MS).toBeLessThanOrEqual(2600);
  expect(previewDelay(now+900,now)).toBe(900);
  expect(previewDelay(now-5,now)).toBe(0);
 });
 it('remembers the last seen notice and ignores damaged values',()=>{
  const map=new Map<string,string>();
  const storage={getItem:(k:string)=>map.get(k)??null,setItem:(k:string,v:string)=>{map.set(k,v);}};
  expect(readSeenNotice(storage)).toBe(0);
  writeSeenNotice(42,storage);
  expect(readSeenNotice(storage)).toBe(42);
  map.set('buzu.island.seenNotice','nope');
  expect(readSeenNotice(storage)).toBe(0);
  expect(readSeenNotice({getItem:()=>{throw Error('blocked');}})).toBe(0);
 });
});
