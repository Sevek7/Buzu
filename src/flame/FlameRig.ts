import type {RecordedVoiceCue} from '../audio/recordedVoices';
import {flameAccessories,type AccessoryChoice} from './flameAccessories';
import {retimeActionAge} from '../animation/actionTiming';
import {FlameOutfitColors,validOutfitColor,tintClothPaint} from './flameOutfitColors';
import type {CharacterState} from '../character/characterTypes';
import {advanceSpring,spring} from '../animation/spring';
import {flameArmPoses,flameArmGeometry,flameArmJoints,flameArmFromJoints,blendFlameArmJoints,flameArmTransitionDuration,clampFlameArmJoints,flameNeutralArmJoints,flameShoulderInset,type FlameArmPose,type FlameArmJoints} from './flameArms';
import {flameHandGeometry} from './flameHands';
import {flameSteamPose} from './flameSteam';
import {flameSleepPose} from './flameSleep';
import {flameBodyHeat} from './flameBodyHeat';
import {flameMouthGeometry} from './flameMouth';
import {flameKissArm} from './flameKissArm';
import {flameNinjaAttachment} from './flameNinjaAttachment';
import {flameHeadphoneBand,flameHeadphonePose,type FlameOutfit} from './flameOutfit';
import {drawFlamePerformance,flameSneezeBeat,flameKissSend,flameSleepYawn} from './flamePerformanceDrawing';
import {flameTrackingVolume} from './flamePerspective';
import {clamp,smooth,facePoses,projectFace,flameHeadGeometry,flameTearPose,type FlameExpression,type FlameFace} from './flameDesign';
const n=(value:number)=>Number.isFinite(value)?Math.round(value*100)/100:0;
// A hundredth of a drawing unit is tiny; a hundredth of a scale is a visible jump.
const scaleValue=(value:number)=>Number.isFinite(value)?Math.round(value*100000)/100000:1;
const lensRestJoints=flameArmJoints({x:-167,y:-12,elbowX:-135,elbowY:115,wrist:0,bendSide:-1});
const bookRestJoints=flameArmJoints({x:-135,y:135,elbowX:-130,elbowY:145,wrist:0,bendSide:-1});
const caseRestJoints=flameArmJoints({x:-145,y:220,elbowX:-110,elbowY:140,wrist:0,bendSide:1});
const faceKeys=Object.keys(facePoses.neutral) as (keyof FlameFace)[];

/** New artwork adapter only. Time, action blending and lifecycle belong to the
 * existing AnimationController; this class never schedules a frame or timer. */
