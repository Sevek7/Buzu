import type {CharacterState,SignatureMoveName} from '../character/characterTypes';
import {envelope,smootherstep} from './easing';
import {applyEmotionalPerformance} from './emotionalPerformance';

const tau=Math.PI*2;
const pulse=(p:number,a:number,b:number)=>p<=a||p>=b?0:Math.sin((p-a)/(b-a)*Math.PI)**2;
const stage=(p:number,a:number,b:number,c:number,d:number)=>smootherstep((p-a)/(b-a))*(1-smootherstep((p-c)/(d-c)));

/** Seven authored performances. Anticipation, action and recovery share the existing clock/rig. */
export function applySignatureMove(s:CharacterState,name:SignatureMoveName,p:number,reduced:boolean,time=p*5):void{
  const e=envelope(p,.18,.8);if(!e)return;
  const m=reduced?0:e;s.expressionWeight=e;
  switch(name){
    case 'blowKiss':{
      const cover=stage(p,.08,.25,.34,.49),send=stage(p,.35,.49,.71,.92);
      applyEmotionalPerformance(s,'love',e*.85,time,reduced);
      s.eyeOpen*=1-cover;s.eyeJoy=cover;s.mouthOpen+=e*(cover*.045+send*.12);s.mouthRound=cover;
      s.emoteLove=send*e*.55;s.blush+=e*.2;
      s.fxKiss=stage(p,.37,.48,.72,.92)*e;s.kissTravel=smootherstep((p-.38)/.4);
      if(reduced)break;
      s.armLeftX+=(22*cover-20*send)*m;s.armLeftY-=(14*cover+12*send)*m;
      s.armReachLeft+=(.70*cover+.25*send)*m;s.armHandLeft-=m*(16*cover+35*send);
      s.pawPeekLeft=cover*m;s.pawOpenLeft=send*m*.6;
      s.armRightY+=m*5;s.headAngle-=m*(3*cover+4*send);s.headPitch+=m*2*send;
      s.wingLeft+=m*5*send;s.wingRight-=m*5*send;s.tailTip+=m*4*send;break;
    }
    case 'magicWish':{
      const gather=stage(p,.07,.25,.52,.76),float=stage(p,.34,.48,.64,.80),land=pulse(p,.76,.91);
      applyEmotionalPerformance(s,'proud',e,time,reduced);
      s.eyeOpen+=e*.1;s.brow+=e*4;s.mouthOpen+=e*(.12+.35*float);s.mouthRound=e*.5;
      s.fxWish=stage(p,.18,.31,.68,.91)*e;s.wishRise=smootherstep((p-.27)/.43);
      if(reduced)break;
      s.armLeftX+=m*22*gather;s.armRightX-=m*22*gather;
      s.armLeftY-=m*12*gather;s.armRightY-=m*12*gather;s.armReachLeft+=m*.12*gather;s.armReachRight+=m*.12*gather;
      s.armHandLeft-=m*8*gather;s.armHandRight+=m*8*gather;s.pawClapLeft=s.pawClapRight=m*.65*gather;
      s.rootY-=m*27*float;s.bodyScaleY+=m*(.025*float-.06*land);s.bodyScaleX+=m*(-.01*float+.03*land);
      s.footLeftY-=m*8*float;s.footRightY-=m*8*float;s.footLeftAngle-=m*10*float;s.footRightAngle+=m*10*float;
      const flap=Math.sin(p*tau*9)*float;
      s.wingLeft+=m*(12*float+11*flap);s.wingRight-=m*(12*float+11*flap);
      s.gazeY-=m*.65*s.wishRise;s.headPitch+=m*4*float;s.tailTip+=m*5*float;break;
    }
    case 'sneeze':{
      const inhale=stage(p,.08,.24,.33,.41),burst=pulse(p,.38,.55),recover=stage(p,.62,.74,.82,.96);
      applyEmotionalPerformance(s,'worried',e*inhale*.45,time,reduced);
      s.eyeOpen*=1-e*(.28*inhale+.98*burst);s.brow+=e*(3*inhale-2*burst);
      s.mouthOpen+=e*(.33*inhale+.7*burst+.16*recover);s.mouthRound=e*(inhale+burst);s.eyeJoy=e*recover;
      s.fxAchoo=stage(p,.40,.45,.55,.68)*e;s.sneezeTravel=smootherstep((p-.4)/.24);
      if(reduced)break;
      const sniff=pulse(p,.10,.23)+pulse(p,.24,.34);
      s.bodyScaleY+=m*(.045*inhale-.085*burst);s.bodyScaleX+=m*(-.02*inhale+.035*burst);
      s.headY+=m*(-3*sniff+14*burst);s.headAngle-=m*8*burst;s.headPitch+=m*(4*inhale-5*burst);
      s.rootX+=m*7*burst;s.bodyX+=m*3*burst;
      s.armRightX-=m*22*(inhale+burst);s.armRightY-=m*12*(inhale+burst);s.armReachRight+=m*(.72*inhale+.86*burst);
      s.pawPeekRight=m*Math.min(1,inhale+burst);s.armHandRight+=m*12*(inhale+burst);
      s.earFoldLeft+=m*.24*burst;s.earFoldRight+=m*.3*burst;s.wingLeft-=m*9*burst;s.wingRight+=m*9*burst;
      s.tailTip-=m*6*burst;break;
    }
    case 'courtesyBow':{
      const bow=stage(p,.14,.35,.58,.79),salute=stage(p,.72,.82,.87,.98);
      applyEmotionalPerformance(s,'grateful',e*.8,time,reduced);
      s.eyeOpen*=1-bow*.99;s.eyeJoy=e;s.mouthOpen+=e*.1;s.emoteLove=salute*e*.3;
      if(reduced)break;
      s.headPitch-=m*9*bow;s.headY+=m*20*bow;s.headAngle-=m*2*bow;
      s.bodyY+=m*5*bow;s.bodyScaleY-=m*.085*bow;s.bodyScaleX+=m*.035*bow;
      s.armLeftX+=m*10*bow;s.armRightX-=m*10*bow;s.armLeftY+=m*7*bow;s.armRightY+=m*7*bow;
      s.armHandLeft-=m*25*bow;s.armHandRight+=m*25*bow;s.pawPeekLeft=s.pawPeekRight=m*.7*bow;
      s.footLeftX+=m*3;s.footRightX-=m*3;s.footLeftAngle+=m*5;s.footRightAngle-=m*5;
      s.wingLeft+=m*11*bow;s.wingRight-=m*11*bow;s.earFoldLeft+=m*.18*bow;s.earFoldRight+=m*.18*bow;
      s.tailMiddle+=m*5*salute;break;
    }
    case 'victoryHop':{
      const prep=pulse(p,.06,.24),hop1=pulse(p,.23,.44),hop2=pulse(p,.48,.71),lift=hop1+hop2,land=pulse(p,.68,.88);
      applyEmotionalPerformance(s,'happy',e,time,reduced);
      s.eyeOpen*=1-e;s.eyeJoy=e;s.mouthOpen+=e*.78;s.blush+=e*.2;
      if(reduced)break;
      s.rootY+=m*(5*prep-42*hop1-34*hop2+2*land);s.rootX+=m*(5*hop1-5*hop2);
      s.bodyScaleY+=m*(-.10*prep+.045*lift-.075*land);s.bodyScaleX+=m*(.055*prep-.02*lift+.04*land);
      s.armLeftX-=m*16;s.armRightX+=m*16;s.armLeftY-=m*(15+15*lift);s.armRightY-=m*(15+15*lift);
      s.armReachLeft+=m*.18*lift;s.armReachRight+=m*.18*lift;s.armHandLeft-=m*30;s.armHandRight+=m*30;s.pawOpenLeft=s.pawOpenRight=m*.8;
      s.footLeftY-=m*(11*hop1+6*hop2);s.footRightY-=m*(6*hop1+11*hop2);s.footLeftAngle-=m*12*lift;s.footRightAngle+=m*12*lift;
      s.wingLeft+=m*(9+12*lift);s.wingRight-=m*(9+12*lift);s.earLeft+=m*7*lift;s.earRight-=m*7*lift;
      s.headAngle+=m*3*(hop1-hop2);s.tailTip+=m*5*lift;break;
    }
    case 'balanceWobble':{
      const balance=stage(p,.13,.28,.62,.78),settle=stage(p,.74,.84,.89,.99);
      const wobble=p<.2?0:Math.sin((p-.2)*tau*3.5)*Math.exp(-(p-.2)*1.8)*balance;
      applyEmotionalPerformance(s,'worried',e*balance,time,reduced);
      s.eyeOpen+=e*.10*balance;s.mouthOpen+=e*(.20*balance+.16*settle);s.mouthRound=e*balance;
      s.eyeJoy=e*settle;s.fxSparkle=e*settle*.45;
      if(reduced)break;
      s.bodyX+=m*(-5*balance+3*wobble);s.bodyAngle+=m*6*wobble;s.headAngle-=m*4*wobble;s.headYaw+=m*4*wobble;
      s.footRightY-=m*20*balance;s.footRightAngle+=m*12*balance;s.footLeftX-=m*2*balance;
      s.armLeftX-=m*22*balance;s.armRightX+=m*22*balance;s.armLeftY-=m*(15*balance+5*wobble);s.armRightY-=m*(15*balance-5*wobble);
      s.armHandLeft-=m*35*balance;s.armHandRight+=m*35*balance;s.pawOpenLeft=s.pawOpenRight=m*.6*balance;
      s.earLeft+=m*7*wobble;s.earRight+=m*7*wobble;s.tailBase-=m*6*wobble;s.wingLeft+=m*6*balance;s.wingRight-=m*6*balance;break;
    }
    case 'moonwalk':{
      const glide=stage(p,.12,.25,.72,.9),beat=Math.sin(p*tau*4),heel=Math.cos(p*tau*4);
      applyEmotionalPerformance(s,'proud',e*.6,time,reduced);
      s.eyeOpen+=e*.08;s.eyeUpperLid=e*.25;s.mouthOpen+=e*.03;
      if(reduced)break;
      s.rootX-=44*Math.sin(p*Math.PI)**2*glide;s.bodyX+=m*2*beat*glide;s.bodyY+=m*2*glide;s.bodyAngle+=m*3*glide;
      s.headYaw-=m*8*glide;s.headAngle-=m*2*glide;s.gazeX+=m*.55*glide;
      s.footLeftX+=m*11*beat*glide;s.footRightX-=m*11*beat*glide;
      s.footLeftY-=m*3.5*Math.max(0,heel)*glide;s.footRightY-=m*3.5*Math.max(0,-heel)*glide;
      s.footLeftAngle+=m*14*heel*glide;s.footRightAngle-=m*14*heel*glide;
      s.footLeftScaleY+=m*.04*Math.max(0,heel)*glide;s.footRightScaleY+=m*.04*Math.max(0,-heel)*glide;
      s.armLeftY+=m*3*beat*glide;s.armRightY-=m*3*beat*glide;s.armLeftX-=m*9*glide;s.armRightX+=m*9*glide;
      s.armHandLeft-=m*25*glide;s.armHandRight+=m*25*glide;s.tailBase+=m*4*Math.sin(p*tau*4-.5)*glide;break;
    }
  }
}
