import {makeRestState} from '../character/BuzuConfig';
import type {CharacterState,EmotionName} from '../character/characterTypes';
import {clamp} from './easing';
import {expressionEnvelope} from './expressionPoses';
import {applyEmotionalPerformance} from './emotionalPerformance';

type Channel={ [K in keyof CharacterState]:CharacterState[K] extends number?K:never }[keyof CharacterState];
type Pose=Partial<Record<Channel,number>>;
const neutral=makeRestState();
/** Absolute authored targets. Only their offsets from neutral are added to live idle/tracking. */
export const emotionDefinitions:Record<EmotionName,{face:Pose;body:Pose}>={
  love:{
    face:{eyeOpen:1.1,mouthOpen:.16,blush:.94,emoteLove:.85},
    body:{headAngle:6,headY:-2,bodyY:-1,armLeftX:9,armRightX:-9,armLeftY:-6,armRightY:-6,armHandLeft:-20,armHandRight:20,pawOpenLeft:.14,pawOpenRight:.14,earLeft:7,earRight:-7,wingLeft:6,wingRight:-6,tailTip:3},
  },
  sadPout:{
    face:{eyeOpen:1.08,eyeUpperLid:.12,brow:3,browTilt:-18,mouthOpen:0,mouthPout:1,blush:.72,emoteTear:.65},
    body:{headAngle:-3,headY:7,gazeY:.32,bodyY:3,bodyScaleY:.965,bodyScaleX:1.018,armLeftX:4,armRightX:-4,armLeftY:10,armRightY:10,armHandLeft:-30,armHandRight:30,earLeft:-9,earRight:9,earFoldLeft:.35,earFoldRight:.32,wingLeft:-9,wingRight:9,tailBase:-3},
  },
  grumpy:{
    face:{eyeOpen:1.08,eyeUpperLid:.40,brow:-7,browTilt:25,mouthOpen:0,mouthPout:.7,mouthFlat:.3,cheekPuff:1,blush:.94,emoteGrumpy:1},
    body:{headAngle:-2,headPitch:-2,bodyY:2,bodyScaleY:.98,bodyScaleX:1.025,armLeftX:-10,armRightX:10,armLeftY:6,armRightY:6,armHandLeft:12,armHandRight:-12,earLeft:4,earRight:-4,earUpperLeft:-4,earUpperRight:4,wingLeft:-3,wingRight:3,tailBase:-4},
  },
  worried:{
    face:{eyeOpen:1.1,brow:3,browTilt:-12,mouthOpen:.09,mouthRound:.85,mouthPout:.4,blush:.68},
    body:{headAngle:-2.5,headY:3,bodyScaleY:.975,bodyScaleX:1.012,armLeftX:7,armRightX:-7,armLeftY:-4,armRightY:2,armHandLeft:-30,armHandRight:20,earFoldLeft:.12,earFoldRight:.4,earLeft:2,earRight:7,wingLeft:-4,wingRight:4},
  },
  bored:{
    face:{eyeOpen:1.08,eyeUpperLid:.80,mouthOpen:0,mouthFlat:.9,blush:.62},
    body:{headAngle:7,headYaw:-5,headY:3,gazeX:-.5,bodyY:2,bodyScaleY:.98,armLeftX:-3,armLeftY:10,armRightX:5,armRightY:-14,armReachRight:.24,armHandRight:-20,earFoldLeft:.2,earFoldRight:.25,earLeft:-4,earRight:4,wingLeft:-6,wingRight:6},
  },
  proud:{
    face:{eyeOpen:1.08,eyeUpperLid:.10,mouthOpen:0,brow:2,blush:.76},
    body:{headAngle:-3,headY:-5,headPitch:3,bodyY:-3,bodyScaleY:1.025,armLeftX:-9,armRightX:9,armLeftY:8,armRightY:8,armHandLeft:18,armHandRight:-18,footLeftX:-4,footRightX:4,footLeftAngle:-4,footRightAngle:4,earLeft:8,earRight:-8,wingLeft:8,wingRight:-8,tailTip:4},
  },
  bashful:{
    face:{eyeOpen:.88,eyeUpperLid:.12,brow:2,browTilt:-7,mouthOpen:.025,blush:1},
    body:{headAngle:9,headYaw:-6,headPitch:-3,headY:3,gazeX:-.36,gazeY:.26,bodyScaleY:.98,armLeftX:13,armLeftY:-24,armReachLeft:.36,armHandLeft:-30,pawPeekLeft:.85,armRightX:-6,armRightY:5,armHandRight:25,earFoldLeft:.3,earFoldRight:.18,earLeft:-4,earRight:5,wingLeft:-5,wingRight:5,footLeftX:3,footRightX:-3,footLeftAngle:7,footRightAngle:-7},
  },
  amazed:{
    face:{eyeOpen:1.16,brow:8,mouthOpen:.64,mouthRound:1,blush:.76,emoteHappy:.65},
    body:{headY:-6,headPitch:5,gazeY:-.38,bodyY:-4,bodyScaleY:1.035,bodyScaleX:.985,armLeftX:-17,armRightX:17,armLeftY:-24,armRightY:-24,armReachLeft:.18,armReachRight:.18,armHandLeft:-34,armHandRight:34,pawOpenLeft:.65,pawOpenRight:.65,earLeft:11,earRight:-11,wingLeft:14,wingRight:-14,footLeftY:-3,footRightY:-3,footLeftScaleY:1.08,footRightScaleY:1.08},
  },
  confused:{
    face:{eyeOpen:1.08,eyeUpperLid:.08,brow:1,browAsymmetry:5,browTilt:-5,mouthOpen:.08,mouthRound:.7,mouthFlat:.4,blush:.65,emoteQuestion:.8},
    body:{headAngle:-11,headYaw:4,headPitch:2,gazeX:.25,gazeY:-.18,bodyAngle:2,armLeftX:-14,armLeftY:-12,armRightX:10,armRightY:7,armHandLeft:-45,armHandRight:8,pawOpenLeft:.5,earFoldLeft:.05,earFoldRight:.48,earLeft:8,earRight:4,wingLeft:3,wingRight:2},
  },
  determined:{
    face:{eyeOpen:1.08,eyeUpperLid:.22,brow:-1,browTilt:17,mouthOpen:0,mouthFlat:.45,cheekPuff:.25,blush:.74},
    body:{headAngle:0,headPitch:-3,headY:1,bodyY:2,bodyScaleY:.98,bodyScaleX:1.025,armLeftX:10,armRightX:-10,armLeftY:-15,armRightY:-15,armHandLeft:-12,armHandRight:12,pawPeekLeft:.65,pawPeekRight:.65,footLeftX:-7,footRightX:7,footLeftAngle:-8,footRightAngle:8,earLeft:10,earRight:-10,wingLeft:4,wingRight:-4,tailTip:8},
  },
  relieved:{
    face:{eyeOpen:0,eyeJoy:.8,brow:2,browTilt:-5,mouthOpen:.025,blush:.8},
    body:{headAngle:-5,headY:4,bodyY:3,bodyScaleY:.965,bodyScaleX:1.02,armLeftX:-8,armRightX:8,armLeftY:12,armRightY:12,armHandLeft:-40,armHandRight:40,earFoldLeft:.22,earFoldRight:.22,earLeft:-3,earRight:3,wingLeft:-7,wingRight:7,tailBase:-3},
  },
  sneaky:{
    face:{eyeOpen:1.08,eyeJoy:.9,eyeUpperLid:.55,browAsymmetry:3,browTilt:9,mouthOpen:0,blush:.72},
    body:{headAngle:-5,headYaw:-9,headPitch:-1,gazeX:.72,gazeY:.08,bodyX:-4,bodyAngle:-3,bodyY:3,bodyScaleY:.975,armLeftX:8,armLeftY:6,armRightX:16,armRightY:-22,armReachRight:.18,armHandRight:-25,pawPeekRight:.8,earFoldLeft:.16,earFoldRight:.3,earLeft:6,earRight:1,wingLeft:-2,wingRight:2,footRightY:-3,footRightAngle:7,tailTip:-7},
  },
  dizzy:{
    face:{eyeOpen:1.08,eyeUpperLid:.24,brow:3,browAsymmetry:3,mouthOpen:.18,mouthRound:1,blush:.83},
    body:{headAngle:0,headY:2,gazeX:0,gazeY:0,bodyAngle:0,bodyScaleY:.98,armLeftX:-18,armRightX:18,armLeftY:-12,armRightY:-5,armHandLeft:-38,armHandRight:30,pawOpenLeft:.4,pawOpenRight:.4,earFoldLeft:.36,earFoldRight:.1,earLeft:-3,earRight:-6,wingLeft:5,wingRight:3,footLeftX:-6,footRightX:6,footLeftAngle:-6,footRightAngle:6},
  },
  impatient:{
    face:{eyeOpen:1.08,eyeUpperLid:.48,browAsymmetry:2,browTilt:5,mouthOpen:0,mouthFlat:.8,blush:.67},
    body:{headAngle:5,headYaw:6,gazeX:.5,bodyX:2,bodyAngle:2,armLeftX:18,armLeftY:-3,armRightX:-18,armRightY:3,armHandLeft:-12,armHandRight:12,pawPeekLeft:.7,pawPeekRight:.7,earFoldLeft:.12,earFoldRight:.3,wingLeft:-4,wingRight:4,footRightX:6,footRightAngle:8,tailTip:-4},
  },
  grateful:{
    face:{eyeOpen:0,eyeJoy:1,brow:2,browTilt:-6,mouthOpen:.17,blush:.94,emoteLove:.4},
    body:{headAngle:2,headPitch:-4,headY:5,bodyY:2,bodyScaleY:.98,armLeftX:22,armRightX:-22,armLeftY:-12,armRightY:-12,armHandLeft:-8,armHandRight:8,pawClapLeft:.7,pawClapRight:.7,earFoldLeft:.14,earFoldRight:.14,earLeft:3,earRight:-3,wingLeft:5,wingRight:-5,footLeftX:2,footRightX:-2},
  },
};
// Compile once: no pose objects, DOM nodes or timelines are created on each frame.
const offsets=(pose:Pose)=>(Object.entries(pose) as [Channel,number][]).map(([key,value])=>[key,value-neutral[key]] as const);
const compiled=Object.fromEntries(Object.entries(emotionDefinitions).map(([name,pose])=>[name,{face:offsets(pose.face),body:offsets(pose.body)}])) as Record<EmotionName,{face:ReturnType<typeof offsets>;body:ReturnType<typeof offsets>}>;
export const clampEmotionIntensity=(value:unknown=1)=>typeof value==='number'&&!Number.isNaN(value)?clamp(value):1;
const pulse=(p:number,start:number,end:number)=>p<=start||p>=end?0:Math.sin((p-start)/(end-start)*Math.PI)**2;