export class FlameRig{
  private parts=new Map<string,SVGElement>();
  private bodyParts=new Set<string>();
  private painted=new WeakMap<SVGElement,Map<string,string>>();
  private display=new Map<string,string>();private transparent=new Set<string>();
  private view=spring(0);private targetView=0;private cape=true;private bodyVisible=true;
  private face:FlameFace={...facePoses.neutral};private targetFace:FlameFace={...facePoses.neutral};
  private phase:number|null=null;private lastState:CharacterState|null=null;
  private flameStrength=1;
  private voiceCue:RecordedVoiceCue|null=null;private voiceTarget=0;private voiceActive=false;private voiceWeight=0;private voiceLevel=0;
  clearVoice(){this.voiceCue=null;this.voiceActive=false;this.voiceTarget=this.voiceWeight=this.voiceLevel=0;}
  setVoiceCue(cue:RecordedVoiceCue|null){this.voiceCue=cue;}
  setVoiceLevel(active:boolean,level:number){this.voiceActive=active;this.voiceTarget=clamp(level,0,1);}
  private gestureAge(name:'kiss'|'sneeze',age:number){const cue=this.voiceCue?.name===name?this.voiceCue:null;return retimeActionAge(age,name==='kiss'?4.2:4,cue?.timing??null);}
  private outfit:FlameOutfit='cape';
  private accessory:AccessoryChoice='default';
  private accessories=flameAccessories('cape');
  private cinemaGlasses=false;
  private outfitColors?:FlameOutfitColors;
  private ninjaHandPaint={outline:'#9261a9',crease:'#b68ecb',shine:'#c9a3dc'};
  private flameTimeOffset=0;
  private heldPropWeight=0;
  private bodyPhase:number|null=null;private manualPhases:Array<number|null>=[null,null];
  private performanceStarts={kiss:0,sneeze:0,sleepy:0};
  private arms=flameArmPoses.neutral.map(p=>({...p}));private targetArms=flameArmPoses.neutral;
  private fromFace={...this.face};private fromArms=this.arms.map(p=>({...p}));
  private fromArmJoints=this.fromArms.map(p=>flameArmJoints(p));private targetArmJoints=this.targetArms.map(p=>flameArmJoints(p));private lastArmBlend=-1;
  private armGeometryCache=Array.from({length:2},()=>({key:null as FlameArmJoints|null,value:null as ReturnType<typeof flameArmGeometry>|null}));
  private handGeometryCache=Array.from({length:2},()=>({open:NaN,wrist:NaN,value:null as ReturnType<typeof flameHandGeometry>|null}));
  private flameCache:{time:number;reduced:boolean;strength:number;angle:number;value:ReturnType<typeof flameHeadGeometry>}|null=null;
  private paintedHeat=NaN;
  private metadataOutfit:FlameOutfit|null=null;private metadataBodyVisible:boolean|null=null;
  private readonly performanceWriter={attr:(part:string,key:string,value:string|number)=>this.attr(part,key,value),opacity:(part:string,value:number)=>this.opacity(part,value)};
  private readonly performanceAges={kiss:0,sneeze:0};
  private transitionAge=1;private transitionDuration=.95;private armTransitionDuration=.95;
  private jointGuides=false;
  private jointOverrides=[0,1].map(()=>({target:null as FlameArmJoints|null,current:{...flameNeutralArmJoints},weight:0}));
  constructor(private svg:SVGSVGElement){svg.querySelectorAll<SVGElement>('[data-flame-part]').forEach(el=>{
    const part=el.dataset.flamePart!;this.parts.set(part,el);this.display.set(part,el.getAttribute?.('display')??'inline');
    if(el.closest?.('[data-flame-part="body"],[data-flame-part="ground"],[data-flame-part="faceHandOverlay"],[data-flame-part="wish"],[data-flame-part="performanceBody"]'))this.bodyParts.add(part);
  });this.bodyParts.add('faceHandClip');this.bodyParts.add('sportsBall');}
  private paint(node:SVGElement|undefined,key:string,value:string){
    if(!node)return;
    let previous=this.painted.get(node);if(!previous){previous=new Map();this.painted.set(node,previous);}
    if(previous.get(key)===value)return;
    node.setAttribute(key,value);previous.set(key,value);
  }
  private attr(part:string,key:string,value:string|number){
    if(!this.bodyVisible&&this.bodyParts.has(part)&&key!=='display')return;
    let text=typeof value==='number'?String(n(value)):value;
    if(key==='display'){this.display.set(part,text);if(this.transparent.has(part))text='none';}
    this.paint(this.parts.get(part),key,text);
  }
  private opacity(part:string,value:number){
    if(!this.bodyVisible&&this.bodyParts.has(part))return;
    const text=String(scaleValue(clamp(value,0,1)));
    const node=this.parts.get(part);if(node&&this.painted.get(node)?.get('opacity')===text)return;
    if(text==='0')this.transparent.add(part);else this.transparent.delete(part);
    this.attr(part,'opacity',text);
    // Omit fully transparent SVG subtrees from paint/filter processing. Keep
    // independent head-only/outfit display decisions when opacity returns.
    this.paint(this.parts.get(part),'display',text==='0'?'none':this.display.get(part)??'inline');
  }
  setView(angle:number,immediate=false){
    if(!Number.isFinite(angle))return;
    const delta=((angle-this.targetView+540)%360+360)%360-180;this.targetView+=delta;
    if(immediate){this.view.value=this.targetView;this.view.velocity=0;}
    if(this.lastState)this.render(this.lastState);
  }
  setCape(visible:boolean){this.setOutfit(visible?'cape':'bare');}
  setOutfit(outfit:FlameOutfit){this.outfit=outfit;this.accessories=flameAccessories(outfit,this.accessory);this.cape=outfit==='cape';if(this.lastState)this.render(this.lastState);}
  setAccessories(choice:AccessoryChoice='default'){if(this.accessory===choice)return;this.accessory=choice;this.accessories=flameAccessories(this.outfit,choice);this.metadataOutfit=null;if(this.lastState)this.render(this.lastState);}
  setCinemaGlasses(active:boolean){
    if(this.cinemaGlasses===active)return;
    this.cinemaGlasses=active;this.attr('cinemaGlasses','display',active?'inline':'none');
    if(this.lastState)this.render(this.lastState);
  }
  setOutfitColor(outfit:FlameOutfit,color:string|null){
    if(!this.outfitColors&&validOutfitColor(color))this.outfitColors=new FlameOutfitColors(this.svg);
    this.outfitColors?.set(outfit,color);
    if(outfit==='ninja'){
      for(const [key,original] of Object.entries({outline:'#9261a9',crease:'#b68ecb',shine:'#c9a3dc'}) as [keyof typeof this.ninjaHandPaint,string][])this.ninjaHandPaint[key]=validOutfitColor(color)?tintClothPaint(original,color):original;
      if(this.lastState)this.render(this.lastState);
    }
  }
  setBodyVisible(visible:boolean){
    if(visible===this.bodyVisible)return;
    this.bodyVisible=visible;
    if(visible){this.sampleArmTransition();this.catchUpHiddenBody();}
    if(this.lastState)this.render(this.lastState);
  }
  setFlameStrength(value:number){this.flameStrength=clamp(value,0,1.5);if(this.lastState)this.render(this.lastState);}
  setArmJoints(side:'Left'|'Right',pose:FlameArmJoints|null,immediate=false){
    if(!this.bodyVisible)this.catchUpHiddenBody();
    const control=this.jointOverrides[side==='Left'?0:1]!;control.target=pose?clampFlameArmJoints(pose):null;
    if(immediate){control.weight=pose?1:0;if(control.target)control.current={...control.target};}
    if(this.lastState)this.render(this.lastState);
  }
  setJointGuides(visible:boolean){this.jointGuides=visible;if(this.lastState)this.render(this.lastState);}
  resetArmJoints(){for(const control of this.jointOverrides){control.target=null;control.weight=0;}this.jointGuides=false;if(this.lastState)this.render(this.lastState);}
  setExpression(name:FlameExpression,immediate=false,duration=.95,strength=1){
    if(!this.bodyVisible){this.sampleArmTransition();this.catchUpHiddenBody();}
    if(name==='kiss'&&this.face.kiss>0)this.arms[0]=flameKissArm(this.arms[0]!,this.gestureAge('kiss',Math.max(0,(this.phase??0)-this.performanceStarts.kiss)),this.face.kiss,this.lastState?.reducedMotion??false).pose;
    if(name==='kiss'||name==='sneeze'||name==='sleepy')this.performanceStarts[name]=this.phase??0;
    this.fromFace={...this.face};this.fromArms=this.arms.map(p=>({...p}));this.targetFace={...facePoses[name]};this.targetArms=flameArmPoses[name];
    this.fromArmJoints=this.fromArms.map(p=>flameArmJoints(p));this.targetArmJoints=this.targetArms.map(p=>flameArmJoints(p));this.lastArmBlend=-1;
    const amount=clamp(strength,0,1);
    if(amount<1)for(const key of Object.keys(this.targetFace) as (keyof FlameFace)[])this.targetFace[key]=facePoses.neutral[key]+(this.targetFace[key]-facePoses.neutral[key])*amount;
    this.transitionDuration=clamp(duration,.1,3);
    this.armTransitionDuration=Math.max(this.transitionDuration,...this.fromArmJoints.map((p,i)=>flameArmTransitionDuration(p,this.targetArmJoints[i]!,this.transitionDuration)));
    this.transitionAge=immediate?this.armTransitionDuration:0;
    if(immediate){this.face={...this.targetFace};this.arms=this.targetArms.map(p=>({...p}));}if(this.lastState)this.render(this.lastState);
  }
  private sampleArmTransition(){
    const a=Math.min(1,this.transitionAge/this.armTransitionDuration),blend=a*a*a*(a*(a*6-15)+10);
    if(blend!==this.lastArmBlend){for(let i=0;i<2;i++)this.arms[i]=flameArmFromJoints(blendFlameArmJoints(this.fromArmJoints[i]!,this.targetArmJoints[i]!,blend));this.lastArmBlend=blend;}
  }
  private catchUpHiddenBody(){
    const time=this.phase??0,dt=Math.max(0,time-(this.bodyPhase??time));
    const hold=['detective','scholar','business'].includes(this.outfit)&&this.targetArms===flameArmPoses.neutral?1:0;
    this.heldPropWeight+= (hold-this.heldPropWeight)*(1-Math.exp(-dt*2));this.bodyPhase=time;
    for(const [i,control] of this.jointOverrides.entries()){
      const delta=Math.max(0,time-(this.manualPhases[i]??time));
      control.weight+=((control.target?1:0)-control.weight)*(1-Math.exp(-delta*5));
      if(control.target)control.current=blendFlameArmJoints(control.current,control.target,1-Math.exp(-delta*12));
      this.manualPhases[i]=time;
    }
  }
  render(s:CharacterState,maxDelta=.05){
    this.lastState=s;const time=Number.isFinite(s.fxPhase)?s.fxPhase:0,dt=this.phase===null?0:clamp(time-this.phase,0,maxDelta);
    if(this.phase!==null&&time<this.phase)this.flameTimeOffset=0;this.phase=time;
    this.attr('body','display',this.bodyVisible?'inline':'none');this.attr('ground','display',this.bodyVisible?'inline':'none');
    this.attr('faceHandOverlay','display',this.bodyVisible?'inline':'none');this.attr('performanceBody','display',this.bodyVisible?'inline':'none');this.attr('wish','display',this.bodyVisible?'inline':'none');
    this.attr('sportsBall','display',this.bodyVisible&&this.outfit==='sports'?'inline':'none');
    const magician=this.outfit==='magician',detective=this.outfit==='detective',scholar=this.outfit==='scholar',ninja=this.outfit==='ninja',winter=this.outfit==='winter',explorer=this.outfit==='explorer',business=this.outfit==='business';
    const accessories=this.accessories;
    const holdTarget=(detective||scholar||business)&&this.targetArms===flameArmPoses.neutral?1:0;
    if(this.bodyVisible){this.heldPropWeight=s.reducedMotion?holdTarget:this.heldPropWeight+(holdTarget-this.heldPropWeight)*(1-Math.exp(-dt*2));this.bodyPhase=time;}
    if(this.metadataOutfit!==this.outfit||this.metadataBodyVisible!==this.bodyVisible){
    this.metadataOutfit=this.outfit;this.metadataBodyVisible=this.bodyVisible;
    this.paint(this.svg,'viewBox',this.bodyVisible?'0 0 800 1280':winter?'110 0 580 590':detective?'140 15 520 575':magician?'75 -35 650 625':this.outfit==='chef'?'110 0 580 590':accessories.headphones?'95 20 610 570':'140 20 520 570');
    this.paint(this.svg,'data-outfit',this.outfit);
    const magicianLabel=this.bodyVisible?'، قبعة وعباءة بنفسجية وعصا سحرية مضيئة':' وقبعة ساحر بنفسجية';
    this.paint(this.svg,'aria-label',`بوزو برأس لهب وعيون بنفسجية${business?(this.bodyVisible?'، بدلة رسمية كحلي وقميص أبيض وكرافتة حمراء وشنطة جلد':''):explorer?(this.bodyVisible?'، طقم مستكشف أخضر ونظارة وشنطة تخييم':' ونظارة مستكشف'):winter?(this.bodyVisible?'، طقم شتوي بجاكيت مبطن وكوفية وطاقية ببومبون وبوت':' وطاقية شتوية ببومبون'):ninja?(this.bodyVisible?'، بدلة نينجا بنفسجية بقناع وعصابة وحزام ذهبي':' بقناع وعصابة نينجا'):scholar?(this.bodyVisible?'، طقم الباحث بقميص وكرافتة وبنطلون أسود ونظارة وكتاب مفتوح':' ونظارة الباحث الدائرية'):detective?(this.bodyVisible?'، طقم محقق بمعطف بني وقبعة وعدسة مكبرة':' وقبعة محقق بنية'):magician?magicianLabel:this.outfit==='chef'?(this.bodyVisible?'، قبعة شيف وجاكيت أبيض ومريلة ذهبية وأدوات مطبخ':' وقبعة شيف بيضاء'):this.outfit==='sports'&&this.bodyVisible?'، تيشيرت رياضي وردي برقم عشرة وشورت بنفسجي وكرة قدم':this.outfit==='casual'?(this.bodyVisible?'، هودي بنفسجي وسماعات':' وسماعات بنفسجية'):this.outfit==='cape'&&this.bodyVisible?' وكاب بنفسجي بنجمة ذهبية':''}`);
    }
    if(s.reducedMotion){this.view.value=this.targetView;this.view.velocity=0;this.face={...this.targetFace};if(this.bodyVisible)this.arms=this.targetArms.map(p=>({...p}));this.transitionAge=this.armTransitionDuration;this.lastArmBlend=-1;}
    else if(dt>0){
      advanceSpring(this.view,this.targetView,dt,50,15);this.transitionAge=Math.min(this.armTransitionDuration,this.transitionAge+dt);
      const p=Math.min(1,this.transitionAge/this.transitionDuration),blend=p*p*p*(p*(p*6-15)+10);
      for(const key of faceKeys)this.face[key]=this.fromFace[key]+(this.targetFace[key]-this.fromFace[key])*blend;
    }
    if(this.bodyVisible&&!s.reducedMotion&&dt>0)this.sampleArmTransition();
    const f=this.face,p=projectFace(this.view.value),trackingYaw=s.headYaw*.58+(s.reducedMotion?0:Math.cos(time*Math.PI*1.3)*f.dizzy*9),headAngle=this.view.value+trackingYaw,h=projectFace(headAngle);
    const skullVolume=flameTrackingVolume(this.view.value,trackingYaw),pitch=clamp(s.headPitch,-12,12);
    if(this.bodyVisible&&f.heat!==this.paintedHeat){const bodyHeat=flameBodyHeat(f.heat);for(const material of ['Skin','Limb'] as const)for(const [i,color] of bodyHeat[material].entries())this.attr(`body${material}${i}`,'stop-color',color);this.paintedHeat=f.heat;}
    // Integrate only the extra heat speed: multiplying time by heat would jump
    // the wave whenever an expression changes. Neutral returns to normal pace.
    if(!s.reducedMotion)this.flameTimeOffset+=dt*f.heat*1.1;
    const flameTime=s.reducedMotion?0:time+this.flameTimeOffset;
    if(!this.flameCache||this.flameCache.time!==flameTime||this.flameCache.reduced!==s.reducedMotion||this.flameCache.strength!==this.flameStrength||this.flameCache.angle!==headAngle)this.flameCache={time:flameTime,reduced:s.reducedMotion,strength:this.flameStrength,angle:headAngle,value:flameHeadGeometry(flameTime,s.reducedMotion,this.flameStrength,headAngle)};
    const flame=this.flameCache.value;
    this.attr('headContour','d',flame.outline);
    this.attr('flameSweep','d',flame.sweep);this.attr('flameHighlight','d',flame.highlight);this.attr('flameCurl','d',flame.curl);
    this.attr('flameFlow','d',flame.flow);this.opacity('flameFlow',flame.flowOpacity);this.opacity('flameAura',flame.glow);
    for(const [index,position] of flame.flowGradient.entries()){const [x,y]=position.split(' ');this.attr('flameFlowPaint',`x${index+1}`,x!);this.attr('flameFlowPaint',`y${index+1}`,y!);}
    for(const [index,current] of flame.currents.entries()){this.attr(`flameCurrent${index}`,'transform',`translate(${current.position})`);this.opacity(`flameCurrent${index}`,current.opacity);}
    this.opacity('flameHighlight',.48+(flame.glow-.18)*1.5);
    this.attr('headPaint','cx',`${n(50+4*h.cos)}%`);
    this.attr('heatPaint','cx',`${n(50+4*h.cos)}%`);
    this.attr('flamePaint','x1',n((1-h.cos)/2));this.attr('flamePaint','x2',n((1+h.cos)/2));
    const headTilt=clamp(s.headAngle+s.headRoll*.5+f.tilt+(s.reducedMotion?0:Math.sin(time*1.7)*f.whistle*.8),-18,18),bodyTilt=clamp(s.bodyAngle+s.bodyFollow+f.whistle*2.5+(s.reducedMotion?0:Math.sin(time*15)*f.frightened*1.2),-10,10);
    const rootX=clamp(s.rootX*1.15,-145,145),rootY=clamp(s.rootY*1.6,-100,90);
    this.attr('root','transform',`translate(${n(rootX)} ${n(rootY)}) rotate(${n(s.rootRotation)} 400 1170)`);
    this.attr('root','data-view-angle',n(this.view.value));
    if(this.bodyVisible){const bodyTransform=`translate(${n(s.bodyX*2)} ${n(s.bodyY*2)}) translate(400 895) rotate(${n(bodyTilt)}) scale(${scaleValue(p.bodyWidth*s.bodyScaleX)} ${scaleValue(s.bodyScaleY)}) translate(-400 -895)`;
    this.attr('body','transform',bodyTransform);this.attr('faceHandBody','transform',bodyTransform);}
    this.attr('faceHandOverlay','display',this.bodyVisible?'inline':'none');this.opacity('faceHandOverlay',p.visibility*h.visibility);
    const cloth=s.reducedMotion?0:Math.sin(time*2.4)*1.3+s.tailTip*.18+clamp(this.view.velocity*.008,-4,4)+s.wingLeft*.12;
    if(this.bodyVisible){
    for(const cape of ['capeBack','capeOverlay'])this.attr(cape,'transform',`rotate(${n(cloth)} 400 557)`);
    this.opacity('capeBack',this.cape?1:0);this.opacity('capeOverlay',this.cape?1-p.visibility:0);this.opacity('collar',this.cape?1:0);
    this.opacity('collarRear',this.cape?1-p.visibility:0);
    this.opacity('chestMount',smooth(.03,.3,p.cos));
    }
    const casual=this.outfit==='casual',sports=this.outfit==='sports',chef=this.outfit==='chef';
    // These outfits supply the entire clothed trunk silhouette. The wider bare
    // torso underneath must not protrude beside the jersey/shorts join.
    if(this.bodyVisible){
    for(const part of ['torsoSkin','torsoSkinShine'])this.attr(part,'display',sports||chef||magician||detective||ninja||scholar||winter||business?'none':'inline');
    for(const part of ['torsoSkin','torsoSkinShine'])this.attr(part,'clip-path','none');
    }
    if(this.bodyVisible)this.opacity('casualTorso',casual?1:0);this.opacity('casualHeadBack',accessories.headphones?1:0);this.opacity('casualHeadFront',accessories.headphones?1:0);
    const garmentFront=smooth(.03,.6,p.cos),garmentBack=smooth(.03,.6,-p.cos);
    if(this.bodyVisible){
    this.opacity('casualFrontDetails',garmentFront);this.opacity('casualBackDetails',garmentBack);this.opacity('casualHoodFront',garmentFront);this.opacity('casualSideDetails',1-Math.max(garmentFront,garmentBack));
    }
    const garmentTransform=this.bodyVisible?`translate(${n(400+p.sin*90)} 0) scale(${scaleValue(.3+.7*Math.abs(p.cos))} 1) translate(-400 0)`:'';
    if(this.bodyVisible){
    this.attr('casualFrontDetails','transform',garmentTransform);this.attr('casualHoodFront','transform',garmentTransform);
    this.attr('casualSideDetails','transform',`translate(400 0) scale(${p.sin<0?-1:1} 1) translate(-400 0)`);
    this.opacity('sportsTorso',sports?1:0);this.opacity('sportsFrontDetails',garmentFront);this.opacity('sportsBackDetails',garmentBack);
    this.attr('sportsFrontDetails','transform',garmentTransform);this.attr('sportsBackDetails','transform',`translate(${n(400-p.sin*90)} 0) scale(${scaleValue(.3+.7*Math.abs(p.cos))} 1) translate(-400 0)`);
    this.attr('sportsBall','display',sports&&this.bodyVisible?'inline':'none');this.opacity('sportsBall',sports?1:0);this.attr('sportsBall','transform',`translate(${n(400+p.cos*245)} 1111)`);
    }
    if(this.bodyVisible)this.opacity('chefTorso',chef?1:0);this.opacity('chefHat',chef?1:0);this.opacity('chefHatBack',1-h.visibility);
    if(this.bodyVisible){
    this.opacity('chefFrontDetails',garmentFront);this.opacity('chefBackDetails',garmentBack);this.attr('chefFrontDetails','transform',garmentTransform);this.attr('chefBackDetails','transform',`translate(${n(400-p.sin*90)} 0) scale(${scaleValue(.3+.7*Math.abs(p.cos))} 1) translate(-400 0)`);
    this.opacity('magicianTorso',magician?1:0);
    this.opacity('magicianFrontDetails',garmentFront);
    this.attr('magicianFrontDetails','transform',garmentTransform);
    this.opacity('magicianCapeBehind',magician?p.visibility:0);
    this.opacity('magicianCapeRear',magician?1-p.visibility:0);
    for(const part of ['magicianCapeBehind','magicianCapeRear'])this.attr(part,'transform',`rotate(${n(cloth)} 400 557)`);
    }
    this.opacity('magicianHat',magician?1:0);
    this.opacity('magicianHatBadge',smooth(.05,.65,h.cos));
    const hatTilt=`rotate(${n(-7*h.cos)} 400 226)`;
    this.attr('magicianHatTilt','transform',hatTilt);
    this.attr('magicianHeadCut','transform',hatTilt);
    this.attr('headSurface','clip-path',winter?'url(#f-winter-head-cut)':detective?'url(#f-detective-head-cut)':magician?'url(#f-mage-head-cut)':'none');
    if(this.bodyVisible)this.opacity('detectiveTorso',detective?1:0);this.opacity('detectiveHat',detective?1:0);
    if(this.bodyVisible){
    this.opacity('detectiveFrontDetails',garmentFront);this.opacity('detectiveBackDetails',garmentBack);
    this.opacity('detectiveCoatBase',1-garmentBack);
    this.attr('detectiveFrontDetails','transform',garmentTransform);
    this.attr('detectiveBackDetails','transform',`translate(${n(400-p.sin*90)} 0) scale(${scaleValue(.3+.7*Math.abs(p.cos))} 1) translate(-400 0)`);
    }
    this.opacity('detectiveHatFront',h.visibility);this.opacity('detectiveHatBack',1-h.visibility);
    if(this.bodyVisible){
    this.opacity('scholarShirt',scholar?1:0);this.opacity('scholarShirtFront',garmentFront);this.opacity('scholarShirtBack',garmentBack);
    this.attr('scholarShirtFront','transform',garmentTransform);
    this.attr('scholarShirtBack','transform',`translate(${n(400-p.sin*90)} 0) scale(${scaleValue(.3+.7*Math.abs(p.cos))} 1) translate(-400 0)`);
    }
    this.opacity('scholarGlasses',accessories.glasses&&!this.cinemaGlasses?h.visibility:0);
    if(this.bodyVisible){
    this.opacity('scholarWaist',scholar?1:0);this.opacity('scholarWaistFront',garmentFront);this.opacity('scholarWaistBack',garmentBack);
    this.attr('scholarWaistFront','transform',garmentTransform);
    this.attr('scholarWaistBack','transform',`translate(${n(400-p.sin*90)} 0) scale(${scaleValue(.3+.7*Math.abs(p.cos))} 1) translate(-400 0)`);
    }
    this.opacity('ninjaHeadwear',ninja?1:0);if(this.bodyVisible)for(const part of ['ninjaTorso','ninjaCollar'])this.opacity(part,ninja?1:0);
    if(this.bodyVisible){
    for(const part of ['ninjaFrontDetails','ninjaBeltFront','ninjaChestClasp']){this.opacity(part,garmentFront);this.attr(part,'transform',part==='ninjaChestClasp'?`translate(${n(400+p.sin*90)} 612) scale(${scaleValue((.3+.7*Math.abs(p.cos))*.44)} .44)`:garmentTransform);}
    for(const part of ['ninjaBackDetails','ninjaBeltBack']){this.opacity(part,garmentBack);this.attr(part,'transform',`translate(${n(400-p.sin*90)} 0) scale(${scaleValue(.3+.7*Math.abs(p.cos))} 1) translate(-400 0)`);}
    this.opacity('ninjaScarf',ninja?1:0);this.attr('ninjaScarf','transform',`rotate(${n(cloth*1.6)} 374 568) translate(400 0) scale(${p.cos<0?-1:1} 1) translate(-400 0)`);
    }
    this.opacity('ninjaHeadTies',ninja?h.visibility:0);
    if(ninja){const knot=flameNinjaAttachment(flame.outline);this.attr('ninjaHeadTies','transform',`translate(${n(knot.x)} ${n(knot.y)}) rotate(${n(cloth*1.8)})`);}
    this.opacity('ninjaKnotRear',1-h.visibility);this.opacity('ninjaHeadPlate',h.visibility);
    this.attr('ninjaHeadPlate','transform',`translate(${n(h.x+20*h.cos)} 276) scale(${scaleValue(.3+.7*Math.abs(h.cos))} 1)`);
    this.opacity('ninjaMaskFolds',h.visibility);
    for(const part of ['winterHat','winterEarWarmers'])this.opacity(part,winter?1:0);if(this.bodyVisible)for(const part of ['winterTorso','winterScarf'])this.opacity(part,winter?1:0);
    if(this.bodyVisible){
    this.opacity('winterFrontDetails',garmentFront);this.opacity('winterBackDetails',garmentBack);
    this.attr('winterFrontDetails','transform',garmentTransform);
    this.attr('winterBackDetails','transform',`translate(${n(400-p.sin*90)} 0) scale(${scaleValue(.3+.7*Math.abs(p.cos))} 1) translate(-400 0)`);
    this.opacity('winterScarfFront',garmentFront);this.attr('winterScarfFront','transform',garmentTransform);
    this.attr('winterScarfTail','transform',`rotate(${n(cloth*.8)} 482 585)`);
    }
    this.opacity('winterHatLabel',h.visibility);this.opacity('winterHatBack',1-h.visibility);
    this.attr('winterHatLabel','transform',`translate(${n(h.x+20*h.cos)} 245) scale(${scaleValue(.3+.7*Math.abs(h.cos))} 1)`);
    if(this.bodyVisible){
    this.opacity('businessTorso',business?1:0);this.opacity('businessFrontDetails',garmentFront);this.opacity('businessBackDetails',garmentBack);
    this.attr('businessFrontDetails','transform',garmentTransform);
    this.attr('businessBackDetails','transform',`translate(${n(400-p.sin*90)} 0) scale(${scaleValue(.3+.7*Math.abs(p.cos))} 1) translate(-400 0)`);
    }
    if(this.bodyVisible)this.opacity('explorerTorso',explorer?1:0);this.opacity('explorerHeadwear',explorer?1:0);
    if(this.bodyVisible){
    this.opacity('explorerFrontDetails',garmentFront);this.opacity('explorerBackDetails',garmentBack);
    this.attr('explorerFrontDetails','transform',garmentTransform);
    this.opacity('explorerPackBehind',explorer?1:0);this.opacity('explorerPackRear',explorer?garmentBack:0);
    }
    this.opacity('explorerGoggles',h.visibility);this.opacity('explorerBandBack',1-h.visibility);
    this.attr('explorerGoggles','transform',`translate(${n(h.x-400)} ${n(-pitch*.8)}) translate(400 242) scale(${scaleValue(.35+.65*Math.abs(h.cos))} 1) translate(-400 -242)`);
    if(magician&&this.bodyVisible)this.opacity('magicianOrbLight',s.reducedMotion?.85:.85+.15*Math.sin(time*2.8));
    if(this.bodyVisible)for(const [i,side] of (['Left','Right'] as const).entries()){
      const sign=i?1:-1;
      const kissWeight=i?0:f.kiss,kissArm=kissWeight>0?flameKissArm(this.arms[i]!,this.gestureAge('kiss',Math.max(0,time-this.performanceStarts.kiss)),kissWeight,s.reducedMotion):null;
      const control=this.jointOverrides[i]!,targetWeight=control.target?1:0,jointBlend=s.reducedMotion?1:1-Math.exp(-dt*12),weightBlend=s.reducedMotion?1:1-Math.exp(-dt*5);
      control.weight+=(targetWeight-control.weight)*weightBlend;if(Math.abs(control.weight-targetWeight)<.00001)control.weight=targetWeight;
      if(control.target)control.current=blendFlameArmJoints(control.current,control.target,jointBlend);
      this.manualPhases[i]=time;
      const carryMotion=scholar||business?1-this.heldPropWeight*(i?garmentFront:garmentBack)*.82:1;
      const angle=clamp((s[`arm${side}Angle`]*1.30+s[`armShoulder${side}`]*.7)*(1-f.party*.75)*(1-kissWeight),-125,125)*(1-control.weight)*carryMotion;
      const shoulder=400+sign*((108-flameShoulderInset)*Math.abs(p.cos)+16*Math.abs(p.sin))+p.sin*16;
      const reach=1+clamp(s[`armReach${side}`],0,1)*.2*(1-control.weight)*(1-kissWeight);
      const armFrame=`translate(${n(shoulder)} ${n(604+4*(1-reach))}) rotate(${n(angle)} ${i?12:-12} ${n(4*reach)}) scale(${i?-1:1} ${scaleValue(reach)})`;
      for(const layer of ['armBase','arm','armFront']){this.attr(`${layer}${side}`,'transform',armFrame);this.opacity(`${layer}${side}`,i?p.rightVisibility:p.leftVisibility);}
      const authored=kissArm?.pose??this.arms[i]!,activity=clamp(Math.hypot(authored.x+94,authored.y-250)/90,0,1),life=s.reducedMotion?0:Math.sin(time*1.8+i*.5)*2*activity*(1-kissWeight);
      const follow=(1-f.thinking*.85)*(1-kissWeight),pose={...authored,x:authored.x-flameShoulderInset*Math.abs(p.cos)+clamp(s[`arm${side}X`],-60,60)*-sign*1.8*follow,y:authored.y+clamp(s[`arm${side}Y`],-70,70)*1.8*follow+life};
      const automatic=flameArmJoints(pose);automatic.elbow=clamp(automatic.elbow+s[`armBend${side}`]*60*(1-kissWeight),-165,165);automatic.wrist=clamp(automatic.wrist+s[`armHand${side}`]*.45*(1-kissWeight),-35,35);
      // Held outfit props yield to expression acting and manual joints on the
      // same controller clock. Bare and all earlier outfit poses stay intact.
      const lensSide=i?garmentFront:garmentBack;
      const clothed=detective||scholar||business?blendFlameArmJoints(automatic,business?caseRestJoints:scholar?bookRestJoints:lensRestJoints,this.heldPropWeight*lensSide):automatic;
      const joints=blendFlameArmJoints(clothed,control.current,control.weight),cachedArm=this.armGeometryCache[i]!;
      if(!cachedArm.key||cachedArm.key.shoulder!==joints.shoulder||cachedArm.key.elbow!==joints.elbow||cachedArm.key.wrist!==joints.wrist){cachedArm.key=joints;cachedArm.value=flameArmGeometry(flameArmFromJoints(joints));}
      const arm=cachedArm.value!;
      for(const layer of ['explorerSleeveBase','explorerSleeve']){this.opacity(`${layer}${side}`,explorer?1:0);this.attr(`${layer}${side}`,'transform',`translate(-12 4) rotate(${n(joints.shoulder)})`);}
      this.opacity(`explorerShorts${side}`,explorer?1:0);this.opacity(`explorerShoe${side}`,explorer?1:0);
      for(const layer of ['casualSleeveBase','casualSleeve']){this.opacity(`${layer}${side}`,casual?1:0);this.attr(`${layer}${side}`,'transform',`translate(-12 4) rotate(${n(joints.shoulder)})`);}
      for(const layer of ['sportsSleeveBase','sportsSleeve']){this.opacity(`${layer}${side}`,sports?1:0);this.attr(`${layer}${side}`,'transform',`translate(-12 4) rotate(${n(joints.shoulder)})`);}
      this.opacity(`sportsShorts${side}`,sports?1:0);
      for(const layer of ['chefSleeveBase','chefSleeve']){this.opacity(`${layer}${side}`,chef?1:0);this.attr(`${layer}${side}`,'transform',`translate(-12 4) rotate(${n(joints.shoulder)})`);}
      this.opacity(`chefPants${side}`,chef?1:0);this.opacity(`chefUtensil${side}`,chef?smooth(110,210,arm.hand.y):0);
      this.opacity(`magicianPants${side}`,magician?1:0);
      this.opacity(`magicianBoot${side}`,magician?1:0);
      for(const part of ['legSkin','footSkin'])this.attr(`${part}${side}`,'display',magician||detective||ninja||winter||business||(explorer&&part==='footSkin')||(scholar&&part==='legSkin')?'none':'inline');
      for(const part of ['businessSleeveBase','businessSleeve','businessForearm','businessCuff','businessPants','businessShoe'])this.opacity(`${part}${side}`,business?1:0);
      if(business){for(const part of ['businessSleeveBase','businessSleeve'])this.attr(`${part}${side}`,'d',arm.upperOutline);this.attr(`businessForearm${side}`,'d',arm.forearmOutline);}
      for(const part of ['winterSleeveBase','winterSleeve','winterForearm','winterCuff','winterPants','winterBoot'])this.opacity(`${part}${side}`,winter?1:0);
      this.opacity(`winterSleeveShine${side}`,winter?.25:0);this.opacity(`winterForearmShine${side}`,winter?.2:0);
      if(winter){
        for(const part of ['winterSleeveBase','winterSleeve'])this.attr(`${part}${side}`,'d',arm.upperOutline);
        this.attr(`winterSleeveShine${side}`,'d',arm.upperShine);this.attr(`winterForearm${side}`,'d',arm.forearmOutline);this.attr(`winterForearmShine${side}`,'d',arm.forearmShine);
      }
      for(const part of ['ninjaPants','ninjaBoot','ninjaSleeveBase','ninjaSleeve','ninjaForearm','ninjaShoulder','ninjaCuff'])this.opacity(`${part}${side}`,ninja?1:0);
      this.opacity(`ninjaForearmShine${side}`,ninja?.25:0);
      if(ninja){
        for(const part of ['ninjaSleeveBase','ninjaSleeve'])this.attr(`${part}${side}`,'d',arm.upperOutline);
        this.attr(`ninjaForearm${side}`,'d',arm.forearmOutline);this.attr(`ninjaForearmShine${side}`,'d',arm.forearmShine);
        this.attr(`ninjaShoulder${side}`,'transform',`translate(-12 4) rotate(${n(joints.shoulder)})`);
      }
      this.opacity(`scholarPants${side}`,scholar?1:0);
      this.opacity(`detectivePants${side}`,detective?1:0);this.opacity(`detectiveShoe${side}`,detective?1:0);
      for(const part of ['detectiveSleeveBase','detectiveSleeve']){this.opacity(`${part}${side}`,detective?1:0);if(detective)this.attr(`${part}${side}`,'d',arm.upperOutline);}
      this.opacity(`detectiveForearm${side}`,detective?1:0);this.opacity(`detectiveCuff${side}`,detective?1:0);
      if(detective)this.attr(`detectiveForearm${side}`,'d',arm.forearmOutline);
      for(const part of ['scholarSleeveBase','scholarSleeve']){this.opacity(`${part}${side}`,scholar?1:0);if(scholar)this.attr(`${part}${side}`,'d',arm.upperOutline);}
      this.opacity(`scholarForearm${side}`,scholar?1:0);
      if(scholar)this.attr(`scholarForearm${side}`,'d',arm.forearmOutline);
      for(const part of ['magicianSleeveBase','magicianSleeve']){
        this.opacity(`${part}${side}`,magician?1:0);
        if(magician)this.attr(`${part}${side}`,'transform',`translate(-12 4) rotate(${n(joints.shoulder)})`);
      }
      this.attr(`armBaseShape${side}`,'d',arm.upperOutline);this.attr(`armShape${side}`,'d',arm.upperOutline);this.attr(`armShine${side}`,'d',arm.upperShine);
      this.attr(`forearmShape${side}`,'d',arm.forearmOutline);this.attr(`forearmShine${side}`,'d',arm.forearmShine);
      const wrist=joints.shoulder-joints.elbow+joints.wrist,open=clamp((s[`pawOpen${side}`]*(1-kissWeight)+(kissArm?.open??0)*kissWeight+f.excited*.8+f.joy*.5+f.love*.25)*(1-control.weight),0,1),cachedHand=this.handGeometryCache[i]!;
      if(cachedHand.open!==open||cachedHand.wrist!==wrist){cachedHand.open=open;cachedHand.wrist=wrist;cachedHand.value=flameHandGeometry(open,wrist);}
      const hand=cachedHand.value!;
      this.attr(`hand${side}`,'transform',`translate(${n(arm.hand.x)} ${n(arm.hand.y)}) rotate(${n(wrist)}) scale(.9 .9)`);
      const lensClearance=smooth(20,105,-arm.hand.x)*(1-smooth(.05,.3,f.sneeze+f.kiss+f.love+f.worry));
      this.opacity(`detectiveMagnifier${side}`,detective?lensSide*lensClearance:0);
      if(detective)this.attr(`detectiveMagnifier${side}`,'transform',`translate(0 30) rotate(${n(-wrist+(i?-1:1)*(-12-angle))})`);
      this.opacity(`businessCase${side}`,business?this.heldPropWeight*lensSide*(1-control.weight)*smooth(165,205,arm.hand.y):0);
      if(business)this.attr(`businessCase${side}`,'transform',`translate(0 30) rotate(${n(-wrist+(i?-1:1)*-angle)})`);
      const bookVisibility=scholar?lensSide*lensClearance*smooth(30,95,arm.hand.y):0;
      this.opacity(`scholarBook${side}`,bookVisibility);
      // Camera-facing cover choice follows the body, not the holding hand or
      // mouse-driven head turn. Reading pages always face the character.
      this.opacity(`scholarBookOutside${side}`,garmentFront);this.opacity(`scholarBookInside${side}`,garmentBack);
      this.opacity(`scholarCuff${side}`,scholar?1-bookVisibility:0);
      if(scholar)this.attr(`scholarBook${side}`,'transform',`translate(0 29) rotate(${n(-wrist+(i?-1:1)*-angle)})`);
      const staffSide=i?garmentFront:garmentBack;
      const staffClearance=smooth(115,204,arm.hand.y);
      this.opacity(`magicianStaff${side}`,magician?staffSide*staffClearance:0);
      if(magician&&staffSide>0){
        // Hold the shaft at the palm while countering the wrist's rotation.
        const lean=9*sign;
        const staffAngle=(i?-1:1)*(lean-angle)-wrist;
        this.attr(`magicianStaff${side}`,'transform',`translate(0 29) rotate(${n(staffAngle)})`);
      }
      this.attr(`handShape${side}`,'d',hand.outline);this.attr(`handCrease${side}`,'d',hand.crease);this.attr(`handShine${side}`,'d',hand.shine);
      this.attr(`handShape${side}`,'fill',ninja?'url(#f-ninja-cloth)':'url(#f-limb)');this.attr(`handShape${side}`,'stroke',ninja?this.ninjaHandPaint.outline:'#edbfda');
      // The holding palm is behind the cover. Other hands and expression
      // gestures recover in proportion to the prop's existing visibility.
      for(const part of ['handShape','handCrease'])this.opacity(`${part}${side}`,1-bookVisibility);
      this.attr(`handCrease${side}`,'stroke',ninja?this.ninjaHandPaint.crease:'#d998b8');this.attr(`handShine${side}`,'stroke',ninja?this.ninjaHandPaint.shine:'#fff9ef');this.opacity(`handShine${side}`,(ninja?.22:.5)*(1-bookVisibility));
      this.opacity(`joints${side}`,this.jointGuides?1:0);this.attr(`jointLine${side}`,'d',arm.guide);
      this.attr(`elbowJoint${side}`,'cx',arm.elbow.x);this.attr(`elbowJoint${side}`,'cy',arm.elbow.y);this.attr(`wristJoint${side}`,'cx',arm.hand.x);this.attr(`wristJoint${side}`,'cy',arm.hand.y);
      const footX=s[`foot${side}X`]*2+f.whistle*(i?8:-2),footY=s[`foot${side}Y`]*2.4;
      this.attr(`leg${side}`,'transform',`translate(${n(footX)} ${n(footY)}) rotate(${n(s[`foot${side}Angle`]*.55+f.whistle*(i?-3:0))} ${i?480:320} 892)`);
      this.attr(`foot${side}`,'transform',`translate(${i?480:320} 1160) scale(${scaleValue(1+Math.abs(s[`foot${side}ScaleY`]-1)*.35)} ${scaleValue(s[`foot${side}ScaleY`])}) translate(${i?-480:-320} -1160)`);
    }
    const headTransform=`translate(${n(s.headX*1.8)} ${n(s.headY*1.8-pitch*.28)}) translate(400 537) rotate(${n(headTilt)}) scale(${scaleValue(h.headWidth*skullVolume)} ${scaleValue((1+s.breath*.003)*(1-Math.abs(pitch)/12*.035))}) skewX(${n(h.sin*-3)}) translate(-400 -537)`;
    this.attr('head','transform',headTransform);this.attr('headAccessories','transform',headTransform);this.attr('headEffects','transform',headTransform);this.attr('faceHandClip','transform',headTransform);
    for(const part of ['headphoneBandPad','headphoneBand','headphoneBandShine'])this.attr(part,'d',flameHeadphoneBand(headAngle));
    for(const side of ['Left','Right'] as const){
      const cup=flameHeadphonePose(headAngle,side),transform=`translate(${n(cup.x)} ${n(cup.mountY)}) scale(${scaleValue(cup.scaleX*(side==='Right'?-1:1))} 1) rotate(${n(cup.tilt)}) translate(0 ${n(cup.y-cup.mountY)})`;
      if(side==='Left'){
        this.attr('headphoneCushion','transform',`translate(${n(17*cup.depth)} 0) scale(${scaleValue(cup.cushionWidth)} 1)`);
        this.attr('headphoneBarrel','transform',`scale(${scaleValue(cup.depth)} 1)`);
        this.attr('headphoneCircularCap','transform',`translate(${n(-17*cup.depth)} 0) scale(${scaleValue(cup.faceWidth)} 1)`);this.opacity('headphoneCapEmblem',cup.emblem);
      }
      for(const layer of ['Back','Front']){this.attr(`headphone${layer}${side}`,'transform',transform);this.opacity(`headphone${layer}${side}`,layer==='Front'?cup.front:1-cup.front);}
    }
    // Pitch is positive looking up. Move the whole facial mask coherently;
    // the former positive eye/mouth offsets opposed a downward pupil gaze.
    const faceTransform=`translate(0 ${n(-pitch*1.65)}) translate(400 393) scale(1 ${scaleValue(1-Math.abs(pitch)*.0025)}) translate(-400 -393)`;
    this.attr('face','transform',faceTransform);
    this.attr('scholarGlassesFace','transform',faceTransform);this.attr('scholarTempleSurface','transform',faceTransform);
    this.attr('ninjaMaskSurface','transform',faceTransform);
    const maskCenter=h.x+20*h.cos;
    const noseY=466-28*h.visibility,noseWidth=58*(.45+.55*Math.abs(h.cos));
    const maskEdge=`M100 452 Q${n(maskCenter-145)} 484 ${n(maskCenter-noseWidth)} 467 C${n(maskCenter-noseWidth*.6)} 466 ${n(maskCenter-19)} ${n(noseY+5)} ${n(maskCenter-7)} ${n(noseY)} Q${n(maskCenter)} ${n(noseY-3)} ${n(maskCenter+7)} ${n(noseY)} C${n(maskCenter+19)} ${n(noseY+5)} ${n(maskCenter+noseWidth*.6)} 466 ${n(maskCenter+noseWidth)} 467 Q${n(maskCenter+145)} 484 700 452`;
    this.attr('ninjaMaskShape','d',`${maskEdge} V660 H100Z`);this.attr('ninjaMaskTop','d',maskEdge);
    this.attr('ninjaMaskCreases','d',`M220 493 Q${n(maskCenter-70)} 521 ${n(maskCenter-10)} 491 Q${n(maskCenter)} 487 ${n(maskCenter+10)} 491 Q${n(maskCenter+70)} 521 620 493 M250 524 Q${n(maskCenter-60)} 542 ${n(maskCenter)} 529 Q${n(maskCenter+60)} 542 590 524`);
    const rimCenter=h.x+20*h.cos,leftRim=rimCenter-h.spread*1.055,rightRim=rimCenter+h.spread*1.055;
    const leftRimWidth=h.sin<0?h.farEyeWidth:h.nearEyeWidth,rightRimWidth=h.sin>0?h.farEyeWidth:h.nearEyeWidth;
    const bridge=`M${n(leftRim+80*leftRimWidth)} 378 C${n(rimCenter-12)} 367 ${n(rimCenter+12)} 367 ${n(rightRim-80*rightRimWidth)} 378`;
    this.attr('scholarBridge','d',bridge);
    if(this.cinemaGlasses){
      this.opacity('cinemaGlasses',h.visibility);
      this.attr('cinemaGlassesFace','transform',faceTransform);
      this.attr('cinemaBridge','d',bridge);
    }
    this.attr('scholarTempleLeft','d',`M${n(rimCenter-207)} 395 Q${n(leftRim-96*leftRimWidth)} 380 ${n(leftRim-81*leftRimWidth)} 378`);
    this.attr('scholarTempleRight','d',`M${n(rightRim+81*rightRimWidth)} 378 Q${n(rightRim+96*rightRimWidth)} 380 ${n(rimCenter+207)} 395`);
    this.opacity('scholarTempleLeft',1-smooth(.015,.18,-h.sin));this.opacity('scholarTempleRight',1-smooth(.015,.18,h.sin));
    this.opacity('heat',f.heat*.50+f.bashful*.16);
    this.opacity('coolTint',f.frightened*.13+f.heartbroken*.10+f.dizzy*.06);
    const sneezeBeat=f.sneeze*(s.reducedMotion?.85:flameSneezeBeat(this.gestureAge('sneeze',Math.max(0,time-this.performanceStarts.sneeze))));
    const blink=clamp(s.eyeOpen,0,1.13)*(1-sneezeBeat*.98),glance=s.reducedMotion?0:Math.sin(time*.85)*1.5*f.thinking,gx=clamp(s.gazeX,-1,1)*13*(1-f.thinking*.6-f.whistle*.85)+f.thinking*7+glance-f.whistle*(13+(s.reducedMotion?0:Math.sin(time*.8)*2)),gy=clamp(s.gazeY,-1,1)*10*(1-f.thinking*.6-f.whistle*.85)-f.thinking*13-f.whistle*5;
    for(const [i,side] of (['Left','Right'] as const).entries()){
      const sign=i?1:-1,x=h.x+20*h.cos+sign*h.spread*1.055,visibility=h.visibility*(i?h.rightVisibility:h.leftVisibility);
      const eyeWidth=(i?h.sin>0:h.sin<0)?h.farEyeWidth:h.nearEyeWidth;
      const eyeTransform=`translate(${n(x)} 393) scale(${scaleValue(eyeWidth)} 1)`;
      this.attr(`eye${side}`,'transform',eyeTransform);this.opacity(`eye${side}`,visibility);
      this.attr(`scholarRim${side}`,'transform',eyeTransform);this.opacity(`scholarRim${side}`,i?h.rightVisibility:h.leftVisibility);
      if(this.cinemaGlasses){
        this.attr(`cinemaLens${side}`,'transform',eyeTransform);
        this.opacity(`cinemaLens${side}`,i?h.rightVisibility:h.leftVisibility);
      }
      const poseOpen=f.open*(1-(i?0:.12)*f.thinking-(i?.04:.22)*f.whistle),eyeOpen=clamp(poseOpen*blink,0,1.13);
      const expressionClosed=clamp(1-poseOpen,0,1),joyful=clamp(f.joy,0,1);
      const closedEdge=6+4*f.sleep,closedControl=30-92*joyful+12*f.sleep;
      const width=61-10*expressionClosed+(11+10*expressionClosed)*clamp(eyeOpen,0,1);
      const poseBias=68*(1-clamp(poseOpen,0,1))*smooth(0,.35,poseOpen)*clamp(blink,0,1);
      const tilt=(i?-1:1)*(f.heat*18+f.focused*10-f.tear*17-f.worry*12)*smooth(0,.35,eyeOpen);
      const top=closedEdge+(-77-closedEdge)*eyeOpen+poseBias,control=closedControl+(-89-closedControl)*eyeOpen+poseBias+f.heat*7*clamp(blink,0,1);
      const bottom=closedEdge+(88-closedEdge)*eyeOpen,bottomControl=closedControl+(101-closedControl)*eyeOpen;
      const upperLid=`M${n(-width)} ${n(top-tilt)} Q0 ${n(control)} ${n(width)} ${n(top+tilt)}`;
      this.attr(`eyeClip${side}`,'d',`${upperLid} L${n(width)} ${n(bottom)} Q0 ${n(bottomControl)} ${n(-width)} ${n(bottom)}Z`);
      this.opacity(`eyeNormal${side}`,smooth(0,.025,eyeOpen));
      this.attr(`pupil${side}`,'transform',`translate(${n(gx)} ${n(gy)})${f.frightened>0?` scale(${scaleValue(1-f.frightened*.18)})`:''}`);
      this.opacity(`pupil${side}`,1-clamp(f.love*.85+f.dizzy*.95+f.enchanted*.65+f.inspired*.4,0,1));
      this.opacity(`eyeSpiral${side}`,f.dizzy);this.attr(`eyeSpiral${side}`,'transform',`rotate(${n(s.reducedMotion?0:time*105)})`);
      this.opacity(`eyeStar${side}`,f.enchanted*.9+f.inspired*.65);
      // The closing line is the moving upper lid, never an unrelated happy-eye glyph.
      this.opacity(`eyeClosed${side}`,1-smooth(.01,.70,eyeOpen));
      this.attr(`eyeClosed${side}`,'d',upperLid);this.attr(`eyeClosed${side}`,'stroke-width',8+9*expressionClosed);
      this.opacity(`eyeHeart${side}`,f.love);
      const thinkingBrow=f.thinking*(i?-11:5)+f.whistle*(i?-13:4)-f.grin*10;
      this.attr(`brow${side}`,'d',`M-36 ${n(-103-(i?-1:1)*f.brow+thinkingBrow)} Q0 ${n(-116+Math.abs(f.brow)*.35+thinkingBrow-f.grin*24)} 36 ${n(-103+(i?-1:1)*f.brow+thinkingBrow)}`);
      this.opacity(`brow${side}`,(.15+f.heat*.7+f.tear*.65+f.worry*.6+f.thinking*.3+f.whistle*.35+f.grin*.65)*(1-f.joy*(1-f.grin)));
      const tear=flameTearPose(time,!!i,s.reducedMotion);
      this.opacity(`tear${side}`,f.tear*tear.opacity);this.attr(`tear${side}`,'transform',`translate(${sign*29} ${n(tear.y)}) scale(${scaleValue(tear.scale)})`);
      this.attr(`cheek${side}`,'cx',400+16*h.cos+h.sin*120+sign*143*h.cos);this.opacity(`cheek${side}`,h.visibility*(.70+f.love*.2+f.bashful*.3));
    }
    const kissSend=s.reducedMotion?0:flameKissSend(this.gestureAge('kiss',Math.max(0,time-this.performanceStarts.kiss)));
    const sleepYawn=s.reducedMotion?0:f.sleep*flameSleepYawn(Math.max(0,time-this.performanceStarts.sleepy));
    // A recorded request owns the mouth through silence and recovery, including
    // after its source ends. Releasing only on "active audio" restored the
    // authored open smile as soon as a clip finished.
    const voiceOwner=this.voiceCue!==null||this.voiceActive;
    if(s.reducedMotion){this.voiceWeight=voiceOwner?1:0;this.voiceLevel=this.voiceActive?.6:0;}
    else{
      this.voiceWeight+=((voiceOwner?1:0)-this.voiceWeight)*(1-Math.exp(-dt*40));
      this.voiceLevel+=(this.voiceTarget-this.voiceLevel)*(1-Math.exp(-dt*(this.voiceTarget>this.voiceLevel?95:55)));
      if(this.voiceTarget===0&&this.voiceLevel<.002)this.voiceLevel=0;
      if(Math.abs(this.voiceWeight-(voiceOwner?1:0))<.00001)this.voiceWeight=voiceOwner?1:0;
    }
    const authoredMouth=f.mouth*(1+(s.mouthOpen-.06)*.12)+f.sneeze*s.mouthOpen*.3+sneezeBeat*.45+sleepYawn*.32;
    const voicedMouth=f.kiss||f.whistle?authoredMouth*this.voiceLevel:Math.min(.95,Math.max(f.tear?.12:.3,authoredMouth)*this.voiceLevel);
    const mouth=flameMouthGeometry(f,authoredMouth+(voicedMouth-authoredMouth)*this.voiceWeight,kissSend,s.reducedMotion?0:Math.sin(time*5.2));
    this.attr('mouth','transform',`translate(${n(400+24*h.cos+h.sin*140)} ${n(466-f.joy*20+f.whistle*2)}) scale(${scaleValue(1-.62*Math.abs(h.sin))} 1)`);this.opacity('mouth',ninja?0:h.visibility);
    this.attr('mouthShape','d',mouth.outline);this.attr('mouthClip','d',mouth.outline);
    this.attr('mouthShape','fill',mouth.fill);this.attr('mouthShape','stroke',mouth.stroke);this.attr('mouthShape','stroke-width',mouth.strokeWidth);
    for(const key of ['cy','rx','ry'] as const)this.attr('tongue',key,mouth.tongue[key]);this.opacity('tongue',mouth.tongue.opacity);
    this.opacity('grinTeeth',mouth.teethOpacity);
    this.opacity('mouthOpen',mouth.openVisible?1:0);this.opacity('mouthClosed',mouth.openVisible?0:1);
    this.attr('mouthClosed','d',mouth.closed);this.attr('mouthClosed','stroke-width',mouth.lipStroke);
    if(this.bodyVisible){this.opacity('wish',s.fxWish);this.attr('wish','transform',`translate(${n(575+s.wishRise*55)} ${n(680-s.wishRise*430)}) rotate(${n(s.wishRise*50)}) scale(${scaleValue(.35+s.wishRise*.35)})`);}
    this.opacity('motifs',h.visibility);
    this.attr('actWhistle','transform',`translate(${n(24*h.cos+h.sin*140-24)} ${n(-pitch*1.65)})`);
    this.opacity('performanceHead',h.visibility);this.attr('performanceBody','display',this.bodyVisible?'inline':'none');this.opacity('performanceBody',p.visibility);
    this.performanceAges.kiss=this.gestureAge('kiss',Math.max(0,time-this.performanceStarts.kiss));this.performanceAges.sneeze=this.gestureAge('sneeze',Math.max(0,time-this.performanceStarts.sneeze));
    drawFlamePerformance(f,s,this.performanceWriter,this.performanceAges,this.bodyVisible);
    this.opacity('questions',f.question);this.opacity('sleep',f.sleep);this.opacity('hearts',f.love);this.opacity('excitement',f.excited);this.opacity('thought',f.thinking);this.opacity('sweat',f.worry);this.opacity('anger',f.heat);this.opacity('steam',f.heat*.8);
    for(const [motif,weight] of [['questions',f.question],['hearts',f.love],['thought',f.thinking],['sweat',f.worry]] as const)if(weight>0)this.attr(motif,'transform',`translate(0 ${n(s.reducedMotion?0:Math.sin(time*2.2)*5)})`);
    this.attr('sleep','transform','translate(0 0)');
    for(let i=0;f.sleep>0&&i<3;i++){
      const letter=flameSleepPose(time,i,s.reducedMotion);
      this.attr(`sleepZ${i}`,'transform',`translate(${n(letter.x)} ${n(letter.y)}) scale(${scaleValue(letter.scale)})`);this.opacity(`sleepZ${i}`,letter.opacity);
    }
    for(let i=0;f.heat>0&&i<4;i++){
      const wisp=flameSteamPose(time,i,s.reducedMotion);
      this.attr(`steam${i}`,'transform',`translate(${n(wisp.x)} ${n(wisp.y)}) scale(${scaleValue(wisp.scale)})`);this.opacity(`steam${i}`,wisp.opacity);
    }
    if(this.bodyVisible){this.attr('shadow','rx',clamp(245+rootY*.45,170,270));this.opacity('shadow',clamp(.85+rootY*.002,.45,1));}
  }
  exportSvg(){
    const clone=this.svg.cloneNode(true) as SVGSVGElement;
    clone.querySelectorAll('[data-flame-guides]').forEach(el=>el.remove());
    clone.setAttribute('xmlns','http://www.w3.org/2000/svg');
    const frame=clone.getAttribute('viewBox')?.split(' ')??['0','0','800','1280'];
    clone.setAttribute('width',frame[2]!);
    clone.setAttribute('height',frame[3]!);
    return new XMLSerializer().serializeToString(clone);
  }
}
