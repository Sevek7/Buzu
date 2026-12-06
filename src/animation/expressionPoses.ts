import type {CharacterState,ExpressionName,RestingExpressionName} from '../character/characterTypes';
import {clamp,smootherstep} from './easing';

/** Target poses only: shared controller blending owns time, interruption and recovery. */
export const expressionEnvelope=(p:number)=>p<=0||p>=1?0:clamp(smootherstep(p/.24)*(1-smootherstep((p-.66)/.34)));
const pulse=(p:number,start:number,end:number)=>p<=start||p>=end?0:Math.sin((p-start)/(end-start)*Math.PI)**2;
function restingPaws(s:CharacterState,weight:number){
  s.armLeftX+=weight*5;s.armRightX-=weight*5;
  s.armLeftY+=weight*2;s.armRightY+=weight*2;
  s.armHandLeft-=weight*10;s.armHandRight+=weight*10;
  s.pawOpenLeft+=weight*.12;s.pawOpenRight+=weight*.12;
}
export function applyExpressionPose(s:CharacterState,name:ExpressionName,p:number,reduced:boolean):void{
  const e=expressionEnvelope(clamp(p)),move=reduced?0:e;
  if(e===0)return;
  s.expressionWeight=e;
  // Keep a little live breathing; calm the idle contributions without changing its clock.
  const quiet=1-e*(name==='sleepy'?.72:.4);
  s.bodyScaleY=1+(s.bodyScaleY-1)*quiet;s.bodyScaleX=1+(s.bodyScaleX-1)*quiet;
  s.headY*=quiet;s.breath*=quiet;s.tailBase*=quiet;s.tailMiddle*=quiet;s.tailTip*=quiet;
  const trackingWeight=1-move*.85;
  s.headYaw*=trackingWeight;s.headPitch*=trackingWeight;s.headRoll*=trackingWeight;s.headAngle*=trackingWeight;
  s.gazeX*=trackingWeight;s.gazeY*=trackingWeight;
  restingPaws(s,move);
  s.emoteFloat=reduced?0:e*(3+p*7);
  switch(name){
    case 'happy':{
      const prep=pulse(p,0,.25)*(reduced?0:1),lift=pulse(p,.16,.73)*(reduced?0:1);
      s.eyeOpen*=1-e;s.eyeJoy=e;s.mouthOpen+=e*.75;s.smile+=e*.1;s.blush+=e*.23;
      s.bodyY+=prep*3-lift*5;s.bodyScaleY+=-prep*.045+lift*.02;s.bodyScaleX+=prep*.025-lift*.008;
      s.headY-=move*2;s.headPitch+=move*2;
      const wiggle=Math.sin(p*Math.PI*4)*move*2.5;
      s.earLeft+=move*5+wiggle;s.earRight-=move*5+wiggle;
      s.earTipLeft+=move*2;s.earTipRight-=move*2;
      s.wingLeft+=move*7;s.wingRight-=move*7;s.tailTip+=move*3;
      s.emoteHappy=e;break;
    }
    case 'curious':
      s.eyeOpen+=(1.10-s.eyeOpen)*e;s.brow+=e*4;s.mouthOpen+=e*.14;s.mouthRound=e;
      s.headAngle-=move*9;s.headYaw+=move*6;s.headPitch+=move*3;
      s.gazeX+=move*.22;s.gazeY-=move*.58;
      s.earLeft+=move*7;s.earRight-=move*2;s.earTipLeft+=move*3;s.earUpperRight-=move*2;
      s.bodyY+=move*3;s.bodyScaleY-=move*.025;s.bodyScaleX+=move*.012;
      s.wingLeft-=move*2;s.wingRight+=move*2;s.tailTip-=move*2;
      s.emoteQuestion=e;break;
    case 'sleepy':{
      const yawn=pulse(p,.18,.58)*e;
      s.eyeOpen*=1-e;s.mouthOpen*=1-e*.9;s.mouthOpen+=yawn*.15;s.mouthRound=e*.8;s.smile*=1-e*.25;
      s.headY+=move*10;s.headPitch-=move*4;s.headAngle+=move*3;
      s.bodyY+=move*4;s.bodyScaleY-=move*.035;s.bodyScaleX+=move*.018;
      s.armLeftY+=move*2;s.armRightY+=move*2;
      s.earLeft-=move*5;s.earRight+=move*5;s.earFoldLeft+=move*.14;s.earFoldRight+=move*.14;
      s.wingLeft-=move*5;s.wingRight+=move*5;s.tailBase-=move*2;
      s.emoteSleep=e;s.sleepZ1=e;s.sleepZ2=e;s.sleepZ3=e;break;
    }
  }
}