function applyPose(s:CharacterState,name:EmotionName,weight:number,reduced:boolean){
  const pose=compiled[name];
  for(const [key,delta] of pose.face)s[key]+=delta*weight;
  if(!reduced)for(const [key,delta] of pose.body)s[key]+=delta*weight;
}
export function applyEmotionReaction(s:CharacterState,name:EmotionName,p:number,reduced:boolean,intensity=1,time=p*4):void{
  const weight=expressionEnvelope(clamp(p))*clampEmotionIntensity(intensity);
  if(!weight)return;
  applyPose(s,name,weight,reduced);s.expressionWeight=weight;
  applyEmotionalPerformance(s,name,weight,time,reduced);
  if(reduced)return;
  s.emoteFloat=weight*(2+p*7);
  switch(name){
    case 'love':{
      const flutter=Math.sin(p*Math.PI*8)*pulse(p,.18,.72)*weight*5;
      s.wingLeft+=flutter;s.wingRight-=flutter;s.tailMiddle+=pulse(p,.2,.7)*weight*5;break;
    }
    case 'grumpy':{
      const stomp=pulse(p,.18,.44)*weight;
      s.footRightY-=stomp*10;s.footRightAngle-=stomp*4;
      s.bodyY-=stomp*2.5;s.tailMiddle+=Math.sin(p*Math.PI*2)*weight*7;break;
    }
    case 'worried':
      s.gazeX+=Math.sin(p*Math.PI*4)*weight*.42;s.headAngle+=Math.sin(p*Math.PI*2)*weight*.8;break;
    case 'bored':
      s.emoteSigh=pulse(p,.32,.68)*weight*.65;s.tailTip+=Math.sin(p*Math.PI)*weight*1.2;break;
    case 'proud':
      s.tailMiddle+=pulse(p,.2,.7)*weight*4;s.headY-=pulse(p,.2,.55)*weight;break;
    case 'bashful':
      s.headAngle+=Math.sin(p*Math.PI*2)*weight*1.5;s.armLeftY-=pulse(p,.25,.65)*weight*3;break;
    case 'amazed':{
      const rise=pulse(p,.18,.65)*weight;
      s.bodyY-=rise*3;s.wingLeft+=rise*4;s.wingRight-=rise*4;break;
    }
    case 'confused':
      s.headAngle+=Math.sin(p*Math.PI*2)*weight*4;s.earTipLeft+=Math.sin(p*Math.PI*3)*weight*3;break;
    case 'determined':{
      const brace=pulse(p,.15,.5)*weight;
      s.bodyY+=brace*2;s.armLeftY-=brace*3;s.armRightY-=brace*3;break;
    }
    case 'relieved':{
      const exhale=pulse(p,.3,.78)*weight;
      s.emoteSigh=exhale*.6;s.bodyY+=exhale*2;s.headY+=exhale*2;break;
    }
    case 'sneaky':
      s.gazeX-=pulse(p,.25,.68)*weight*.6;s.tailMiddle+=Math.sin(p*Math.PI*2)*weight*4;break;
    case 'impatient':{
      // Two small taps during a reaction; the held pose never loops foot contact.
      const tap=(pulse(p,.22,.36)+pulse(p,.48,.62))*weight;
      s.footRightY-=tap*6;s.footRightAngle-=tap*5;s.tailTip+=Math.sin(p*Math.PI*4)*weight*3;break;
    }
    case 'grateful':{
      const bow=pulse(p,.26,.76)*weight;
      s.headPitch-=bow*3;s.headY+=bow*4;s.bodyScaleY-=bow*.015;break;
    }
  }
}
export function applyEmotionHold(s:CharacterState,name:EmotionName,intensity:number,time:number,reduced:boolean):void{
  const weight=clampEmotionIntensity(intensity);
  if(!weight)return;
  applyPose(s,name,weight,reduced);
  applyEmotionalPerformance(s,name,weight,time,reduced);
  // Hold stays alive with emotional secondary motion, without restarting its entrance/stomp.
  if(!reduced){
    s.tailTip+=Math.sin(time*(name==='bored'?.5:.8))*weight*.8;
    if(name==='love'){s.wingLeft+=Math.sin(time*1.4)*weight*1.2;s.wingRight-=Math.sin(time*1.4)*weight*1.2;}
    s.emoteFloat=weight*(3+Math.sin(time*.7)*1.5);
  }
}
