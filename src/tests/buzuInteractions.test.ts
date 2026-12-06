import {describe,it,expect,vi,afterEach,beforeEach} from 'vitest';
import {BuzuInteractionEngine} from '../interactions/BuzuInteractionEngine';
import {attachFlameInteractions} from '../interactions/attachFlameInteractions';
import {AnimationController} from '../animation/AnimationController';
import {voiceGroup,type RecordedVoiceCue} from '../audio/recordedVoices';

describe('V1 user-input policy',()=>{
 it('escalates accumulated taps through happy, confused and mild grumpy into a weary sigh',()=>{
  const engine=new BuzuInteractionEngine(()=>0),reactions=Array.from({length:8},(_,i)=>engine.tap(i)!);
  expect(reactions.map(r=>r.stage)).toEqual(['happy','happy','confused','confused','grumpy','grumpy','exasperated','exasperated']);
  expect(reactions[2]!.voiceKey).toBe('confused');expect(reactions[4]!.strength).toBeGreaterThanOrEqual(.42);expect(reactions[4]!.strength).toBeLessThan(.55);
  expect(reactions[0]!.name).not.toBe(reactions[1]!.name);
  expect(reactions[6]).toMatchObject({name:'bored',voiceKey:'bored',speak:true,interrupt:true});
  expect(engine.tap(20)!.stage).toBe('happy');engine.destroy();
 });
 it('accepts each fast tap with a fresh voice request and never waits for the previous recording',()=>{
  const engine=new BuzuInteractionEngine(()=>0);expect(engine.tap(0)?.speak).toBe(true);
  const reactions=Array.from({length:6},(_,i)=>engine.tap((i+1)*.1,true)!);
  expect(reactions.map(r=>r.stage)).toEqual(['happy','confused','confused','grumpy','grumpy','exasperated']);
  expect(reactions.every(r=>r.speak&&r.interrupt)).toBe(true);
  // Merely advancing time produces nothing when no user gesture is active.
  expect(engine.dragVoice(100,false)).toBe(null);
 });
 it('lets explicit clicks interrupt busy speech while keeping the ambient voice cooldown',()=>{
  const engine=new BuzuInteractionEngine(()=>0);expect(engine.tap(0,true)?.speak).toBe(true);
  expect(engine.tap(.05,true)?.speak).toBe(true);expect(engine.tap(.1,true)?.speak).toBe(true);
  expect(engine.landingVoice(.2,false)).toBe(null);expect(engine.landingVoice(5,false)).toBe('drag_land');
 });
 it('retains family variation in friendly and confused reactions across quiet resets',()=>{
  const engine=new BuzuInteractionEngine(()=>0),friendly:string[]=[],confused:string[]=[];
  for(let cycle=0;cycle<5;cycle++){
   friendly.push(engine.tap(cycle*20)!.name);
   engine.tap(cycle*20+1);confused.push(engine.tap(cycle*20+2)!.name);
  }
  for(let i=1;i<5;i++)expect(confused[i]).not.toBe(confused[i-1]);
  expect(friendly.every(name=>['happy','excited'].includes(name))).toBe(true);
 });
 it.each([0,.5,.999999])('never jumps from anger to dancing, laughing or fresh happiness under continued clicks (random %s)',random=>{
  const engine=new BuzuInteractionEngine(()=>random);
  const reactions=Array.from({length:40},(_,i)=>engine.tap(i*.25,true)!);
  for(const reaction of reactions.slice(6)){
   expect(reaction).toMatchObject({stage:'exasperated',name:'bored',voiceKey:'bored',interrupt:true,speak:true});
  }
  // Even the exact boundary stays in context; only a genuinely quiet gap resets.
  expect(engine.tap(17.75)!.stage).toBe('exasperated');
  expect(engine.tap(25.76)!.stage).toBe('happy');
 });
 it.each([30,60,120])('distinguishes gentle and sustained fast dragging at %i pointer samples/s',hz=>{
  for(const [speed,expected] of [[140,false],[1800,true]] as const){
   const engine=new BuzuInteractionEngine(()=>0);engine.press(1,{x:0,y:0},0);let dizzyCount=0;
   for(let i=1;i<=Math.round(hz*.4);i++){const result=engine.move(1,{x:speed*i/hz,y:0},i/hz,i/hz);if(result.reaction?.stage==='dizzy')dizzyCount++;}
   expect(engine.dragging).toBe(true);expect(engine.dizzy).toBe(expected);expect(dizzyCount).toBe(expected?1:0);
   const result=engine.release(1,.5)!;expect(result.kind).toBe('drag');expect(result.dizzy).toBe(expected);expect(engine.pointerId).toBe(null);
  }
 });
 it('recognizes a coalesced fast flick, excludes pointer jitter and rejects another pointer',()=>{
  const engine=new BuzuInteractionEngine(()=>0);engine.press(1,{x:0,y:0},0);
  expect(engine.move(2,{x:400,y:0},.1,.1).dragging).toBe(false);
  expect(engine.move(1,{x:3,y:2},.02,.02).dragging).toBe(false);
  expect(engine.move(1,{x:280,y:0},.1,.1).reaction?.stage).toBe('dizzy');
  expect(engine.move(1,{x:400,y:0},.15,.15).reaction).toBe(null);
 });
 it('does not turn a pause in pointer samples or invalid timestamps into a dizzy spike',()=>{
  const engine=new BuzuInteractionEngine(()=>0);engine.press(1,{x:0,y:0},0);
  engine.move(1,{x:20,y:0},1,1);engine.move(1,{x:21,y:0},1,1);engine.move(1,{x:22,y:0},.9,1.1);
  expect(engine.move(1,{x:23,y:0},1.02,1.12).reaction).toBe(null);expect(engine.dizzy).toBe(false);
  expect(engine.press(2,{x:NaN,y:0},0)).toBe(false);
 });
 it('starts exactly one hanging voice per pickup, even after a recent click, with no airborne interruption',()=>{
  const engine=new BuzuInteractionEngine(()=>0);engine.press(1,{x:0,y:0},0);engine.move(1,{x:20,y:0},.2,.2);
  expect(engine.dragVoice(.3,false)).toBe(null);expect(engine.dragVoice(.5,false)).toBe('drag_suspended');
  expect(engine.dragVoice(1,true)).toBe(null);expect(engine.dragVoice(3,false)).toBe(null);
  expect(engine.dragVoice(5.1,false)).toBe(null);expect(engine.dragVoice(10,false)).toBe(null);
  engine.release(1,10);expect(engine.landingVoice(10,false)).toBe('drag_land');
  engine.tap(10.1);engine.press(2,{x:0,y:0},11);engine.move(2,{x:20,y:0},11.2,11.2);
  expect(engine.dragVoice(11.5,true)).toBe('drag_suspended');
 });
 it('keeps fast-drag dizziness visual while its hanging recording owns speech',()=>{
  const engine=new BuzuInteractionEngine(()=>0);engine.press(1,{x:0,y:0},0);
  expect(engine.move(1,{x:280,y:0},.1,.1).reaction).toMatchObject({stage:'dizzy',speak:false});
  expect(engine.dragVoice(.31,false)).toBe('drag_suspended');
  engine.release(1,.4);expect(engine.dragVoice(20,false)).toBe(null);
 });
 it('requires an outside-to-near crossing and applies chance, hysteresis, availability and cooldown to approach reactions',()=>{
  const engine=new BuzuInteractionEngine(()=>0);
  expect(engine.approach(.5,0,true)).toBe(null);engine.approach(2,0,true);
  expect(engine.approach(.8,.1,true)?.stage).toBe('approach');
  for(let i=1;i<10;i++){engine.approach(2,i,true);expect(engine.approach(.8,i+.1,true)).toBe(null);}
  engine.approach(2,20,true);expect(engine.approach(.8,20.1,false)).toBe(null);
  expect(engine.approach(.8,21,true)).toBe(null);engine.approach(2,22,true);expect(engine.approach(.8,22.1,true)?.stage).toBe('approach');
  const shy=new BuzuInteractionEngine(()=>.9);shy.approach(2,0,true);expect(shy.approach(.8,1,true)).toBe(null);
 });
 it('cancels pending input on reset/interrupt and never emits after destroy',()=>{
  const engine=new BuzuInteractionEngine(()=>0);engine.press(1,{x:0,y:0},0);engine.interrupt();expect(engine.release(1,1)).toBe(null);
  engine.tap(0);engine.reset();expect(engine.tap(0)?.stage).toBe('happy');engine.destroy();
  expect(engine.tap(20)).toBe(null);expect(engine.press(1,{x:0,y:0},1)).toBe(false);expect(engine.approach(.5,30,true)).toBe(null);
 });
});

