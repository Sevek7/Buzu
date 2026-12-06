import type {CharacterState,EmotionName,ExpressionName} from '../character/characterTypes';
import {clamp} from './easing';

type AtmosphereKey='faceHeat'|'faceCool'|'eyeAnger'|'eyeSpiral'|'eyeHeart'|'eyeStar'|'eyeWink'|'fxSteam'|'fxOrbit'|'fxSparkle'|'fxSweat'|'fxCloud'|'fxResolve'|'fxDots'|'fxBubble'|'fxQuestions';
export type EmotionalPerformanceName=EmotionName|ExpressionName;
/** A visual signature accompanies the acting; symbols never substitute for the face/body. */
export const emotionalSignatures:Record<EmotionalPerformanceName,Partial<Record<AtmosphereKey,number>>>={
  love:{faceHeat:.25,eyeHeart:.9},
  sadPout:{faceCool:.35,fxCloud:.9},
  grumpy:{faceHeat:.92,eyeAnger:1,fxSteam:1},
  worried:{faceCool:.16,fxSweat:1},
  bored:{faceCool:.12,fxDots:.85},
  proud:{faceHeat:.12,fxSparkle:.85},
  bashful:{faceHeat:.58},
  amazed:{eyeStar:1,fxSparkle:1},
  confused:{faceCool:.08,fxQuestions:1},
  determined:{eyeAnger:.55,faceHeat:.17,fxResolve:1},
  relieved:{faceCool:.08,fxSparkle:.25},
  sneaky:{faceHeat:.1,eyeWink:1,fxDots:.45},
  dizzy:{eyeSpiral:1,faceCool:.18,fxOrbit:1},
  impatient:{eyeAnger:.2,faceHeat:.24,fxResolve:.45},
  grateful:{faceHeat:.2,fxSparkle:.55},
  happy:{faceHeat:.16,fxSparkle:.7},
  curious:{fxQuestions:.55},
  sleepy:{faceCool:.12,fxBubble:.8},
};
const compiled=Object.fromEntries(Object.entries(emotionalSignatures).map(([name,channels])=>[name,Object.entries(channels)])) as Record<EmotionalPerformanceName,[AtmosphereKey,number][]>;
export function applyEmotionalPerformance(s:CharacterState,name:EmotionalPerformanceName,weight:number,time:number,reduced:boolean):void{
  const w=clamp(weight);if(!w)return;
  for(const [key,value] of compiled[name])s[key]+=value*w;
  s.fxWeight=w;s.fxPhase=reduced?0:time;
  if(reduced)return;
  const cycle=time*Math.PI*2;
  switch(name){
    case 'grumpy':{
      // Pressurized breathing and a little contained shake; steam carries the heat upward.
      const shake=Math.sin(cycle*3.2)*w;
      s.headX+=shake*1.5;s.bodyX-=shake*.55;s.headY+=Math.sin(cycle*.85)*w*1.4;
      s.armLeftY-=Math.sin(cycle*.85)*w*1.4;s.armRightY-=Math.sin(cycle*.85)*w*1.4;break;
    }
    case 'dizzy':{
      // One shared orbit drives head perspective, roll, gaze and the overhead satellite ring.
      const a=cycle*.65,x=Math.cos(a),y=Math.sin(a);
      s.headX+=x*w*12;s.headY+=y*w*7;
      s.headYaw+=x*w*13;s.headPitch+=y*w*6;s.headAngle+=y*w*11;
      s.gazeX-=y*w*.85;s.gazeY+=x*w*.65;
      s.bodyAngle-=y*w*3;s.bodyX-=x*w*3;break;
    }
    case 'love':s.headAngle+=Math.sin(cycle*.3)*w*2;s.headY-=Math.sin(cycle*.6)*w*2;break;
    case 'sadPout':s.headY+=Math.sin(cycle*.4)*w*1.8;s.armLeftY+=Math.sin(cycle*.4)*w;break;
    case 'worried':s.headX+=Math.sin(cycle*2.8)*w*.9;s.armRightY+=Math.sin(cycle*2.8)*w*1.5;break;
    case 'bored':s.emoteSigh+=Math.max(0,Math.sin(cycle*.22))**4*w*.6;break;
    case 'proud':s.wingLeft+=Math.sin(cycle*.45)*w*2;s.wingRight-=Math.sin(cycle*.45)*w*2;break;
    case 'bashful':s.headAngle+=Math.sin(cycle*.35)*w*2;s.armLeftY-=Math.sin(cycle*.35)*w*2;break;
    case 'amazed':s.wingLeft+=Math.sin(cycle*1.8)*w*4;s.wingRight-=Math.sin(cycle*1.8)*w*4;break;
    case 'confused':s.headAngle+=Math.sin(cycle*.4)*w*3;s.gazeX+=Math.sin(cycle*.4)*w*.35;break;
    case 'determined':s.bodyY+=Math.sin(cycle*.7)*w*1.3;s.tailTip+=Math.sin(cycle*.7)*w*2;break;
    case 'relieved':s.emoteSigh+=Math.max(0,Math.sin(cycle*.28))**4*w*.8;s.bodyY+=Math.sin(cycle*.28)*w*1.5;break;
    case 'sneaky':s.gazeX+=Math.sin(cycle*.35)*w*.25;s.tailTip+=Math.sin(cycle*.5)*w*3;break;
    case 'impatient':s.tailMiddle+=Math.sin(cycle*1.4)*w*4;s.headAngle+=Math.sin(cycle*.7)*w;break;
    case 'grateful':s.headY+=Math.sin(cycle*.3)*w*1.5;break;
  }
}
