import {flameVoiceCue,voicePerformanceEnd} from './flameVoiceCues';
import type {RecordedVoiceCue} from '../audio/recordedVoices';
import type {AnimationController} from '../animation/AnimationController';
import type {BehaviorName,EmotionName} from '../character/characterTypes';
import type {FlameRig} from './FlameRig';
import type {FlameExpression} from './flameDesign';
import {flamePerformances,flamePerformanceNames,type FlamePerformanceName} from './flamePerformances';

export const flameExpressionTiming:Record<FlameExpression,{enter:number;hold:number;exit:number}>={
  ...Object.fromEntries(flamePerformanceNames.map(name=>{const {enter,hold,exit}=flamePerformances[name];return [name,{enter,hold,exit}];})) as Record<FlamePerformanceName,{enter:number;hold:number;exit:number}>,
  neutral:{enter:1.15,hold:0,exit:0},
  grin:{enter:.9,hold:2.8,exit:1.6},
  happy:{enter:.95,hold:2.1,exit:1.6},
  excited:{enter:1.2,hold:2.8,exit:1.6},
  laugh:{enter:.95,hold:3.1,exit:1.35},
  love:{enter:1.15,hold:3.6,exit:1.45},
  surprised:{enter:1,hold:1.6,exit:1.6},
  curious:{enter:1.15,hold:3.8,exit:1.45},
  thinking:{enter:1.25,hold:4.1,exit:1.5},
  proud:{enter:1.05,hold:3,exit:1.4},
  sad:{enter:1.25,hold:4.5,exit:1.6},
  worried:{enter:1.15,hold:3.6,exit:1.5},
  grumpy:{enter:1.15,hold:3.8,exit:1.55},
  sleepy:{enter:1.4,hold:5,exit:1.7},
};
export function flameExpressionTimingFor(name:FlameExpression,recorded:boolean|RecordedVoiceCue=false){const base=flameExpressionTiming[name],cue=typeof recorded==='object'?recorded:recorded?flameVoiceCue(name):null;return cue?{...base,hold:Math.max(base.hold,voicePerformanceEnd(name,cue)-base.enter)}:base;}
const emotions:Partial<Record<FlameExpression,EmotionName>>={love:'love',proud:'proud',sad:'sadPout',worried:'worried',grumpy:'grumpy'};
const reactions:Partial<Record<FlameExpression,BehaviorName>>={grin:'happy',happy:'happy',excited:'excitedFlutter',laugh:'happyBounce',surprised:'surprisedPop',curious:'curious',sleepy:'sleepy'};

/** Flame UI orchestration only: samples the existing controller clock, with no
 * timer, frame loop or independent body animation system. */
export class FlameExpressionPlayback{
  private active:{name:FlameExpression;request:number;start:number;exiting:boolean;timing:{enter:number;hold:number;exit:number}}|null=null;
  constructor(private controller:AnimationController,private rig:FlameRig,private complete:(request:number)=>void){}
  get isPlaying(){return this.active!==null;}
  play(name:FlameExpression,request:number,recorded:boolean|RecordedVoiceCue=false,strength=1,enter?:number){
    const base=flameExpressionTimingFor(name,recorded),cue=typeof recorded==='object'?recorded:recorded?flameVoiceCue(name):null;
    // Direct input can hand over the face quickly while keeping the exact
    // selected clip's full hold and the rig's safe elbow transition duration.
    const start=enter===undefined?base.enter:Math.max(.2,Math.min(base.enter,enter));
    const timing=enter===undefined?base:{...base,enter:start,hold:base.hold+base.enter-start};
    this.active=name==='neutral'?null:{name,request,start:this.controller.elapsedSeconds,exiting:false,timing};
    this.controller.clearEmotion();this.controller.idlePose();this.controller.setMood('neutral');
    const performance=flamePerformances[name as FlamePerformanceName],emotion=performance?.emotion??emotions[name],reaction=performance?.reaction??reactions[name];
    if(emotion)this.controller.setEmotion(emotion,{intensity:strength});else if(reaction){this.controller.play(reaction);if(cue?.timing)this.controller.machine.setBeatTiming(cue.timing);}
    this.rig.setExpression(name,this.controller.paused,timing.enter,strength);
    // Bake any interrupted kiss arm with the previous take's mapping first.
    this.rig.setVoiceCue(cue);
  }
  /** Release a user-held dizzy pose without replaying its entrance or voice. */
  recover(request:number,exit=2.8,settle=0){
    exit=Math.max(1.6,Math.min(3,exit));
    if(settle>0){
      settle=Math.min(.5,settle);this.controller.setEmotion('dizzy');this.rig.setExpression('dizzy',false,settle);
      this.active={name:'dizzy',request,start:this.controller.elapsedSeconds,exiting:false,timing:{enter:settle,hold:.15,exit}};return;
    }
    this.controller.clearEmotion();this.controller.idlePose();this.rig.setExpression('neutral',false,exit);
    this.active={name:'neutral',request,start:this.controller.elapsedSeconds,exiting:true,timing:{enter:0,hold:0,exit}};
  }
  update(){
    const active=this.active;if(!active)return;
    const elapsed=Math.max(0,this.controller.elapsedSeconds-active.start),timing=active.timing;
    if(!active.exiting&&elapsed>=timing.enter+timing.hold){
      active.exiting=true;this.controller.clearEmotion();this.controller.idlePose();this.rig.setExpression('neutral',false,timing.exit);
    }
    if(elapsed>=timing.enter+timing.hold+timing.exit){
      this.active=null;this.complete(active.request);
    }
  }
  cancel(){this.active=null;}
}
