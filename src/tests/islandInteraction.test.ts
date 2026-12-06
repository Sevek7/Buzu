import {afterEach,describe,expect,it,vi} from 'vitest';
import {IslandInteraction,shortcutFromEvent} from '../desktop/islandInteraction';
afterEach(()=>vi.useRealTimers());
function fixture(){vi.useFakeTimers();let expanded=false;const changes:boolean[]=[];const interaction=new IslandInteraction(value=>{expanded=value;changes.push(value);},()=>expanded);return{interaction,changes,expanded:()=>expanded};}
describe('island activation and lifecycle',()=>{
 it('handles leaving during an asynchronous native open without closing a keyboard-opened panel',()=>{
  vi.useFakeTimers();let expanded=false;const requests:boolean[]=[];
  const p=new IslandInteraction(value=>requests.push(value),()=>expanded);
  p.enter();vi.advanceTimersByTime(240);expect(requests).toEqual([true]);p.leave();vi.advanceTimersByTime(100);
  expanded=true;p.changed();vi.advanceTimersByTime(420);expect(requests).toEqual([true,false]);
  expanded=false;p.changed();expanded=true;p.changed();vi.runAllTimers();expect(requests).toEqual([true,false]);p.destroy();
 });
 it('opens after intentional hover, tolerates a quick exit/re-entry, and closes after exit grace',()=>{
  const {interaction:p,changes}=fixture();p.enter();vi.advanceTimersByTime(239);expect(changes).toEqual([]);p.leave();vi.advanceTimersByTime(200);expect(changes).toEqual([]);
  p.enter();vi.advanceTimersByTime(240);expect(changes).toEqual([true]);p.leave();vi.advanceTimersByTime(300);p.enter();vi.advanceTimersByTime(500);expect(changes).toEqual([true]);p.leave();vi.advanceTimersByTime(420);expect(changes).toEqual([true,false]);p.destroy();
 });
 it.each(['click','shortcut'] as const)('does not open/collapse from hover in %s mode',mode=>{
  const {interaction:p,changes}=fixture();p.configure(mode);p.enter();vi.runAllTimers();expect(changes).toEqual([]);p.click();expect(changes).toEqual(mode==='click'?[true]:[]);p.toggle();p.leave();vi.runAllTimers();expect(changes).toEqual(mode==='click'?[true,false]:[true]);p.destroy();
 });
 it('holds controls open while editing, then permits a soft exit',()=>{
  const {interaction:p,changes}=fixture();p.enter();vi.advanceTimersByTime(240);p.lock(true);p.leave();vi.runAllTimers();expect(changes).toEqual([true]);p.lock(false);vi.advanceTimersByTime(420);expect(changes).toEqual([true,false]);p.destroy();
 });
 it('cancels stale hover timers on manual toggles, mode changes and unmount',()=>{
  const {interaction:p,changes}=fixture();p.enter();p.toggle();vi.runAllTimers();expect(changes).toEqual([true]);p.leave();p.changed();vi.runAllTimers();expect(changes).toEqual([true]);p.configure('click');p.enter();p.configure('hover');vi.runAllTimers();expect(changes).toEqual([true]);p.leave();p.destroy();vi.runAllTimers();expect(changes).toEqual([true]);
 });
 it('records physical key codes consistently across Arabic/English layouts and rejects typing',()=>{
  const modifiers={ctrlKey:true,altKey:true,shiftKey:false,metaKey:false};
  expect(shortcutFromEvent({...modifiers,code:'KeyB'})).toBe('Ctrl+Alt+B');
  expect(shortcutFromEvent({...modifiers,code:'F12',shiftKey:true})).toBe('Ctrl+Alt+Shift+F12');
  expect(shortcutFromEvent({...modifiers,code:'Digit0'})).toBe('Ctrl+Alt+0');
  expect(shortcutFromEvent({...modifiers,code:'KeyA',ctrlKey:false,altKey:false})).toBe(null);
  expect(shortcutFromEvent({...modifiers,code:'Enter'})).toBe(null);
 });
});
