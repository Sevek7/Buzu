import type {AnimationController} from '../animation/AnimationController';
import type {FlameVoicePlayer} from '../audio/FlameVoicePlayer';
import {flameGazeAt} from '../flame/flameTracking';
import {BuzuInteractionEngine,type InteractionReaction} from './BuzuInteractionEngine';

interface Options {
 area:HTMLElement;svg:SVGSVGElement;head:SVGGraphicsElement;controller:AnimationController;
 voice:Pick<FlameVoicePlayer,'unlock'|'play'|'stop'|'currentCue'>;
 react:(reaction:InteractionReaction,held:boolean)=>void;
 dragStart:()=>void;recoverDizzy:(cancelled:boolean)=>void;
 dragEnd?:(dizzy:boolean)=>void;dragVoice?:(name:string)=>void;
 available:()=>boolean;engine?:BuzuInteractionEngine;
 externalPointer?:()=>boolean;trackingEnabled?:()=>boolean;
 approachProfile?:()=> 'quiet'|'balanced'|'playful';
 nativeDrag?:()=>boolean;onNativeDrag?:()=>void;
}
/** DOM adapter for the active Flame character. Existing controller springs
 * own movement and its render callback calls update(); no extra frame loop. */
export function attachFlameInteractions(options:Options){
 const {area,svg,head,controller,voice}=options,engine=options.engine??new BuzuInteractionEngine();
 let disposed=false,unlocked=false,start={x:0,y:0},origin={x:0,y:0};
 let nativeDragging=false;
 let nativeAnchor:{x:number;y:number;localX:number;localY:number;offset:number}|null=null;
 let dragMatrix:DOMMatrix|null=null;
 let dragMatrixDirty=false,dragViewBox='',pendingDrag=false,dragX=0,dragY=0;
 let layoutVersion=0,gazeLayoutVersion=-1,gazeHead='',gazeRoot='',gazeView='',gazeMatrix:DOMMatrix|null=null,gazeCount=0,gazeSamples=new Float64Array(2048);
 let desktopPoint:{x:number;y:number}|null=null,desktopDirty=false;
 const root=head.closest('[data-flame-root]');
 const point=(x:number,y:number)=>{
  return dragMatrix?new DOMPoint(x,y).matrixTransform(dragMatrix):new DOMPoint(400,400);
 };
 const busy=()=>voice.currentCue!==null;
 const stage=(value:string)=>{area.dataset.interactionStage=value;};
 stage('idle');
 const react=(reaction:InteractionReaction,held=false)=>{stage(reaction.stage);options.react(reaction,held);};
 const down=(event:PointerEvent)=>{
  if(disposed||controller.paused||event.button!==0||!(event.target instanceof Element)||!event.target.closest('[data-flame-root]'))return;
  if(!engine.press(event.pointerId,{x:event.clientX,y:event.clientY},event.timeStamp/1000))return;
  dragMatrix=svg.getScreenCTM()?.inverse()??null;
  dragMatrixDirty=false;dragViewBox=svg.getAttribute?.('viewBox')??'';pendingDrag=false;gazeCount=0;
  start=point(event.clientX,event.clientY);origin={x:controller.state.rootX,y:controller.state.rootY};
  try{area.setPointerCapture(event.pointerId);}catch{engine.interrupt();return;}
  unlocked=true;void voice.unlock();event.preventDefault();
 };
 const move=(event:PointerEvent)=>{
  if(disposed||controller.paused||engine.pointerId!==event.pointerId)return;
  const result=engine.move(event.pointerId,{x:event.clientX,y:event.clientY},event.timeStamp/1000,controller.elapsedSeconds,busy());
  if(result.started){voice.stop();options.dragStart();controller.beginDrag();stage('dragging');if(options.nativeDrag?.()){nativeDragging=true;nativeAnchor=null;dragX=event.clientX;dragY=event.clientY;pendingDrag=false;releaseCapture(event.pointerId);options.onNativeDrag?.();}}
  if(result.dragging&&!nativeDragging){dragX=event.clientX;dragY=event.clientY;pendingDrag=true;}
  if(result.reaction)react(result.reaction,true);
 };
 const releaseCapture=(id:number)=>{if(area.hasPointerCapture(id))area.releasePointerCapture(id);};
 const flushDrag=()=>{
  if(!pendingDrag||!engine.dragging)return;
  const viewBox=svg.getAttribute?.('viewBox')??'';
  if(dragMatrixDirty||viewBox!==dragViewBox){dragMatrix=svg.getScreenCTM()?.inverse()??null;dragMatrixDirty=false;dragViewBox=viewBox;}
  const p=point(dragX,dragY);pendingDrag=false;
  controller.dragTo(origin.x+(p.x-start.x)*.7,origin.y+(p.y-start.y)*.7);
 };
 const finish=(event:PointerEvent)=>{
  if(nativeDragging)return;
  if(disposed||engine.pointerId!==event.pointerId)return;
  const cancelled=event.type!=='pointerup'||controller.paused;
  if(!cancelled){move(event);flushDrag();}
  complete(event.pointerId,cancelled);
 };
 const complete=(pointerId:number,cancelled:boolean)=>{
  const result=engine.release(pointerId,controller.elapsedSeconds,cancelled,busy());
  // Clear logical ownership before releasing native capture (which reenters).
  releaseCapture(pointerId);
  if(!result)return;
  if(result.kind==='tap'){if(result.reaction)react(result.reaction);return;}
  pendingDrag=false;controller.endDrag();
  options.dragEnd?.(result.dizzy);
  if(result.dizzy){stage('recovering');voice.stop();options.recoverDizzy(cancelled);}
  else{
   stage('idle');const landing=!cancelled?engine.landingVoice(controller.elapsedSeconds,busy()):null;
   if(landing)voice.play(landing,controller.elapsedSeconds);else voice.stop();
  }
 };
 const track=(event:PointerEvent)=>{
  if(options.externalPointer?.()||options.trackingEnabled?.()===false)return;
  if(disposed||controller.paused||engine.dragging||event.pointerType==='touch')return;
  if((gazeCount+1)*2>gazeSamples.length){const larger=new Float64Array(gazeSamples.length*2);larger.set(gazeSamples);gazeSamples=larger;}
  gazeSamples[gazeCount*2]=event.clientX;gazeSamples[gazeCount*2+1]=event.clientY;gazeCount++;
 };
 const flush=()=>{
  if(disposed||controller.paused)return;
  flushDrag();
  if(options.trackingEnabled?.()===false){gazeCount=0;desktopDirty=false;return;}
  if(desktopDirty&&desktopPoint&&options.externalPointer?.()&&options.trackingEnabled?.()!==false&&!engine.dragging){
   gazeSamples[0]=desktopPoint.x;gazeSamples[1]=desktopPoint.y;gazeCount=1;desktopDirty=false;
  }
  if(!gazeCount)return;
  const headTransform=head.getAttribute?.('transform')??'',rootTransform=root?.getAttribute?.('transform')??'',viewBox=svg.getAttribute?.('viewBox')??'';
  if(!gazeMatrix||layoutVersion!==gazeLayoutVersion||headTransform!==gazeHead||rootTransform!==gazeRoot||viewBox!==gazeView){gazeMatrix=head.getScreenCTM()?.inverse()??null;gazeLayoutVersion=layoutVersion;gazeHead=headTransform;gazeRoot=rootTransform;gazeView=viewBox;}
  if(gazeMatrix){
   // Preserve approach crossings from every raw sample, but update the gaze
   // target only once. The same cached matrix serves the entire input batch.
   for(let i=0;i<gazeCount;i++){
    const x=gazeSamples[i*2]!,y=gazeSamples[i*2+1]!,px=gazeMatrix.a*x+gazeMatrix.c*y+gazeMatrix.e,py=gazeMatrix.b*x+gazeMatrix.d*y+gazeMatrix.f;
    const reaction=engine.approach(Math.hypot((px-400)/285,(py-360)/300),controller.elapsedSeconds,options.available(),busy()||!unlocked,options.approachProfile?.());if(reaction)react(reaction);
    if(i===gazeCount-1){const gaze=flameGazeAt(px,py);controller.lookAt(gaze.x,gaze.y);}
   }
  }
  gazeCount=0;
 };
 const previousBeforeStep=controller.beforeStep,beforeStep=()=>{previousBeforeStep?.();flush();};controller.beforeStep=beforeStep;
 const resetGaze=()=>{gazeCount=0;if(!options.externalPointer?.())controller.lookAt(0,0);};
 const cancel=()=>{
  nativeDragging=false;
  nativeAnchor=null;
  gazeCount=0;pendingDrag=false;desktopDirty=false;
  const id=engine.pointerId;if(id===null)return;
  const result=engine.release(id,controller.elapsedSeconds,true,busy());pendingDrag=false;releaseCapture(id);
  if(result?.kind==='drag'){controller.endDrag();voice.stop();options.dragEnd?.(result.dizzy);if(result.dizzy){stage('recovering');options.recoverDizzy(true);}else stage('idle');}
 };
 const blur=()=>{if(!nativeDragging)cancel();resetGaze();};
 const visibility=()=>{if(document.hidden)blur();};
 const invalidate=()=>{layoutVersion++;dragMatrixDirty=true;if(engine.dragging)pendingDrag=true;if(desktopPoint)desktopDirty=true;};
 const resize=()=>{if(!nativeDragging)cancel();dragMatrix=null;invalidate();};
 const observer=typeof ResizeObserver==='undefined'?null:new ResizeObserver(invalidate);
 for(let owner:Element|null=area;owner;owner=owner.parentElement)observer?.observe(owner);
 const key=(event:KeyboardEvent)=>{
  if(disposed||controller.paused||event.repeat||event.target!==area||!['Enter',' '].includes(event.key))return;
  event.preventDefault();unlocked=true;void voice.unlock();const reaction=engine.tap(controller.elapsedSeconds,busy());if(reaction)react(reaction);
 };
 area.addEventListener('pointerdown',down);area.addEventListener('pointermove',move);
 area.addEventListener('pointerup',finish);area.addEventListener('pointercancel',finish);area.addEventListener('lostpointercapture',finish);area.addEventListener('keydown',key);
 window.addEventListener('pointermove',track,{passive:true});window.addEventListener('blur',blur);
 window.addEventListener('resize',resize);
 window.addEventListener('scroll',invalidate,{capture:true,passive:true});
 window.visualViewport?.addEventListener('resize',invalidate);window.visualViewport?.addEventListener('scroll',invalidate);
 document.documentElement.addEventListener('pointerleave',resetGaze);document.addEventListener('visibilitychange',visibility);
 const interrupt=()=>{
  nativeDragging=false;
  nativeAnchor=null;
  const id=engine.pointerId,dragging=engine.dragging,dizzy=engine.dizzy;engine.interrupt();
  pendingDrag=false;gazeCount=0;
  if(id!==null)releaseCapture(id);if(dragging){controller.endDrag();options.dragEnd?.(dizzy);}stage('idle');
 };
 return{
  finishNativeDrag(cancelled=false){if(!nativeDragging)return;nativeDragging=false;nativeAnchor=null;const id=engine.pointerId;if(id!==null)complete(id,cancelled||controller.paused);},
  trackNativePointer(x:number,y:number,dpr:number,time:number){
   if(disposed||controller.paused||!nativeDragging||engine.pointerId===null||![x,y,dpr,time].every(Number.isFinite)||dpr<=0)return;
   nativeAnchor??={x,y,localX:dragX,localY:dragY,offset:performance.now()-time};
   const result=engine.move(engine.pointerId,{x:nativeAnchor.localX+(x-nativeAnchor.x)/dpr,y:nativeAnchor.localY+(y-nativeAnchor.y)/dpr},(time+nativeAnchor.offset)/1000,controller.elapsedSeconds,busy());
   if(result.reaction)react(result.reaction,true);
  },
  trackDesktopPointer(x:number,y:number){
   if(disposed||controller.paused||!options.externalPointer?.()||options.trackingEnabled?.()===false||!Number.isFinite(x)||!Number.isFinite(y))return;
   desktopPoint={x,y};desktopDirty=true;
  },
  flush,update(){
   if(disposed||controller.paused)return;
   const cue=engine.dragVoice(controller.elapsedSeconds,busy());if(cue){if(options.dragVoice)options.dragVoice(cue);else voice.play(cue,controller.elapsedSeconds);}
  },
  interrupt,reset(){interrupt();engine.reset();},cancel,
  settled(){if(!engine.dragging)stage('idle');},
  destroy(){
   if(disposed)return;interrupt();disposed=true;desktopPoint=null;desktopDirty=false;engine.destroy();
   area.removeEventListener('pointerdown',down);area.removeEventListener('pointermove',move);area.removeEventListener('pointerup',finish);area.removeEventListener('pointercancel',finish);area.removeEventListener('lostpointercapture',finish);area.removeEventListener('keydown',key);
   window.removeEventListener('pointermove',track);window.removeEventListener('blur',blur);document.documentElement.removeEventListener('pointerleave',resetGaze);document.removeEventListener('visibilitychange',visibility);
   window.removeEventListener('resize',resize);
   window.removeEventListener('scroll',invalidate,true);window.visualViewport?.removeEventListener('resize',invalidate);window.visualViewport?.removeEventListener('scroll',invalidate);observer?.disconnect();
   if(controller.beforeStep===beforeStep)controller.beforeStep=previousBeforeStep;
   voice.stop();delete area.dataset.interactionStage;
  }
 };
}