class Surface extends EventTarget{
 dataset:Record<string,string>={};captures=new Set<number>();onCharacter=true;
 attributes=new Map<string,string>();
 getAttribute(name:string){return this.attributes.get(name)??null;}
 closest(selector:string){return this.onCharacter&&selector==='[data-flame-root]'?this:null;}
 setPointerCapture(id:number){this.captures.add(id);}
 hasPointerCapture(id:number){return this.captures.has(id);}
 releasePointerCapture(id:number){this.captures.delete(id);this.dispatchEvent(pointer('lostpointercapture',0,0,0,id));}
 getScreenCTM(){return{inverse:()=>({a:1,b:0,c:0,d:1,e:0,f:0})};}
}
function pointer(type:string,x=400,y=400,time=0,id=1){
 const event=new Event(type,{cancelable:true});Object.defineProperties(event,{clientX:{value:x},clientY:{value:y},timeStamp:{value:time*1000},pointerId:{value:id},button:{value:0},pointerType:{value:'mouse'}});return event;
}
function key(repeat=false){return Object.assign(new Event('keydown',{cancelable:true}),{key:'Enter',repeat});}
beforeEach(()=>{
 vi.stubGlobal('Element',Surface);vi.stubGlobal('DOMPoint',class{constructor(public x:number,public y:number){}matrixTransform(){return this;}});
 vi.stubGlobal('window',new EventTarget());vi.stubGlobal('document',Object.assign(new EventTarget(),{documentElement:new Surface(),hidden:false}));
});
afterEach(()=>vi.unstubAllGlobals());
function adapter(priorBeforeStep?:()=>void,external=false,native=false){
 const area=new Surface(),controller=new AnimationController(()=>{}),react=vi.fn(),dragStart=vi.fn(),dragEnd=vi.fn(),recoverDizzy=vi.fn();
 const voice={currentCue:null as RecordedVoiceCue|null,unlock:vi.fn(async()=>{}),stop:vi.fn(()=>{voice.currentCue=null;}),play:vi.fn((name:string,_clock:number)=>{voice.currentCue=voiceGroup(name)[0]??null;return voice.currentCue;})};
 controller.beforeStep=priorBeforeStep;
 let available=true,tracking=true;
 const nativeDrag=vi.fn();
 const input=attachFlameInteractions({nativeDrag:()=>native,onNativeDrag:nativeDrag,area:area as unknown as HTMLElement,svg:area as unknown as SVGSVGElement,head:area as unknown as SVGGraphicsElement,controller,voice,react,dragStart,dragEnd,recoverDizzy,available:()=>available,engine:new BuzuInteractionEngine(()=>0),externalPointer:()=>external,trackingEnabled:()=>tracking});
 return{nativeDrag,area,controller,voice,react,dragStart,dragEnd,recoverDizzy,input,setAvailable:(v:boolean)=>{available=v;},setTracking:(v:boolean)=>{tracking=v;}};
}
describe('Flame pointer adapter and lifecycle',()=>{
 it('hands a real drag to the native window without losing gesture ownership or moving the SVG root',()=>{
  const f=adapter(undefined,true,true);f.area.dispatchEvent(pointer('pointerdown',400,400,0));f.area.dispatchEvent(pointer('pointermove',420,400,.1));
  expect(f.nativeDrag).toHaveBeenCalledOnce();expect(f.controller.isDragging).toBe(true);expect(f.area.captures.size).toBe(0);
  f.controller.step(.05);expect(f.controller.state.rootX).toBe(0);expect(f.controller.state.rootY).toBe(0);
  f.input.finishNativeDrag(true);expect(f.controller.isDragging).toBe(false);expect(f.dragEnd).toHaveBeenCalledOnce();expect(f.voice.stop).toHaveBeenCalled();
  f.input.finishNativeDrag();expect(f.dragEnd).toHaveBeenCalledOnce();f.input.destroy();
 });
 it('retains fast-drag dizziness from native screen deltas while the held window follows the cursor',()=>{
  const f=adapter(undefined,true,true),now=vi.spyOn(performance,'now').mockReturnValue(100);
  try{f.area.dispatchEvent(pointer('pointerdown',400,400,0));f.area.dispatchEvent(pointer('pointermove',420,400,.1));f.input.trackNativePointer(1000,1000,2,100);
   for(let i=1;i<=15;i++){f.controller.step(1/60);f.input.trackNativePointer(1000+i*60,1000,2,100+i*1000/60);}
   expect(f.react.mock.calls.some(([r])=>r.stage==='dizzy')).toBe(true);expect(f.controller.state.rootX).toBe(0);
   f.input.finishNativeDrag(true);expect(f.recoverDizzy).toHaveBeenCalledWith(true);
  }finally{f.input.destroy();now.mockRestore();}
 });
 it('tracks off-window desktop input on the existing frame and ignores duplicate browser input',()=>{
  const f=adapter(undefined,true),look=vi.spyOn(f.controller,'lookAt'),matrix=vi.spyOn(f.area,'getScreenCTM');
  window.dispatchEvent(pointer('pointermove',400,360));
  f.input.trackDesktopPointer(-2000,1200);f.input.trackDesktopPointer(-1000,900);
  expect(look).not.toHaveBeenCalled();f.controller.step(1/60);
  expect(look).toHaveBeenCalledOnce();expect(look).toHaveBeenLastCalledWith(-1,1);expect(matrix).toHaveBeenCalledOnce();
  window.dispatchEvent(new Event('blur'));document.documentElement.dispatchEvent(new Event('pointerleave'));
  window.dispatchEvent(pointer('pointermove',1000,0));for(let i=0;i<45;i++)f.controller.step(1/60);
  expect(look).toHaveBeenCalledOnce();expect(f.controller.state.gazeX).toBeLessThan(-.8);expect(f.controller.state.headYaw).toBeLessThan(-10);
  f.input.destroy();
 });
 it('rebases a stationary desktop point after layout changes and yields to captured drag',()=>{
  const f=adapter(undefined,true),look=vi.spyOn(f.controller,'lookAt'),matrix=vi.spyOn(f.area,'getScreenCTM');
  f.input.trackDesktopPointer(500,450);f.controller.step(1/60);expect(matrix).toHaveBeenCalledOnce();
  window.dispatchEvent(new Event('scroll'));f.controller.step(1/60);expect(matrix).toHaveBeenCalledTimes(2);
  f.area.dispatchEvent(pointer('pointerdown'));f.area.dispatchEvent(pointer('pointermove',450,400,.3));
  look.mockClear();f.input.trackDesktopPointer(-1000,1000);f.controller.step(1/60);expect(look).not.toHaveBeenCalled();
  f.area.dispatchEvent(pointer('pointerup',450,400,.4));f.controller.step(1/60);expect(look).toHaveBeenLastCalledWith(-1,1);f.input.destroy();
 });
 it('does no desktop gaze work when disabled/paused/cancelled/destroyed and never restarts a pending old point',()=>{
  const f=adapter(undefined,true),matrix=vi.spyOn(f.area,'getScreenCTM');
  f.input.trackDesktopPointer(500,450);f.setTracking(false);f.controller.step(1/60);expect(matrix).not.toHaveBeenCalled();
  f.setTracking(true);f.controller.pause();f.input.trackDesktopPointer(900,800);f.controller.resume();f.controller.step(1/60);expect(matrix).not.toHaveBeenCalled();
  f.input.trackDesktopPointer(500,450);f.input.cancel();f.controller.step(1/60);expect(matrix).not.toHaveBeenCalled();
  f.input.destroy();f.input.trackDesktopPointer(500,450);f.controller.step(1/60);expect(matrix).not.toHaveBeenCalled();
 });
 it('batches high-frequency gaze input into the existing frame while retaining every approach crossing',()=>{
  const previous=vi.fn(),f=adapter(previous),matrix=vi.spyOn(f.area,'getScreenCTM'),look=vi.spyOn(f.controller,'lookAt');
  for(let i=0;i<1500;i++)window.dispatchEvent(pointer('pointermove',1100,360,i*.0001));
  window.dispatchEvent(pointer('pointermove',400,360,.2));expect(matrix).not.toHaveBeenCalled();expect(f.react).not.toHaveBeenCalled();
  f.controller.step(1/60);expect(previous).toHaveBeenCalledOnce();expect(matrix).toHaveBeenCalledOnce();expect(look).toHaveBeenCalledOnce();expect(f.react).toHaveBeenCalledOnce();
  for(let i=0;i<60;i++)f.controller.step(1/60);expect(matrix).toHaveBeenCalledOnce();
  f.input.destroy();expect(f.controller.beforeStep).toBe(previous);f.controller.step(1/60);expect(look).toHaveBeenCalledOnce();
 });
 it('reuses gaze coordinates until head, root, viewport or layout changes',()=>{
  const f=adapter(),matrix=vi.spyOn(f.area,'getScreenCTM');f.setAvailable(false);
  const move=()=>{window.dispatchEvent(pointer('pointermove',450,380));f.controller.step(1/60);};
  move();move();expect(matrix).toHaveBeenCalledTimes(1);
  f.area.attributes.set('transform','rotate(3)');move();expect(matrix).toHaveBeenCalledTimes(2);
  f.area.attributes.set('viewBox','0 0 900 1280');move();expect(matrix).toHaveBeenCalledTimes(3);
  window.dispatchEvent(new Event('scroll'));move();expect(matrix).toHaveBeenCalledTimes(4);
  f.input.destroy();
 });
 it('applies only the latest drag target before springs advance and refreshes it on scroll',()=>{
  const f=adapter(),dragTo=vi.spyOn(f.controller,'dragTo'),matrix=vi.spyOn(f.area,'getScreenCTM');f.area.dispatchEvent(pointer('pointerdown'));
  for(let i=1;i<=20;i++)f.area.dispatchEvent(pointer('pointermove',400+i*3,400-i,i/60));
  expect(dragTo).not.toHaveBeenCalled();f.controller.step(1/60);expect(dragTo).toHaveBeenCalledOnce();expect(dragTo).toHaveBeenLastCalledWith(42,-14);expect(f.controller.state.rootX).toBeGreaterThan(0);
  expect(matrix).toHaveBeenCalledTimes(1);window.dispatchEvent(new Event('scroll'));expect(matrix).toHaveBeenCalledTimes(1);
  f.controller.step(1/60);expect(matrix).toHaveBeenCalledTimes(2);expect(dragTo).toHaveBeenCalledTimes(2);
  f.input.cancel();f.controller.step(1/60);expect(dragTo).toHaveBeenCalledTimes(2);f.input.destroy();
 });
 it('drops queued hover work on cancellation and never drains it while paused or after destruction',()=>{
  const f=adapter(),matrix=vi.spyOn(f.area,'getScreenCTM');window.dispatchEvent(pointer('pointermove',450,380));f.input.cancel();f.controller.step(1/60);expect(matrix).not.toHaveBeenCalled();
  f.controller.pause();window.dispatchEvent(pointer('pointermove',470,380));f.controller.resume();f.controller.step(1/60);expect(matrix).not.toHaveBeenCalled();
  window.dispatchEvent(pointer('pointermove',480,380));f.input.destroy();f.controller.step(1/60);expect(matrix).not.toHaveBeenCalled();
 });
 it('reads the stable SVG coordinate frame once per drag and skips ignored head-layout reads while held',()=>{
  const f=adapter(),matrix=vi.spyOn(f.area,'getScreenCTM');
  f.area.dispatchEvent(pointer('pointerdown'));expect(matrix).toHaveBeenCalledTimes(1);
  for(let i=1;i<=20;i++){
   f.area.dispatchEvent(pointer('pointermove',400+i*8,400-i,i/60));
   window.dispatchEvent(pointer('pointermove',400+i*8,400-i,i/60));
   f.controller.step(1/60);f.input.update();
  }
  expect(f.controller.isDragging).toBe(true);expect(matrix).toHaveBeenCalledTimes(1);
  f.area.dispatchEvent(pointer('pointerup',560,380,.4));expect(matrix).toHaveBeenCalledTimes(1);
  window.dispatchEvent(pointer('pointermove',500,400,.5));expect(matrix).toHaveBeenCalledTimes(1);f.controller.step(1/60);expect(matrix).toHaveBeenCalledTimes(2);f.input.destroy();
 });
 it('cancels a captured drag if resize invalidates its coordinate frame, then measures the next grab afresh',()=>{
  const f=adapter(),matrix=vi.spyOn(f.area,'getScreenCTM');f.area.dispatchEvent(pointer('pointerdown'));f.area.dispatchEvent(pointer('pointermove',440,380,.4));
  window.dispatchEvent(new Event('resize'));
  expect(f.controller.isDragging).toBe(false);expect(f.area.captures.size).toBe(0);expect(f.dragEnd).toHaveBeenCalledOnce();
  f.area.dispatchEvent(pointer('pointerup',440,380,.5));expect(f.react).not.toHaveBeenCalled();
  f.area.dispatchEvent(pointer('pointerdown',440,380,1));expect(matrix).toHaveBeenCalledTimes(2);
  f.input.destroy();
 });
 it('dispatches every rapid click immediately and never replays old requests from the render loop',()=>{
  const f=adapter();f.react.mockImplementation(reaction=>{if(reaction.speak)f.voice.play(reaction.voiceKey,f.controller.elapsedSeconds);else f.voice.stop();});
  const tap=(time:number)=>{f.area.dispatchEvent(pointer('pointerdown',400,400,time));f.area.dispatchEvent(pointer('pointerup',400,400,time+.01));};
  const advance=(seconds:number)=>{for(let i=0;i<Math.round(seconds*60);i++){f.controller.step(1/60);f.input.update();}};
  tap(0);expect(f.voice.currentCue).not.toBe(null);
  for(let i=1;i<=6;i++){advance(.1);tap(i*.1);}
  expect(f.react).toHaveBeenCalledTimes(7);expect(f.voice.play).toHaveBeenCalledTimes(7);
  expect(f.react.mock.calls[6]![0]).toMatchObject({stage:'exasperated',name:'bored',voiceKey:'bored',speak:true,interrupt:true});
  expect(f.voice.currentCue?.name).toBe(f.react.mock.calls[6]![0].voiceKey);
  f.voice.currentCue=null;advance(7);expect(f.react).toHaveBeenCalledTimes(7);expect(f.voice.play).toHaveBeenCalledTimes(7);f.input.destroy();
 });
 it.each(['interrupt','reset','cancel','destroy'] as const)('cannot produce a late click response after %s',method=>{
  const f=adapter();f.voice.currentCue=voiceGroup('happy')[0]!;
  f.area.dispatchEvent(key());expect(f.react).toHaveBeenCalledTimes(1);f.input[method]();f.voice.currentCue=null;
  for(let i=0;i<400;i++){f.controller.step(1/60);f.input.update();}expect(f.react).toHaveBeenCalledTimes(1);f.input.destroy();
 });
 it('dispatches a muted click visually without requiring an audio admission',()=>{
  const f=adapter();f.react.mockImplementation(()=>f.voice.stop());f.area.dispatchEvent(key());
  expect(f.react).toHaveBeenCalledTimes(1);f.input.update();expect(f.react).toHaveBeenCalledTimes(1);expect(f.voice.play).not.toHaveBeenCalled();f.input.destroy();
 });
 it('does not interrupt an animation on press/jitter and taps only once despite reentrant lost capture',()=>{
  const f=adapter();f.controller.play('wave');f.area.dispatchEvent(pointer('pointerdown'));
  expect(f.controller.machine.current).toBe('wave');expect(f.voice.stop).not.toHaveBeenCalled();expect(f.controller.isDragging).toBe(false);
  f.area.dispatchEvent(pointer('pointermove',402,401,.03));f.area.dispatchEvent(pointer('pointerup',402,401,.1));
  expect(f.react).toHaveBeenCalledTimes(1);expect(f.react.mock.calls[0]![0].stage).toBe('happy');expect(f.area.captures.size).toBe(0);f.input.destroy();
 });
 it('recognizes release movement without a move event and excludes secondary pointers and cancelled taps',()=>{
  const f=adapter();f.area.dispatchEvent(pointer('pointerdown'));f.area.dispatchEvent(pointer('pointermove',500,300,.2,2));
  expect(f.dragStart).not.toHaveBeenCalled();f.area.dispatchEvent(pointer('pointerup',440,390,.3));
  expect(f.dragStart).toHaveBeenCalledTimes(1);expect(f.react).not.toHaveBeenCalled();expect(f.controller.isDragging).toBe(false);
  f.area.dispatchEvent(pointer('pointerdown',400,400,1));f.area.dispatchEvent(pointer('pointercancel',400,400,1.1));expect(f.react).not.toHaveBeenCalled();f.input.destroy();
 });
 it.each(['pointercancel','lostpointercapture'])('recovers an actual dizzy drag on %s without a landing voice',event=>{
  const f=adapter();f.area.dispatchEvent(pointer('pointerdown'));f.area.dispatchEvent(pointer('pointermove',680,400,.1));
  expect(f.controller.isDragging).toBe(true);expect(f.react).toHaveBeenCalledTimes(1);expect(f.react.mock.calls[0]![0].stage).toBe('dizzy');
  f.area.dispatchEvent(pointer(event,680,400,.2));expect(f.recoverDizzy).toHaveBeenCalledWith(true);expect(f.controller.isDragging).toBe(false);
  expect(f.voice.play).not.toHaveBeenCalled();f.input.destroy();
 });
 it('retains smooth controller movement for gentle dragging and springs home on release',()=>{
  const f=adapter();f.area.dispatchEvent(pointer('pointerdown'));f.area.dispatchEvent(pointer('pointermove',440,380,.4));
  expect(f.controller.isDragging).toBe(true);for(let i=0;i<45;i++){f.controller.step(1/60);f.input.update();}
  expect(f.controller.state.rootX).toBeGreaterThan(20);expect(f.controller.state.rootX).toBeLessThan(40);expect(f.react).not.toHaveBeenCalled();
  expect(f.voice.play.mock.calls.filter(([name])=>name==='drag_suspended')).toHaveLength(1);
  f.area.dispatchEvent(pointer('pointerup',440,380,.9));for(let i=0;i<180;i++)f.controller.step(1/60);
  expect(f.controller.state.rootX).toBeCloseTo(0,2);expect(f.controller.isDragging).toBe(false);f.input.destroy();
 });
 it.each(['pointerup','pointercancel','lostpointercapture'])('ends the held pose and hanging recording on %s without a late replay',event=>{
  const f=adapter();f.area.dispatchEvent(pointer('pointerdown'));f.area.dispatchEvent(pointer('pointermove',440,380,.4));
  for(let i=0;i<30;i++){f.controller.step(1/60);f.input.update();}
  expect(f.voice.currentCue?.name).toBe('drag_suspended');
  f.area.dispatchEvent(pointer(event,440,380,.6));
  expect(f.dragEnd).toHaveBeenCalledOnce();expect(f.dragEnd).toHaveBeenCalledWith(false);expect(f.voice.currentCue).toBe(null);
  for(let i=0;i<100;i++){f.controller.step(1/60);f.input.update();}expect(f.voice.play).toHaveBeenCalledTimes(1);f.input.destroy();
 });
 it('triggers dizzy recovery once after rapid dragging and never classifies release as a tap',()=>{
  const f=adapter();f.area.dispatchEvent(pointer('pointerdown'));f.area.dispatchEvent(pointer('pointermove',680,400,.1));f.area.dispatchEvent(pointer('pointermove',850,400,.18));
  f.area.dispatchEvent(pointer('pointerup',850,400,.2));expect(f.react).toHaveBeenCalledTimes(1);expect(f.recoverDizzy).toHaveBeenCalledTimes(1);expect(f.recoverDizzy).toHaveBeenCalledWith(false);
  expect(f.area.dataset.interactionStage).toBe('recovering');expect(f.voice.play).not.toHaveBeenCalled();f.input.destroy();
 });
 it('keeps mouse tracking, yields approach reactions to manual controls and suppresses keyboard repeat',()=>{
  const f=adapter();f.setAvailable(false);window.dispatchEvent(pointer('pointermove',1100,360,0));window.dispatchEvent(pointer('pointermove',400,360,.1));f.controller.step(1/60);expect(f.react).not.toHaveBeenCalled();
  f.setAvailable(true);window.dispatchEvent(pointer('pointermove',1100,360,.2));window.dispatchEvent(pointer('pointermove',400,360,.3));f.controller.step(1/60);expect(f.react).toHaveBeenCalledTimes(1);
  window.dispatchEvent(pointer('pointermove',1000,700,.4));for(let i=0;i<40;i++)f.controller.step(1/60);expect(f.controller.state.gazeX).toBeGreaterThan(.5);
  f.area.dispatchEvent(key(true));expect(f.react).toHaveBeenCalledTimes(1);f.input.destroy();
 });
 it('releases capture on manual override, blur and destroy, then removes every global listener',()=>{
  const f=adapter(),removeWindow=vi.spyOn(window,'removeEventListener'),removeDocument=vi.spyOn(document,'removeEventListener');
  f.area.dispatchEvent(pointer('pointerdown'));f.area.dispatchEvent(pointer('pointermove',440,400,.3));f.input.interrupt();expect(f.area.captures.size).toBe(0);expect(f.controller.isDragging).toBe(false);
  f.area.dispatchEvent(pointer('pointerdown',400,400,1));f.area.dispatchEvent(pointer('pointermove',440,400,1.3));window.dispatchEvent(new Event('blur'));expect(f.controller.isDragging).toBe(false);
  f.area.dispatchEvent(pointer('pointerdown',400,400,2));f.input.destroy();expect(f.area.captures.size).toBe(0);expect(f.area.dataset.interactionStage).toBeUndefined();
  const count=f.react.mock.calls.length;f.area.dispatchEvent(key());f.area.dispatchEvent(pointer('pointerdown'));window.dispatchEvent(pointer('pointermove',400,360,3));f.input.update();expect(f.react).toHaveBeenCalledTimes(count);
  expect(removeWindow.mock.calls.map(([type])=>type)).toEqual(expect.arrayContaining(['pointermove','blur']));expect(removeDocument.mock.calls.map(([type])=>type)).toContain('visibilitychange');
 });
});
