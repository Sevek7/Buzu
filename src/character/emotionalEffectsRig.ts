import type {CharacterState} from './characterTypes';
import {clamp} from '../animation/easing';

export const emotionalEffectParts=[
  'emotionKiss','emotionWish','emotionAchoo',
  'faceHeatWash','faceCoolWash','eyeSpiralLeft','eyeSpiralRight','eyeHeartLeft','eyeHeartRight','eyeStarLeft','eyeStarRight',
  'emotionSteam','steamPuff0','steamPuff1','steamPuff2','emotionOrbit','dizzySwirl','dizzyStar0','dizzyStar1','dizzyStar2',
  'emotionSparkle','emotionGlint0','emotionGlint1','emotionGlint2','emotionGlint3','emotionSweat','sweatDrop0','sweatDrop1',
  'emotionCloud','rainDrop0','rainDrop1','rainDrop2','fallingTear0','fallingTear1','emotionResolve','emotionDots','emotionBubble','emotionQuestions',
] as const;
const effectChannels=[['emotionKiss','fxKiss'],['emotionWish','fxWish'],['emotionAchoo','fxAchoo'],['emotionSteam','fxSteam'],['emotionOrbit','fxOrbit'],['emotionSparkle','fxSparkle'],['emotionSweat','fxSweat'],['emotionCloud','fxCloud'],['emotionResolve','fxResolve'],['emotionDots','fxDots'],['emotionBubble','fxBubble'],['emotionQuestions','fxQuestions']] as const;
const glints=[[173,303],[540,324],[488,227],[228,198]] as const;
const fract=(n:number)=>n-Math.floor(n);
/** Fixed SVG nodes, driven exclusively by the controller's paused/reduced shared phase. */
export class EmotionalEffectsRig {
  constructor(private parts:Map<string,SVGElement>){}
  private attr(name:string,key:string,value:string|number){this.parts.get(name)!.setAttribute(key,`${value}`);}
  render(s:CharacterState,gx:number,gy:number):void{
    const time=s.reducedMotion?0:s.fxPhase,phase=time*Math.PI*2;
    const head=this.parts.get('headBase')!.getAttribute('d')!;
    this.attr('faceHeatWash','d',head);this.attr('faceCoolWash','d',head);
    this.attr('faceHeatWash','opacity',clamp(s.faceHeat));this.attr('faceCoolWash','opacity',clamp(s.faceCool));
    for(const side of ['Left','Right'] as const){
      const center=side==='Left'?6:-6;
      this.attr(`iris${side}`,'opacity',1-Math.max(clamp(s.eyeSpiral),clamp(s.eyeHeart)*.9,clamp(s.eyeStar)*.9));
      this.attr(`eyeSpiral${side}`,'opacity',clamp(s.eyeSpiral));
      this.attr(`eyeSpiral${side}`,'transform',`translate(${center+gx} ${4+gy}) rotate(${time*200*(side==='Left'?1:-1)})`);
      this.attr(`eyeHeart${side}`,'opacity',clamp(s.eyeHeart));
      this.attr(`eyeHeart${side}`,'transform',`translate(${center+gx} ${4+gy}) scale(${1+(s.reducedMotion?0:Math.sin(phase*.8)*.045)})`);
      this.attr(`eyeStar${side}`,'opacity',clamp(s.eyeStar));
      this.attr(`eyeStar${side}`,'transform',`translate(${center+gx} ${4+gy}) rotate(${s.reducedMotion?0:Math.sin(phase*.6)*7})`);
    }
    for(const [part,channel] of effectChannels)this.attr(part,'opacity',s.emotesEnabled?clamp(s[channel]):0);
    const kiss=s.reducedMotion?.55:clamp(s.kissTravel),wish=s.reducedMotion?.65:clamp(s.wishRise),sneeze=s.reducedMotion?.55:clamp(s.sneezeTravel);
    this.attr('emotionKiss','transform',`translate(${328-kiss*118} ${403-kiss*100}) rotate(${-kiss*18}) scale(${.55+kiss*.65})`);
    this.attr('emotionWish','transform',`translate(${350+Math.sin(wish*Math.PI)*12} ${452-wish*205}) rotate(${s.reducedMotion?0:time*75}) scale(${.55+wish*.55})`);
    this.attr('emotionAchoo','transform',`translate(${320-sneeze*122} ${410+sneeze*14}) scale(${.4+sneeze*.8})`);
    for(let i=0;i<3;i++){
      const progress=s.reducedMotion?.35+i*.15:fract(time*.65+i/3);
      const x=i===0?183:i===1?521:351,y=i===2?215:270;
      this.attr(`steamPuff${i}`,'transform',`translate(${x+(i===1?1:-1)*progress*14} ${y-progress*78}) scale(${.35+progress*.7})`);
      this.attr(`steamPuff${i}`,'opacity',s.reducedMotion?.8:Math.sin(progress*Math.PI));
      const angle=phase*.65+i*Math.PI*2/3;
      this.attr(`dizzyStar${i}`,'transform',`translate(${Math.cos(angle)*83} ${Math.sin(angle)*21}) rotate(${time*80+i*25}) scale(${.78+Math.sin(angle)*.15})`);
      this.attr(`dizzyStar${i}`,'opacity',.8+Math.sin(angle)*.2);
      const rain=s.reducedMotion?.4:fract(time*.7+i/3);
      this.attr(`rainDrop${i}`,'transform',`translate(${327+i*23} ${194+rain*39}) scale(.65)`);
      this.attr(`rainDrop${i}`,'opacity',s.reducedMotion?.7:Math.sin(rain*Math.PI));
    }
    this.attr('dizzySwirl','transform',`rotate(${time*140})`);
    for(let i=0;i<4;i++){
      const pulse=s.reducedMotion?1:.73+Math.sin(phase*.65+i*1.8)*.27;
      this.attr(`emotionGlint${i}`,'transform',`translate(${glints[i][0]} ${glints[i][1]-(s.reducedMotion?0:Math.sin(phase*.35+i)*4)}) rotate(${i*14}) scale(${pulse*(i%2?.75:1)})`);
      this.attr(`emotionGlint${i}`,'opacity',pulse);
    }
    for(let i=0;i<2;i++){
      const drop=s.reducedMotion?.3:fract(time*.55+i*.5);
      this.attr(`sweatDrop${i}`,'transform',`translate(${i?185:520} ${310+i*20+drop*25}) rotate(${i?-13:13}) scale(${i?.65:1})`);
      this.attr(`sweatDrop${i}`,'opacity',s.reducedMotion?.85:Math.sin(drop*Math.PI));
      const tear=s.reducedMotion?.3:fract(time*.65+i*.5);
      this.attr(`fallingTear${i}`,'transform',`translate(${i?480:221} ${416+tear*33}) scale(.85)`);
      this.attr(`fallingTear${i}`,'opacity',s.reducedMotion?.8:Math.sin(tear*Math.PI));
    }
    this.attr('emotionDots','transform',`translate(549 ${270-(s.reducedMotion?0:Math.sin(phase*.3)*3)})`);
    this.attr('emotionBubble','transform',`translate(530 332) scale(${s.reducedMotion?1:.85+Math.sin(phase*.22)*.15})`);
    this.attr('emotionResolve','transform',`translate(545 305) scale(${s.reducedMotion?1:.95+Math.sin(phase*.85)*.05})`);
    // Existing heart/sigh artwork participates in the same performance clock.
    if(s.fxWeight>0){
      const heartScale=s.reducedMotion?1:1+Math.sin(phase*.65)*.07;
      this.attr('restHearts','transform',`translate(350 ${300-(s.reducedMotion?0:s.emoteFloat*.6)}) scale(${heartScale}) translate(-350 -300)`);
      this.attr('emoteSigh','transform',`translate(${391+(s.reducedMotion?0:Math.sin(phase*.28)*6)} ${418-(s.reducedMotion?0:s.emoteFloat*.5)}) scale(1.4)`);
      this.attr('emoteGrumpy','transform',`translate(523 ${280-(s.reducedMotion?0:s.emoteFloat*.5)}) scale(1.45)`);
    }
  }
}