/** Standing-expression correction only; the resting performances keep their existing targets. */
export function applyExpressionBodyLanguage(s:CharacterState,name:ExpressionName,p:number,reduced:boolean):void{
  const e=expressionEnvelope(clamp(p)),move=reduced?0:e;
  if(!e)return;
  switch(name){
    case 'happy':{
      const lift=reduced?0:pulse(p,.16,.73),flutter=move*pulse(p,.22,.72)*Math.sin(p*Math.PI*6)*4;
      s.armLeftX+=move*4;s.armRightX-=move*4;
      s.armLeftY-=move*14;s.armRightY-=move*14;
      s.armHandLeft-=move*16;s.armHandRight+=move*16;
      s.pawOpenLeft+=move*.18;s.pawOpenRight+=move*.18;
      s.bodyY-=lift*1.5;s.headY-=move*1.4;
      s.wingLeft+=move*3+flutter;s.wingRight-=move*3+flutter;
      s.emoteHappy=e*smootherstep((p-.20)/.10)*(1-smootherstep((p-.58)/.14));
      break;
    }
    case 'curious':
      s.armLeftX-=move*3;s.armLeftY+=move*4;
      s.armRightX+=move*13;s.armRightY-=move*16;
      s.armReachRight+=move*.25;s.armShoulderRight+=move*4;
      s.armHandRight-=move*22;s.pawOpenRight+=move*.08;
      s.earFoldRight+=move*.10;s.earTipLeft+=move*2;
      s.wingLeft*=1-move;s.wingRight*=1-move;
      s.browAsymmetry=move*1.8;s.emoteFloat=reduced?0:e*(4+p*10);
      break;
    case 'sleepy':{
      s.armLeftY+=move*6;s.armRightY+=move*6;
      s.armHandLeft-=move*25;s.armHandRight+=move*25;
      s.bodyScaleY-=move*.012;s.bodyScaleX+=move*.006;
      // Blend into a slower, shallow inhale without resetting the shared idle clock.
      const breath=s.breath;
      s.breath+=(Math.sin(p*Math.PI*.9)*.2-s.breath)*move;
      s.bodyScaleY+=(s.breath-breath)*.012;s.bodyScaleX-=(s.breath-breath)*.004;
      s.sleepZ1=e*(reduced?1:smootherstep((p-.10)/.12));
      s.sleepZ2=e*.86*(reduced?1:smootherstep((p-.22)/.12));
      s.sleepZ3=e*.72*(reduced?1:smootherstep((p-.34)/.12));
      break;
    }
  }
}

/** Three small performances: playful paw taps, listening, then a cheek-on-paw doze. */
export function applyRestingExpressionPose(s:CharacterState,name:RestingExpressionName,p:number,reduced:boolean):void{
  const face:ExpressionName=name==='restHappy'?'happy':name==='restCurious'?'curious':'sleepy';
  applyExpressionPose(s,face,p,reduced);
  const rest=reduced?0:expressionEnvelope(clamp(p));
  s.restPose=rest;
  if(!rest)return;
  // Keep the cheeks low and the paws planted rather than bouncing the entire pose.
  s.bodyY*=1-rest*.85;s.headY*=1-rest*.65;
  s.headAngle*=1-rest*.45;s.headPitch*=1-rest*.4;
  s.pawOpenLeft*=1-rest;s.pawOpenRight*=1-rest;
  s.pawPeekLeft=rest;s.pawPeekRight=rest;
  switch(name){
    case 'restHappy':{
      const tap=pulse(p,.28,.48),answer=pulse(p,.48,.69);
      s.headAngle=rest*(-4+2*tap-1.3*answer);s.headX-=rest*4;
      s.headY-=rest*(5+3*tap+2*answer);
      s.mouthOpen=.06+rest*(.5+.2*tap+.1*answer);
      s.armLeftX=rest*(-9+3*answer);s.armRightX=rest*(12-4*tap);
      s.armLeftY=rest*(-18-17*tap);s.armRightY=rest*(-12-17*answer);
      s.armHandLeft=rest*(-15-7*tap);s.armHandRight=rest*(17+6*answer);
      s.earFoldLeft+=rest*(.08+.12*tap);s.earFoldRight+=rest*(.06+.12*answer);
      s.wingLeft+=rest*(9*tap+4*answer);s.wingRight-=rest*(4*tap+9*answer);
      break;
    }
    case 'restCurious':{
      const investigate=smootherstep((p-.5)/.18);
      s.headAngle=rest*(10-13.5*investigate);s.headYaw=rest*(-9+17*investigate);
      s.headX=rest*(8-11*investigate);s.headY-=rest*12;s.headPitch=rest*3;
      s.gazeX=rest*(-.55+1.1*investigate);s.gazeY=-rest*.2;
      s.mouthOpen=.06+rest*.055;s.mouthRound=rest;
      s.armLeftX=-rest*12;s.armLeftY=-rest*2;s.armHandLeft=-rest*8;
      s.armRightX=rest*23;s.armRightY=rest*(-42+8*investigate);s.armHandRight=-rest*25;
      s.earFoldLeft+=rest*(.08+.22*investigate);s.earFoldRight+=rest*(.42-.22*investigate);
      s.earLeft+=rest*5;s.earRight-=rest*5;
      s.wingLeft-=rest*5;s.wingRight-=rest*3;
      break;
    }
    case 'restSleepy':{
      const doze=smootherstep((p-.18)/.24),yawn=pulse(p,.13,.4),nod=pulse(p,.24,.43);
      s.headAngle=-rest*11*doze;s.headX=-rest*22*doze;
      s.headY+=rest*(-8*doze+3*nod);s.headPitch=-rest*(2+2*doze);
      s.eyeOpen=1-rest*(.55+.45*doze);s.mouthOpen=.06*(1-rest)+rest*(.5*yawn+.012*doze);
      s.armLeftX=-rest*23*doze;s.armLeftY=-rest*(3+2*doze);s.armHandLeft=-rest*22*doze;
      s.armRightX=-rest*14;s.armRightY=rest*2;s.armHandRight=rest*12;
      s.earFoldLeft+=rest*.34*doze;s.earFoldRight+=rest*.26*doze;
      s.earLeft-=rest*4*doze;s.earRight+=rest*3*doze;
      s.wingLeft-=rest*4;s.wingRight+=rest*4;
      break;
    }
  }
}
