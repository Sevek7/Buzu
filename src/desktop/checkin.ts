/** Check-ins ("heartbeat"): settings shape and small helpers for the dashboard. */
export interface CheckinSettings{enabled:boolean;intervalMinutes:number;quietStart:number;quietEnd:number;maxPerDay:number;sitting:boolean;sittingMinutes:number;reminders:boolean;focus:boolean;battery:boolean;localWording:boolean}
export interface CheckinLogEntry{at:number;kind:'sitting'|'reminders'|'focus'|'battery'|null;text:string;outcome:string}
export interface CheckinState{settings:CheckinSettings;log:CheckinLogEntry[];nextCheck:number|null;activeMinutes:number}
export const defaultCheckin:CheckinSettings={enabled:false,intervalMinutes:30,quietStart:22*60,quietEnd:8*60,maxPerDay:4,sitting:true,sittingMinutes:90,reminders:true,focus:true,battery:true,localWording:true};
/** Minutes after midnight ⇄ "HH:MM". */
export const toTime=(minutes:number)=>`${String(Math.floor(minutes/60)).padStart(2,'0')}:${String(minutes%60).padStart(2,'0')}`;
export function fromTime(value:string){const m=/^(\d{1,2}):(\d{2})$/.exec(value);if(!m)return 0;return Math.min(23,Number(m[1]))*60+Math.min(59,Number(m[2]));}
/** The log's outcome in plain words. */
export function checkinOutcome(outcome:string){
 if(outcome==='shown')return 'Buzu said';
 if(outcome==='checked')return 'Checked';
 return outcome.startsWith('held: ')?`Stayed quiet (${outcome.slice(6)})`:outcome;
}
/** The island bubble text: one line, bounded. */
export const checkinBubble=(text:string)=>`💬 ${text.replace(/\s+/g,' ').trim().slice(0,180)}`;
