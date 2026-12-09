/** Pure decisions for the island's Home: which single item the "Now" line
 * shows, and what the merged Timer tile displays. No timers or I/O here. */
import type {Notice} from './contextClient';
import type {WidgetCountdown} from './widgets';
import {phaseLabel,pomodoroLeft,type PomodoroView} from './pomodoro';

export interface HomeNow {notice:Notice;kind:'reminder'|'notice';more:number}

/** The most important unread item: a due reminder beats any notification,
 * then the newest unread notification. Null when nothing is unread, so the
 * Home shows no empty notification area at all. `more` counts the other
 * unread items (the "+N" that opens the Inbox). */
export function homeNow(inbox:{items:Notice[];unread:number}|null|undefined):HomeNow|null{
 if(!inbox)return null;
 const unread=inbox.items.filter(item=>!item.read);
 if(!unread.length)return null;
 const newest=(list:Notice[])=>list.reduce((best,item)=>item.createdAt>best.createdAt?item:best);
 const reminders=unread.filter(item=>item.reminder);
 const notice=reminders.length?newest(reminders):newest(unread);
 // The list may be truncated; the native total stays authoritative.
 const total=Math.max(inbox.unread,unread.length);
 return {notice,kind:notice.reminder?'reminder':'notice',more:Math.max(0,total-1)};
}

export type TimerTile=
 | {kind:'idle'}
 | {kind:'focus';label:string;remainingMs:number|null;paused:boolean;held:boolean;timed:boolean;also:number|null}
 | {kind:'countdown';label:string;remainingMs:number};

/** One Timer tile for both the focus timer and the countdown. A running focus
 * cycle wins (it has pause/skip); a countdown running at the same time is
 * mentioned underneath through `also`. */
export function timerTile(pomodoro:PomodoroView|null,countdown:WidgetCountdown|null,now:number):TimerTile{
 const countdownLeft=countdown?Math.max(0,countdown.targetMs-now):null;
 if(pomodoro&&pomodoro.phase!=='idle'){
  const timed=pomodoro.phase!=='ready';
  return {kind:'focus',label:phaseLabel(pomodoro.phase),remainingMs:timed?pomodoroLeft(pomodoro,now):null,
   paused:pomodoro.paused,held:pomodoro.held,timed,also:countdownLeft};
 }
 if(countdown&&countdownLeft!==null)return {kind:'countdown',label:countdown.label,remainingMs:countdownLeft};
 return {kind:'idle'};
}

/** Countdown presets offered from the Timer tile's menu (minutes). */
export const timerPresets=[5,10,25] as const;
export const validMinutes=(value:number)=>Number.isFinite(value)&&value>=1&&value<=1440;

/** Glance tiles shown on Home, in order. Disabled tiles disappear; a running
 * timer always shows. */
export function glanceTiles(prefs:{widgetWeather:boolean;widgetSystem:boolean;widgetCountdown:boolean},timer:TimerTile):('weather'|'system'|'timer')[]{
 const tiles:('weather'|'system'|'timer')[]=[];
 if(prefs.widgetWeather)tiles.push('weather');
 if(prefs.widgetSystem)tiles.push('system');
 if(prefs.widgetCountdown||timer.kind!=='idle')tiles.push('timer');
 return tiles;
}
