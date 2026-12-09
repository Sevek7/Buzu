import type {FlameExpression} from '../flame/flameDesign';

/** Raise together with preferences::ONBOARDING_VERSION to show a revised tour once more. */
export const ONBOARDING_VERSION=1;
export type TourStepId='hello'|'about'|'chat'|'taskbar'|'widgets'|'privacy'|'done';
export interface TourStep{id:TourStepId;title:string;expression:FlameExpression}
/** Buzu's silent preview acts out each step with an existing expression. */
export const tourSteps:readonly TourStep[]=[
 {id:'hello',title:'Hi, I’m Buzu',expression:'happy'},
 {id:'about',title:'What should I call you?',expression:'curious'},
 {id:'chat',title:'Talk with me',expression:'thinking'},
 {id:'taskbar',title:'Buzu taskbar',expression:'proud'},
 {id:'widgets',title:'Widgets and moods',expression:'grin'},
 {id:'privacy',title:'Your privacy',expression:'love'},
 {id:'done',title:'You’re all set',expression:'excited'},
];
export const clampStep=(index:number)=>Math.min(tourSteps.length-1,Math.max(0,Math.trunc(Number.isFinite(index)?index:0)));
export const isLastStep=(index:number)=>clampStep(index)===tourSteps.length-1;

export interface TourGate{onboardingVersion:number;visible:boolean;peeked:boolean;paused:boolean;suspended:boolean;privacy:boolean}
/**
 * The companion opens the tour by itself only once, after the launch entrance,
 * while Buzu is on screen and not private. Upgrading users (version 0) get it
 * once too; the tour always offers Skip.
 */
export function shouldOfferTour(gate:TourGate){
 return gate.onboardingVersion<ONBOARDING_VERSION&&gate.visible&&!gate.peeked&&!gate.paused&&!gate.suspended&&!gate.privacy;
}

/**
 * The dashboard keeps the tour state in memory only. Following a settings link
 * from the tour pauses it on the same step (a "Resume tour" pill brings it
 * back); only finishing or skipping records the onboarding version.
 */
export interface TourState{phase:'closed'|'open'|'paused';step:number}
export type TourEvent={type:'open';step?:number}|{type:'pause';step:number}|{type:'resume'}|{type:'finish'};
export const closedTour:TourState={phase:'closed',step:0};
export function tourTransition(state:TourState,event:TourEvent):{state:TourState;record:boolean}{
 switch(event.type){
  case 'open':return {state:{phase:'open',step:clampStep(event.step??0)},record:false};
  case 'pause':return state.phase==='closed'?{state,record:false}:{state:{phase:'paused',step:clampStep(event.step)},record:false};
  case 'resume':return state.phase==='paused'?{state:{phase:'open',step:state.step},record:false}:{state,record:false};
  case 'finish':return {state:closedTour,record:state.phase!=='closed'};
 }
}
