/** Pomodoro focus timer: native owns the clock; these helpers only format it. */
export type PomodoroPhase='idle'|'work'|'shortBreak'|'longBreak'|'ready';
export interface PomodoroSettings {work:number;shortBreak:number;longBreak:number;longEvery:number;autoStartWork:boolean}
export interface PomodoroView {
 phase:PomodoroPhase;endsAt:number|null;remainingMs:number|null;
 paused:boolean;held:boolean;completed:number;settings:PomodoroSettings;error:string|null;
}
export type PomodoroAction='start'|'pause'|'resume'|'skip'|'stop';
export interface PomodoroNudge {kind:'break'|'focus';phase:PomodoroPhase;minutes:number|null}

export const defaultPomodoro:PomodoroSettings={work:25,shortBreak:5,longBreak:15,longEvery:4,autoStartWork:false};
export const idlePomodoro=():PomodoroView=>({phase:'idle',endsAt:null,remainingMs:null,paused:false,held:false,completed:0,settings:{...defaultPomodoro},error:null});

export function phaseLabel(phase:PomodoroPhase):string{
 switch(phase){
  case 'work':return 'Focus';
  case 'shortBreak':return 'Short break';
  case 'longBreak':return 'Long break';
  case 'ready':return 'Break over';
  default:return 'Focus timer';
 }
}
/** Milliseconds left in the current phase, or null when nothing is timed. */
export function pomodoroLeft(view:PomodoroView,now:number):number|null{
 if(view.endsAt!==null)return Math.max(0,view.endsAt-now);
 return view.remainingMs;
}
export const running=(view:PomodoroView)=>view.endsAt!==null;
/** Work sessions done in the current set, shown as dots (●●○○). */
export function sessionDots(view:PomodoroView):string{
 const every=Math.max(1,view.settings.longEvery);
 const done=view.completed===0?0:((view.completed-1)%every)+1;
 const filled=view.phase==='work'?done%every:done;
 return '●'.repeat(filled)+'○'.repeat(Math.max(0,every-filled));
}
export function nudgeText(nudge:PomodoroNudge):string{
 if(nudge.kind==='break')return nudge.phase==='longBreak'
  ?`Great work! Take a long break${nudge.minutes?` · ${nudge.minutes} min`:''}.`
  :`Time for a break${nudge.minutes?` · ${nudge.minutes} min`:''}. Stretch a little!`;
 return nudge.phase==='work'?`Break’s over · back to focus for ${nudge.minutes??25} min.`:'Break’s over. Ready for another focus session?';
}
/** Validation matching native bounds, for the settings form. */
export function pomodoroProblem(s:PomodoroSettings):string{
 const within=(v:number,min:number,max:number)=>Number.isInteger(v)&&v>=min&&v<=max;
 if(!within(s.work,1,180))return 'Focus length is 1–180 minutes.';
 if(!within(s.shortBreak,1,60))return 'Short break is 1–60 minutes.';
 if(!within(s.longBreak,1,120))return 'Long break is 1–120 minutes.';
 if(!within(s.longEvery,2,12))return 'A long break comes every 2–12 sessions.';
 return '';
}
