import type { CharacterState, LimbBehaviorName, LimbSide } from '../character/characterTypes';
import { clamp, envelope, smoothstep,smootherstep } from './easing';

const tau=Math.PI*2;
const pulse=(p:number,start:number,end:number)=>p<=start||p>=end?0:Math.sin((p-start)/(end-start)*Math.PI)**2;
const ramp=(p:number,start:number,end:number)=>smoothstep(clamp((p-start)/(end-start)));

/** Pose contributions only; the shared controller owns blending, springs and interruption. */
export function applyLimbAction(s:CharacterState,name:LimbBehaviorName,p:number,reduced:boolean,side:LimbSide):void {
  const expression=envelope(p,.16,.78),e=expression*(reduced?0:1),sign=side==='left'?-1:1,key=side==='left'?'Left':'Right';
  switch(name){
    case 'littleClap': {
      // Two contacts with a slightly longer breath before the second clap.
      const contact=(ramp(p,.19,.28)*(1-ramp(p,.35,.43))+ramp(p,.48,.58)*(1-ramp(p,.67,.76)))*(reduced?0:1);
      const outward=pulse(p,0,.2)*(reduced?0:1);
      s.pawClapLeft=s.pawClapRight=contact;
      s.armLeftX+=16.8*contact-5*outward;s.armRightX-=16.8*contact-5*outward;
      s.armReachLeft+=.08*contact;s.armReachRight+=.08*contact;
      s.armHandLeft-=35*contact;s.armHandRight+=35*contact;
      s.armBendLeft+=.25*contact;s.armBendRight-=.25*contact;
      s.bodyY+=contact*1.5;s.bodyScaleY-=contact*.012;
      s.headY-=contact*.6;s.mouthOpen+=expression*.32;
      break;
    }
    case 'peekaboo': {
      const hide=envelope(p,.32,.55)*(reduced?0:1);
      const reveal=pulse(p,.55,.95)*(reduced?0:1);
      // Let the wrist finish turning just after the lift settles; soften both ends.
      const turn=smootherstep(p/.44)*(1-smootherstep((p-.56)/.44))*(reduced?0:1);
      s.pawPeekLeft=s.pawPeekRight=turn;
      s.armReachLeft+=hide;s.armReachRight+=hide;
      s.armLeftX-=hide*12;s.armRightX+=hide*12;
      s.armLeftY-=hide*12;s.armRightY-=hide*12;
      s.armBendLeft-=hide*.25;s.armBendRight+=hide*.25;
      s.armHandLeft+=hide*5;s.armHandRight-=hide*5;
      s.headY+=hide*3-reveal*2;s.bodyY+=hide*2;
      s.blush+=expression*.12;s.eyeOpen*=1-expression*.08;
      s.mouthOpen+=envelope(p,.65,.8)*.42;s.smile+=expression*.08;
      break;
    }
    case 'tinyReach': {
      const reach=envelope(p,.32,.64)*(reduced?0:1);
      s[`pawReach${key}`]=reach;
      s[`armReach${key}`]+=.5*reach;s[`armShoulder${key}`]+=sign*35*reach;
      s[`armBend${key}`]-=sign*.3*reach;
      s[`armHand${key}`]+=Math.sin(p*tau*2.3)*3*reach;
      s.bodyX+=sign*3*reach;s.bodyAngle+=sign*1.7*reach;s.headAngle-=sign*.8*reach;
      s.gazeX+=sign*.38*expression;s.brow+=expression*2;s.mouthOpen+=expression*.1;
      break;
    }
    case 'tiptoe': {
      const anticipation=pulse(p,0,.22)*(reduced?0:1),rise=envelope(p,.34,.66)*(reduced?0:1);
      s.bodyY+=anticipation*3-rise*9;s.bodyScaleY-=anticipation*.025-rise*.018;
      s.bodyScaleX+=anticipation*.012-rise*.008;
      s.footLeftAngle-=rise*12;s.footRightAngle+=rise*12;
      s.footLeftScaleY-=rise*.035;s.footRightScaleY-=rise*.035;
      const wobble=Math.sin(p*tau*2.5)*rise;
      s.bodyAngle+=wobble*1.3;s.headAngle-=wobble*.7;
      s.armLeftAngle+=rise*11;s.armRightAngle-=rise*11;
      s.mouthOpen+=expression*.15;
      break;
    }
    case 'footTap': {
      const lift=(pulse(p,.16,.39)+pulse(p,.49,.77))*(reduced?0:1);
      const contact=(pulse(p,.39,.47)+pulse(p,.77,.88))*(reduced?0:1);
      s[`foot${key}Y`]-=lift*15;s[`foot${key}Angle`]+=sign*lift*8;
      s[`foot${key}ScaleY`]-=contact*.065;
      s.bodyX-=sign*e*3.5;s.bodyAngle-=sign*e*1.3;s.headAngle+=sign*e*.7;
      s.bodyY+=contact*1.4;s.bodyScaleY-=contact*.008;
      s.armLeftAngle+=sign*e*5;s.armRightAngle+=sign*e*5;
      s.mouthOpen+=expression*.14;
      break;
    }
    case 'sideShuffle': {
      if(!reduced){
        // World-space landing positions: right leads out, left follows, left leads home.
        // Subtract root translation so the supporting foot does not skate across the floor.
        const right=16*(ramp(p,.10,.24)-ramp(p,.74,.88));
        const left=16*(ramp(p,.30,.44)-ramp(p,.56,.70));
        const travel=8*(ramp(p,.10,.24)+ramp(p,.30,.44)-ramp(p,.56,.70)-ramp(p,.74,.88));
        const leftLift=pulse(p,.30,.44)+pulse(p,.56,.70),rightLift=pulse(p,.10,.24)+pulse(p,.74,.88);
        s.rootX+=travel;s.footLeftX+=left-travel;s.footRightX+=right-travel;
        s.footLeftY-=leftLift*12;s.footRightY-=rightLift*12;
        s.footLeftAngle-=leftLift*7;s.footRightAngle+=rightLift*7;
        const weight=leftLift-rightLift;
        s.bodyX+=weight*2;s.bodyAngle+=weight*1.6;s.headAngle-=weight*.8;
        s.bodyY-=Math.max(leftLift,rightLift)*1.8;
        s.armLeftAngle+=weight*9;s.armRightAngle+=weight*9;
        s.tailBase-=weight*2;s.tailMiddle+=weight*1.5;
      }
      s.mouthOpen+=expression*.24;break;
    }
  }
}
