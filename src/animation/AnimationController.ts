import { config, makeRestState } from '../character/BuzuConfig';
import { earBehaviorNames, type BehaviorName, type BuzuAPI, type CharacterState, type Mood, type HeadRotation, type PlayOptions, type EarFoldTarget } from '../character/characterTypes';
import { AnimationStateMachine } from './AnimationStateMachine';
import { IdleAnimations } from './idleAnimations';
import { applySpecial } from './specialAnimations';
import { walkDistance } from './bodyAnimations';
import { advanceSpring, spring } from './spring';
import { clamp,smootherstep } from './easing';
import { finiteAngle } from '../character/headPerspective';
import { mapPointerToHead } from '../interactions/headTargetMapping';
import { EarDynamics } from './earDynamics';
import { envelope } from './easing';
import { EarFoldMotion } from './earFoldMotion';
import { clampFold } from '../character/earFoldGeometry';
import { limbBehaviorNames,bodyBehaviorNames,type LimbSide,type ArmPose,type FootPose } from '../character/characterTypes';
import { LimbMotion } from './limbMotion';
import {isExpressionAction,isExpressionName,isRestingExpression,isEmotionName,isSignatureMove,type ExpressionActionName,type EmotionName,type EmotionOptions} from '../character/characterTypes';
import {applyEmotionHold,clampEmotionIntensity} from './emotionPoses';
type NumericKey = { [K in keyof CharacterState]: CharacterState[K] extends number ? K : never }[keyof CharacterState];
export interface AnimationStatus {
  emotion:EmotionName|null;emotionIntensity:number;emotionSuspended:boolean;
  lastExpression:ExpressionActionName|null;emotesEnabled:boolean;
  animation: string; queued: string | null; fps: number; paused: boolean; reduced: boolean; dragging: boolean;
  headYaw:number; headPitch:number; headRoll:number; targetHeadYaw:number; targetHeadPitch:number; targetHeadRoll:number; mouseHeadTracking:boolean;
  earFoldLeft:number;earFoldRight:number;targetEarFoldLeft:number;targetEarFoldRight:number;
  manualEarFoldLeft:boolean;manualEarFoldRight:boolean;
  armRotationLeft:number;armRotationRight:number;armReachLeft:number;armReachRight:number;footLiftLeft:number;footLiftRight:number;
}
export const initialAnimationStatus = (): AnimationStatus => ({emotion:null,emotionIntensity:1,emotionSuspended:false,lastExpression:null,emotesEnabled:true,animation:'idle',queued:null,fps:0,paused:false,reduced:false,dragging:false,headYaw:0,headPitch:0,headRoll:0,targetHeadYaw:0,targetHeadPitch:0,targetHeadRoll:0,mouseHeadTracking:true,earFoldLeft:0,earFoldRight:0,targetEarFoldLeft:0,targetEarFoldRight:0,manualEarFoldLeft:false,manualEarFoldRight:false,armRotationLeft:0,armRotationRight:0,armReachLeft:0,armReachRight:0,footLiftLeft:0,footLiftRight:0});
const isEarAction=(name:string)=>name==='softEarCurl'||(earBehaviorNames as readonly string[]).includes(name);
const isLimbAction=(name:string)=>(limbBehaviorNames as readonly string[]).includes(name)||(bodyBehaviorNames as readonly string[]).includes(name);
export const frameRateOptions=[15,30,60,90,120,160,'unlimited'] as const;
export type FrameRateLimit=typeof frameRateOptions[number];
export class AnimationController implements BuzuAPI {
  readonly state = makeRestState(); readonly machine = new AnimationStateMachine();
  private target = makeRestState(); private rest = makeRestState(); private idle = new IdleAnimations();
  private idleBodyMotion=true;private idleBodyWeight=1;
  private musicPose: (() => boolean) | null = null;
  private lastExpression:ExpressionActionName|null=null;private emotesEnabled=true;
  private restEntryWeight=0;
  private heldEmotion:EmotionName|null=null;private emotionIntensity=1;
  private reactionIntensity=1;private queuedEmotionIntensity=1;private lastExpressionIntensity=1;
  private emotionBlendAge=1;
  private keys = Object.keys(this.rest).filter(k => typeof this.rest[k as keyof CharacterState] === 'number') as NumericKey[];
  private headKeys=this.keys.filter(key=>/^(head|gaze|eye|mouth|emote|fx)/.test(key)||['rootX','rootY','rootRotation','breath','tailTip','wingLeft','expressionWeight','restPose'].includes(key));
  private bodyVisible=true;
  private gaze = { x: spring(), y: spring() }; private drag = { x: spring(), y: spring() };
  private gazeTarget = { x: 0, y: 0 }; private dragTarget = { x: 0, y: 0 };
  private pointerTarget={x:350,y:340}; private pointerActive=false; private leaveRemaining=0;
  private mouseHeadTracking=true; private manualHead:HeadRotation={yaw:0,pitch:0,roll:0};
  private requestedHead:HeadRotation={yaw:0,pitch:0,roll:0}; private dragHead={yaw:0,pitch:0};
  private headSprings={yaw:spring(),pitch:spring(),roll:spring(),body:spring(),ear:spring(),tail:spring()};
  private earDynamics = new EarDynamics();
  private earFolds=new EarFoldMotion();
  private manualFolds:{left:number|null;right:number|null}={left:null,right:null};
  private foldTargets={left:0,right:0};
  private suppressActionFold=false;
  private limbs=new LimbMotion();
  private earActionWeight = 0;
  private earHover: 'left' | 'right' | null = null; private mood: Mood = 'neutral';
  private stageX = 0;
  private time = 0; private raf: number | null = null; private last = 0; private destroyed = false;
  private frameRateLimit:FrameRateLimit='unlimited';private nextPaint:number|null=null;
  private started = false; private userPaused = false; private hidden = false; private systemReduced = false;
  private reducedOverride: boolean | null = null; private media: MediaQueryList | null = null;
  private dragging = false; private eyeExpression = 1; private statusElapsed = 0; private sampleTime = 0; private sampleFrames = 0; private fps = 0;
  private dragFlutterWeight=0;
  speed = 1;
  onStatus?: (status: AnimationStatus) => void;
  /** Input adapters can flush their latest targets on this existing frame,
   * before springs/poses advance. No second requestAnimationFrame is needed. */
  beforeStep?:()=>void;
  /** Optional observer of actual accepted starts (including queued starts).
   * Adapters may attach voices without interpreting periodic status snapshots. */
  onAction?: (name:BehaviorName|null)=>void;
  constructor(private render: (state: CharacterState) => void) {}
  get reducedMotion(): boolean { return this.reducedOverride ?? this.systemReduced; }
  get paused(): boolean { return this.userPaused || this.hidden; }
  get isDragging(): boolean { return this.dragging; }
  get elapsedSeconds(): number { return this.time; }
  setFrameRateLimit(value:FrameRateLimit):void {
    if(!frameRateOptions.includes(value)||value===this.frameRateLimit)return;
    this.frameRateLimit=value;this.nextPaint=null;this.sampleFrames=0;this.sampleTime=0;this.fps=0;
  }
  start(): void {
    if (this.started || this.destroyed) return; this.started = true;
    this.media = matchMedia('(prefers-reduced-motion: reduce)'); this.systemReduced = this.media.matches;
    this.media.addEventListener('change', this.mediaChanged); document.addEventListener('visibilitychange', this.visibilityChanged);
    this.hidden = document.hidden; this.render(this.state); this.emitStatus(); this.schedule();
  }
  private mediaChanged = (event: MediaQueryListEvent) => { this.systemReduced = event.matches; this.emitStatus(); };
  private visibilityChanged = () => { this.hidden = document.hidden; this.last = 0;this.nextPaint=null; if (this.hidden) this.cancelFrame(); else this.schedule(); this.emitStatus(); };
  private schedule(): void { if (this.started && !this.destroyed && !this.paused && this.raf === null) this.raf = requestAnimationFrame(this.frame); }
  private cancelFrame(): void { if (this.raf !== null) cancelAnimationFrame(this.raf); this.raf = null; }
  private frame = (now: number) => {
    this.raf = null;
    if (this.paused || this.destroyed) return;
    const dt = this.last ? Math.max(0, (now - this.last) / 1000) : 1 / 60; this.last = now;
    const interval=this.frameRateLimit==='unlimited'?0:1000/this.frameRateLimit;
    const paint=interval===0||this.nextPaint===null||now+.0001>=this.nextPaint;
    if(paint&&interval>0)this.nextPaint=this.nextPaint===null?now+interval:this.nextPaint+(Math.floor(Math.max(0,now-this.nextPaint)/interval)+1)*interval;
    // Simulation and its shared audio/expression clock keep advancing on every
    // native RAF. Only the expensive drawing callback is rate limited.
    this.step(dt,paint);
    this.sampleTime += dt; if(paint)this.sampleFrames++;
    if (this.sampleTime >= 0.75) { this.fps = Math.round(this.sampleFrames / this.sampleTime); this.sampleTime = 0; this.sampleFrames = 0; }
    this.statusElapsed += dt; if (this.statusElapsed > 0.2) { this.statusElapsed = 0; this.emitStatus(); }
    this.schedule();
  };
  /** Deterministic simulation entry for tests; dt is real elapsed seconds. */
  step(delta: number,paint=true): void {
    if (this.destroyed || this.paused || !Number.isFinite(delta) || delta <= 0) return;
    this.beforeStep?.();
    const dt = Math.min(delta, config.maxDelta) * clamp(this.speed, 0.5, 1.5);
    if(this.pointerActive) mapPointerToHead(this.gazeTarget,this.pointerTarget.x,this.pointerTarget.y,this.state);
    if(this.leaveRemaining>0) { this.leaveRemaining-=Math.min(delta,.1);if(this.leaveRemaining<=0) this.lookAt(0,0); }
    this.refreshHeadRequest();
    this.time += dt; const previousAction=this.machine.current;this.machine.update(dt);
    if(this.machine.current!==previousAction){
      if(this.machine.current!=='idle')this.onAction?.(this.machine.current);
      if(this.heldEmotion||this.state.fxWeight>.001||isExpressionAction(this.machine.current))this.emotionBlendAge=0;
      this.suppressActionFold=false;
      this.restEntryWeight=isRestingExpression(this.machine.current)?this.state.restPose:0;
      if(isEmotionName(this.machine.current)){this.reactionIntensity=this.queuedEmotionIntensity;this.queuedEmotionIntensity=1;}
    }
    if(this.machine.current==='softEarCurl'&&previousAction!=='softEarCurl')this.releaseManualFold(this.machine.side);
    if(this.machine.current!==previousAction&&(isLimbAction(this.machine.current)||isExpressionAction(this.machine.current)))this.limbs.release();
    const holding=this.heldEmotion!==null&&this.machine.current==='idle'&&!this.dragging;
    const emotionOwnsMood=(this.heldEmotion!==null&&this.emotionIntensity>0)||(isEmotionName(this.machine.current)&&this.reactionIntensity>0);
    const t = this.target; Object.assign(t, this.rest); t.mood = emotionOwnsMood?'neutral':this.mood; t.animation = this.machine.current;t.reducedMotion=this.reducedMotion;
    const idleBodyTarget=this.idleBodyMotion?1:0;
    this.idleBodyWeight+=(idleBodyTarget-this.idleBodyWeight)*(1-Math.exp(-dt*5));
    if(Math.abs(this.idleBodyWeight-idleBodyTarget)<.00001)this.idleBodyWeight=idleBodyTarget;
    this.idle.apply(t, this.time, this.reducedMotion,this.idleBodyWeight);
    const earAction = isEarAction(this.machine.current);
    this.earActionWeight = earAction ? 1 : this.earActionWeight * Math.exp(-dt * config.ears.recoveryRate);
    const earIdleWeight = earAction ? 1 - .9 * envelope(this.machine.progress, .12, .75) : 1;
    t.earLeft *= earIdleWeight; t.earRight *= earIdleWeight;
    t.earTipLeft *= earIdleWeight; t.earTipRight *= earIdleWeight;
    const blink = t.mood === 'sleepy' ? t.eyeOpen / 0.65 : t.eyeOpen;
    t.eyeOpen = t.mood === 'sleepy' ? 0.65 : 1;
    const gx = advanceSpring(this.gaze.x, this.gazeTarget.x, dt, 90, 19);
    const gy = advanceSpring(this.gaze.y, this.gazeTarget.y, dt, 90, 19);
    t.gazeX = gx; t.gazeY = gy;
    const h=config.headTracking,hs=this.headSprings;
    t.headYaw=advanceSpring(hs.yaw,this.requestedHead.yaw,dt,h.headStiffness,h.headDamping);
    t.headPitch=advanceSpring(hs.pitch,this.requestedHead.pitch,dt,h.headStiffness,h.headDamping);
    t.headRoll=advanceSpring(hs.roll,this.requestedHead.roll,dt,h.headStiffness,h.headDamping);
    if (!this.reducedMotion && this.mouseHeadTracking && !this.dragging) { t.headAngle += gx * 3.5; t.headX += gx * 3; t.headY += gy * 2; }
    if (this.musicPose && !this.reducedMotion && !this.dragging && !holding && this.machine.current === 'idle' && this.musicPose()) {
      const beat = this.time * Math.PI * 2.8;
      t.headAngle += Math.sin(beat * .5) * 5;
      t.headY += (1 - Math.cos(beat)) * 3;
    }
    if(holding)applyEmotionHold(t,this.heldEmotion!,this.emotionIntensity,this.time,this.reducedMotion);
    if (this.machine.current !== 'idle') applySpecial(t, this.machine.current, this.machine.progress, this.reducedMotion, this.machine.side,this.reactionIntensity,this.time);
    // The shared phase never rewinds during a crossfade. Pause/reset own this same clock.
    t.fxPhase=this.reducedMotion?0:this.time;
    const standingExpression=isExpressionName(this.machine.current)||isEmotionName(this.machine.current)||isSignatureMove(this.machine.current)||holding;
    if(standingExpression&&!this.mouseHeadTracking){
      // A manually pinned head owns its rotation throughout these expression performances.
      t.headYaw=hs.yaw.value;t.headPitch=hs.pitch.value;t.headRoll=hs.roll.value;t.headAngle=0;
    }
    if(isRestingExpression(this.machine.current)&&!this.reducedMotion&&this.machine.progress<.24){
      // Switching or replaying a resting face keeps the already settled posture low.
      t.restPose+=(1-t.restPose)*this.restEntryWeight;
      t.pawPeekLeft=t.pawPeekRight=t.restPose;
    }
    this.limbs.apply(t,dt,this.bodyVisible);
    t.headYaw=finiteAngle(t.headYaw,h.yawLimit);t.headPitch=finiteAngle(t.headPitch,h.pitchLimit);
    if(this.bodyVisible){
      t.bodyFollow=advanceSpring(hs.body,this.reducedMotion?0:t.headYaw/h.yawLimit*h.bodyFollowLimit,dt,h.bodyStiffness,h.bodyDamping);
      t.earFollow=advanceSpring(hs.ear,this.reducedMotion?0:t.headYaw/h.yawLimit,dt,h.earStiffness,h.earDamping);
      t.secondaryMotion=advanceSpring(hs.tail,this.reducedMotion?0:t.headYaw/h.yawLimit,dt,h.tailStiffness,h.tailDamping);
    }
    if (this.machine.current === 'walk') t.rootX *= (walkDistance + this.stageX) / walkDistance;
    t.rootX += this.stageX;
    if (!emotionOwnsMood&&this.mood === 'happy') { t.mouthOpen += 0.14; t.blush += 0.12; }
    if (!emotionOwnsMood&&this.mood === 'curious' && !this.reducedMotion) t.headAngle += 3;
    if (this.earHover && !this.reducedMotion) {
      if (this.earHover === 'left') t.earTipLeft -= 8 * earIdleWeight; else t.earTipRight += 8 * earIdleWeight;
    }
    const foldWeight=this.reducedMotion?0:t.expressionWeight;
    const foldTarget=(side:'left'|'right',pose:number)=>{const manual=this.manualFolds[side];return manual===null?(this.suppressActionFold?0:pose):standingExpression?manual:manual*(1-foldWeight)+pose*foldWeight;};
    this.foldTargets.left=clampFold(foldTarget('left',t.earFoldLeft));
    this.foldTargets.right=clampFold(foldTarget('right',t.earFoldRight));
    t.earFoldLeft=this.foldTargets.left;t.earFoldRight=this.foldTargets.right;
    if(this.bodyVisible){this.earFolds.apply(t,dt);this.earDynamics.apply(t, dt);}
    const dx = this.reducedMotion ? this.dragTarget.x : advanceSpring(this.drag.x, this.dragTarget.x, dt, this.dragging ? 145 : 95, this.dragging ? 23 : 13);
    const dy = this.reducedMotion ? this.dragTarget.y : advanceSpring(this.drag.y, this.dragTarget.y, dt, this.dragging ? 145 : 95, this.dragging ? 23 : 13);
    if (this.reducedMotion) { this.drag.x.value = dx; this.drag.y.value = dy; }
    t.rootX += dx; t.rootY += dy;
    if (!this.reducedMotion) { t.rootRotation = clamp(this.drag.x.velocity * -0.02, -5, 5); t.headAngle += clamp(this.drag.x.velocity * 0.008, -2, 2); }
    // Picking Buzu up blends a mirrored flutter into the existing wing channels.
    // The same clock continues through release, so the last flap fades out smoothly.
    if(this.reducedMotion)this.dragFlutterWeight=0;
    else{
      this.dragFlutterWeight+=((this.dragging?1:0)-this.dragFlutterWeight)*(1-Math.exp(-dt*(this.dragging?10:7)));
      if(this.dragFlutterWeight<.0001&&!this.dragging)this.dragFlutterWeight=0;
      if(this.dragFlutterWeight>0){
        const flutter=5+20*Math.sin((this.time-dt/2)*Math.PI*6);
        t.wingLeft+=(flutter-t.wingLeft)*this.dragFlutterWeight;
        t.wingRight+=(-flutter-t.wingRight)*this.dragFlutterWeight;
      }
    }
    t.shadow = clamp(1 - Math.max(0, -t.rootY) / 180, .5, 1);
    this.state.mood = this.mood; this.state.animation = this.machine.current;this.state.reducedMotion=this.reducedMotion;
    // Ease the response into a new emotion, then recover the original tracking/acting rate.
    // A midpoint sample keeps the ramp consistent across frame rates; the effects clock never restarts.
    const transitionDuration=this.reducedMotion?.35:.9;
    const softness=this.dragging?1:.08+.92*smootherstep((this.emotionBlendAge+dt*.5)/transitionDuration);
    this.emotionBlendAge=Math.min(1,this.emotionBlendAge+dt);
    const fastBlend=1-Math.exp(-dt*(this.reducedMotion?22:19));
    const blend = 1 - Math.exp(-dt * (this.reducedMotion ? 22 : 19)*softness);
    const earBlend = 1 - Math.exp(-dt * (this.reducedMotion ? 22 : 19 + (config.ears.actionBlendRate-19)*this.earActionWeight)*softness);
    for (const k of this.bodyVisible?this.keys:this.headKeys) if (k !== 'eyeOpen'&&k!=='animationProgress'&&k!=='fxPhase') {
      if(k==='earFoldLeft'||k==='earFoldRight'||k==='earFoldTipLeft'||k==='earFoldTipRight')this.state[k]=t[k];
      else this.state[k] += (t[k] - this.state[k]) * (k==='rootX'||k==='rootY'||k==='rootRotation'||k==='shadow'?fastBlend:k==='earLeft'||k==='earRight' ? earBlend : blend);
    }
    // Expressions crossfade, while blink closure remains crisp and frame independent.
    this.eyeExpression += (t.eyeOpen - this.eyeExpression) * blend;
    this.state.eyeOpen = this.eyeExpression * (1-(1-blink)*(1-clamp(this.state.expressionWeight)));
    this.state.emotesEnabled=this.emotesEnabled;
    this.state.fxPhase=t.fxPhase;
    this.state.animationProgress=this.machine.progress;
    if(paint)this.render(this.state);
  }
  play(name: BehaviorName, options?: PlayOptions): boolean {
    if (this.destroyed || this.dragging) return false;
    const wasWalking = this.machine.current === 'walk', accepted = this.machine.play(name, options);
    if(accepted&&(this.heldEmotion||this.state.fxWeight>.001||isExpressionAction(name)))this.emotionBlendAge=0;
    if(isEmotionName(name)){if(accepted)this.reactionIntensity=1;else if(this.machine.queued===name)this.queuedEmotionIntensity=1;}
    if(accepted)this.restEntryWeight=isRestingExpression(name)?this.state.restPose:0;
    if(accepted)this.suppressActionFold=false;
    if(accepted&&name==='softEarCurl')this.releaseManualFold(this.machine.side);
    if(accepted&&(isLimbAction(name)||isExpressionAction(name)))this.limbs.release();
    if(isExpressionAction(name)&&(accepted||this.machine.queued===name)){this.lastExpression=name;this.lastExpressionIntensity=1;}
    if (wasWalking && accepted) this.stageX = clamp(this.state.rootX, -walkDistance, 0);
    if(accepted)this.onAction?.(name);
    this.emitStatus(); return accepted;
  }
  playExpression(name:ExpressionActionName,options?:EmotionOptions):boolean {
    if(!isExpressionAction(name))return false;
    const accepted=this.play(name),intensity=clampEmotionIntensity(options?.intensity);
    if(isEmotionName(name)){
      if(accepted)this.reactionIntensity=intensity;
      else if(this.machine.queued===name)this.queuedEmotionIntensity=intensity;
      if(accepted||this.machine.queued===name)this.lastExpressionIntensity=intensity;
    }
    return accepted;
  }
  setEmotion(name:EmotionName,options?:EmotionOptions):boolean {
    if(this.destroyed||!isEmotionName(name))return false;
    const intensity=clampEmotionIntensity(options?.intensity);
    if(name!==this.heldEmotion||intensity!==this.emotionIntensity)this.emotionBlendAge=0;
    this.heldEmotion=name;this.emotionIntensity=intensity;
    this.limbs.release();this.onAction?.(intensity>0?name:null);this.emitStatus();return true;
  }
  clearEmotion():void {if(this.destroyed)return;if(this.heldEmotion)this.emotionBlendAge=0;this.heldEmotion=null;this.emotionIntensity=1;this.onAction?.(null);this.emitStatus();}
  replayExpression():boolean {
    if(this.destroyed||this.dragging||!this.lastExpression)return false;
    if(this.machine.current!==this.lastExpression)return this.playExpression(this.lastExpression,{intensity:this.lastExpressionIntensity});
    // Preserve the displayed pose; the normal blend eases into the restarted performance.
    this.restEntryWeight=isRestingExpression(this.lastExpression)?this.state.restPose:0;
    this.emotionBlendAge=0;this.machine.elapsed=0;this.machine.queued=null;this.onAction?.(this.lastExpression);this.emitStatus();return true;
  }
  setEmotesEnabled(enabled:boolean):void {
    if(this.destroyed)return;this.emotesEnabled=!!enabled;this.state.emotesEnabled=this.emotesEnabled;
    this.render(this.state);this.emitStatus();
  }
  idlePose(): void {
    this.onAction?.(null);
    if(this.state.fxWeight>.001||this.heldEmotion)this.emotionBlendAge=0;
    if (this.machine.current === 'walk') this.stageX = clamp(this.state.rootX, -walkDistance, 0);
    this.machine.reset(); this.mood = 'neutral'; this.emitStatus();
  }
  setMood(mood: Mood): void { if (['neutral','happy','curious','sleepy'].includes(mood)) this.mood = mood; }
  setArmPose(side:LimbSide,pose:Partial<ArmPose>):void {if(this.destroyed)return;this.limbs.setArm(side,pose);this.emitStatus();}
  setFootPose(side:LimbSide,pose:Partial<FootPose>):void {if(this.destroyed)return;this.limbs.setFoot(side,pose);this.emitStatus();}
  resetLimbs():void {if(this.destroyed)return;this.limbs.release();this.emitStatus();}
  private releaseManualFold(side:EarFoldTarget):void {
    if(side!=='right'){this.manualFolds.left=null;this.foldTargets.left=0;}
    if(side!=='left'){this.manualFolds.right=null;this.foldTargets.right=0;}
  }
  setEarFold(side:EarFoldTarget,amount:number):void {
    if(this.destroyed||!['left','right','both'].includes(side))return;
    const value=clampFold(amount);
    if(side!=='right')this.manualFolds.left=this.foldTargets.left=value;
    if(side!=='left')this.manualFolds.right=this.foldTargets.right=value;
    this.emitStatus();
  }
  resetEarFold():void {
    if(this.destroyed)return;
    this.manualFolds.left=this.manualFolds.right=null;this.foldTargets.left=this.foldTargets.right=0;
    // Unfold without cancelling the current base/tip gesture or its pending request.
    this.suppressActionFold=isEarAction(this.machine.current);
    this.emitStatus();
  }
  lookAt(x: number, y: number): void {
    this.pointerActive=false;this.leaveRemaining=0;
    this.gazeTarget.x = Number.isFinite(x) ? clamp(x, -1, 1) : 0; this.gazeTarget.y = Number.isFinite(y) ? clamp(y, -1, 1) : 0;
  }
  pointAt(x:number,y:number): void {
    if(!Number.isFinite(x)||!Number.isFinite(y)){this.lookAt(0,0);return;}
    this.pointerTarget.x=x;this.pointerTarget.y=y;this.pointerActive=true;this.leaveRemaining=0;
  }
  pointerLeft(): void { this.pointerActive=false;this.leaveRemaining=config.headTracking.returnDelay; }
  private refreshHeadRequest(): void {
    const c=config.headTracking;
    this.requestedHead.yaw=this.mouseHeadTracking?(this.reducedMotion?0:this.dragging?this.dragHead.yaw:this.gazeTarget.x*c.yawLimit):this.manualHead.yaw;
    this.requestedHead.pitch=this.mouseHeadTracking?(this.reducedMotion?0:this.dragging?this.dragHead.pitch:-this.gazeTarget.y*c.pitchLimit):this.manualHead.pitch;
    this.requestedHead.roll=this.mouseHeadTracking?0:this.manualHead.roll;
  }
  setHeadRotation(rotation:Partial<HeadRotation>): void {
    if(this.destroyed)return;
    const c=config.headTracking;
    if(rotation.yaw!==undefined)this.manualHead.yaw=finiteAngle(rotation.yaw,c.yawLimit);
    if(rotation.pitch!==undefined)this.manualHead.pitch=finiteAngle(rotation.pitch,c.pitchLimit);
    if(rotation.roll!==undefined)this.manualHead.roll=finiteAngle(rotation.roll,config.limits.head);
    this.mouseHeadTracking=false;this.emitStatus();
  }
  resetHeadRotation(): void {
    this.manualHead.yaw=this.manualHead.pitch=this.manualHead.roll=0;
    this.mouseHeadTracking=true;this.lookAt(0,0);this.emitStatus();
  }
  setMouseHeadTracking(enabled:boolean): void {
    if(!enabled) {this.manualHead.yaw=this.state.headYaw;this.manualHead.pitch=this.state.headPitch;this.manualHead.roll=this.state.headRoll;}
    this.mouseHeadTracking=enabled;this.emitStatus();
  }
  hoverEar(side: 'left' | 'right' | null): void { this.earHover = side; }
  beginDrag(): void {
    this.onAction?.(null);
    // Absorb locomotion/lift into the grab so walking and pointer motion never compete.
    this.emotionBlendAge=1;this.dragging = true; this.machine.reset();
    this.dragHead.yaw=this.state.headYaw;this.dragHead.pitch=this.state.headPitch;
    this.drag.x.value = this.dragTarget.x = this.state.rootX;
    this.drag.y.value = this.dragTarget.y = this.state.rootY;
    this.stageX = 0;
    this.drag.x.velocity = this.drag.y.velocity = 0;
    this.emitStatus();
  }
  dragTo(x: number, y: number): void { this.dragTarget.x = clamp(x, -config.dragLimit.x, config.dragLimit.x); this.dragTarget.y = clamp(y, -config.dragLimit.y, 55); }
  endDrag(): void { this.dragging = false;if(this.heldEmotion)this.emotionBlendAge=0;this.dragTarget.x = 0; this.dragTarget.y = 0; this.emitStatus(); }
  setReducedMotion(value: boolean | null): void { this.reducedOverride = value; this.emitStatus(); }
  setMusicPose(canNod: (() => boolean) | null): void { this.musicPose = canNod; }
  setIdleBodyMotion(enabled:boolean):void {
    this.idleBodyMotion=enabled;
    if(this.time===0)this.idleBodyWeight=enabled?1:0;
  }
  setBodyVisible(visible:boolean):void {
    if(visible===this.bodyVisible)return;this.bodyVisible=visible;
    if(visible){
      // Hidden channels do not interpolate. Restore the current authored pose,
      // including manual limbs, before the first visible drawing callback.
      const headAngle=this.target.headAngle;this.limbs.apply(this.target,0);this.target.headAngle=headAngle;
      const h=config.headTracking;this.headSprings.body.value=this.reducedMotion?0:this.state.headYaw/h.yawLimit*h.bodyFollowLimit;this.headSprings.body.velocity=0;
      this.target.bodyFollow=this.headSprings.body.value;
      for(const key of this.keys)if(!this.headKeys.includes(key))this.state[key]=this.target[key];
    }
  }
  pause(): void { this.userPaused = true; this.cancelFrame(); this.last = 0;this.nextPaint=null; this.emitStatus(); }
  resume(): void { this.userPaused = false; this.last = 0;this.nextPaint=null; this.schedule(); this.emitStatus(); }
  reset(): void {
    this.onAction?.(null);
    this.idleBodyWeight=this.idleBodyMotion?1:0;
    this.emotionBlendAge=1;
    this.heldEmotion=null;this.emotionIntensity=1;this.reactionIntensity=this.queuedEmotionIntensity=this.lastExpressionIntensity=1;
    this.lastExpression=null;
    this.restEntryWeight=0;
    this.dragFlutterWeight=0;
    this.machine.reset(); this.idle.reset(); this.time = 0; this.stageX = 0; this.mood = 'neutral'; this.dragging = false; this.earHover = null;
    this.gazeTarget.x = this.gazeTarget.y = this.dragTarget.x = this.dragTarget.y = 0;
    this.pointerActive=false;this.leaveRemaining=0;this.manualHead.yaw=this.manualHead.pitch=this.manualHead.roll=0;
    this.requestedHead.yaw=this.requestedHead.pitch=this.requestedHead.roll=0;this.dragHead.yaw=this.dragHead.pitch=0;
    for(const s of Object.values(this.headSprings)){s.value=0;s.velocity=0;}
    this.earDynamics.reset();
    this.earFolds.reset();this.manualFolds.left=this.manualFolds.right=null;this.foldTargets.left=this.foldTargets.right=0;this.suppressActionFold=false;
    this.earActionWeight = 0;
    this.limbs.reset();
    for (const s of [this.gaze.x, this.gaze.y, this.drag.x, this.drag.y]) { s.value = 0; s.velocity = 0; }
    this.eyeExpression = 1; Object.assign(this.state, this.rest);Object.assign(this.target,this.rest);this.state.emotesEnabled=this.emotesEnabled; this.render(this.state); this.last = 0;this.nextPaint=null; this.emitStatus();
  }
  private emitStatus(): void {
    this.refreshHeadRequest();
    this.onStatus?.({emotion:this.heldEmotion,emotionIntensity:this.emotionIntensity,emotionSuspended:this.heldEmotion!==null&&(this.dragging||this.machine.current!=='idle'),lastExpression:this.lastExpression,emotesEnabled:this.emotesEnabled, animation: this.machine.current, queued: this.machine.queued, fps: this.fps, paused: this.paused, reduced: this.reducedMotion, dragging: this.dragging,
      headYaw:this.state.headYaw,headPitch:this.state.headPitch,headRoll:clamp(this.state.headAngle+this.state.headRoll,-config.limits.head,config.limits.head),
      targetHeadYaw:this.requestedHead.yaw,targetHeadPitch:this.requestedHead.pitch,targetHeadRoll:this.requestedHead.roll,mouseHeadTracking:this.mouseHeadTracking,
      earFoldLeft:this.state.earFoldLeft,earFoldRight:this.state.earFoldRight,
      targetEarFoldLeft:this.manualFolds.left??this.foldTargets.left,targetEarFoldRight:this.manualFolds.right??this.foldTargets.right,
      manualEarFoldLeft:this.manualFolds.left!==null,manualEarFoldRight:this.manualFolds.right!==null,...this.limbs.status(this.state) });
  }
  destroy(): void {
    if (this.destroyed) return;
    if(this.heldEmotion||isEmotionName(this.machine.current)||this.state.fxWeight!==0||(['eyeUpperLid','browTilt','mouthPout','mouthFlat','emoteLove','emoteTear','emoteGrumpy','emoteSigh'] as const).some(key=>this.state[key]!==0))this.reset();
    this.destroyed = true; this.cancelFrame();
    this.media?.removeEventListener('change', this.mediaChanged); if (this.started) document.removeEventListener('visibilitychange', this.visibilityChanged);
    this.onStatus = undefined;this.beforeStep=undefined;
    this.onAction = undefined;
  }
}
