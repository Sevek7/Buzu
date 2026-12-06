import type {CharacterState} from '../character/characterTypes';
import type {FlameFace} from './flameDesign';
import {clamp,smooth} from './flameDesign';
import {behaviors} from '../animation/AnimationStateMachine';
type Writer={attr:(part:string,key:string,value:string|number)=>void;opacity:(part:string,value:number)=>void};
const n=(v:number)=>Math.round(v*100)/100;
export const flameSneezeBeat=(age:number)=>smooth(.35,.41,age/behaviors.sneeze.duration)*(1-smooth(.50,.64,age/behaviors.sneeze.duration));
export const flameKissSend=(age:number)=>smooth(.34,.44,age/behaviors.blowKiss.duration)*(1-smooth(.58,.76,age/behaviors.blowKiss.duration));
export const flameSleepYawn=(age:number)=>smooth(.08,.24,age/behaviors.sleepy.duration)*(1-smooth(.65,.93,age/behaviors.sleepy.duration));
/** SVG secondary action sampled from the existing controller phase. No timers. */
export function drawFlamePerformance(f:FlameFace,s:CharacterState,w:Writer,ages={kiss:s.fxPhase,sneeze:s.fxPhase},bodyVisible=true){
 const t=s.reducedMotion?0:s.fxPhase,phase=(period:number,offset=0)=>((t/period+offset)%1+1)%1;
 const move=(part:string,x:number,y:number,r=0,scale=1)=>w.attr(part,'transform',`translate(${n(x)} ${n(y)}) rotate(${n(r)}) scale(${n(scale)})`);
 const alpha=(part:string,value:number)=>w.opacity(part,clamp(value,0,1));
 for(const name of ['dizzy','sneeze','kiss','bashful','frightened','heartbroken','bored','triumphant','inspired','focused','party','whistle'] as const)alpha(`act${name[0]!.toUpperCase()+name.slice(1)}`,f[name]);
 if(bodyVisible){alpha('actEnchanted',f.enchanted);alpha('actFocusEnergy',f.focused);alpha('actConfetti',f.party);
 alpha('heldSneezeTissue',f.sneeze*(s.reducedMotion?1:.65+.35*s.pawPeekRight));}
 if(f.dizzy>0)for(let i=0;i<3;i++){const a=t*3.4+i*Math.PI*2/3;move(`dizzySatellite${i}`,400+Math.cos(a)*157,151+Math.sin(a)*36,Math.sin(a)*18,.8+Math.sin(a)*.2);}
 if(f.sneeze>0){
 const puff=s.reducedMotion?.5:smooth(.40,.64,ages.sneeze/behaviors.sneeze.duration);
 move('sneezePuff',510+puff*155,433+puff*16,-9, .5+puff);alpha('sneezePuff',s.reducedMotion?.8:Math.max(s.fxAchoo,flameSneezeBeat(ages.sneeze)));
 }
 if(f.kiss>0){
 const kiss=s.reducedMotion?.5:smooth(.38,.78,ages.kiss/behaviors.blowKiss.duration);move('kissHeart',452+kiss*235,451-kiss*116,-12+kiss*25,.35+kiss*.7);alpha('kissHeart',s.reducedMotion?1:s.fxKiss);alpha('kissTrail',s.reducedMotion?.6:s.fxKiss*.65);
 }
 if(f.bashful>0)for(let i=0;i<4;i++){const u=phase(3.6,i/4);move(`bashfulPetal${i}`,i%2?620+u*25:188-u*25,435-u*150,t*30+i*45,.65+u*.3);alpha(`bashfulPetal${i}`,s.reducedMotion?.7:smooth(0,.12,u)*(1-smooth(.75,1,u)));}
 if(f.frightened>0){
 w.attr('shiverLines','transform',`translate(${n(s.reducedMotion?0:Math.sin(t*15)*3)} 0)`);const drop=phase(1.75);move('coldDrop',603,290+drop*138,8,.65);alpha('coldDrop',s.reducedMotion?1:Math.sin(drop*Math.PI)**2);
 }
 if(f.heartbroken>0){
 for(let i=0;i<7;i++){const u=phase(1.35,i/7);move(`rain${i}`,286+i*26-u*12,138+u*112);alpha(`rain${i}`,s.reducedMotion?.7:Math.sin(u*Math.PI)**2);}
 const broken=phase(3.8);move('brokenHeart',640+Math.sin(t)*8,300+broken*72,Math.sin(t*.7)*12,.7);alpha('brokenHeart',s.reducedMotion?1:1-smooth(.65,1,broken));
 }
 if(f.bored>0){
 for(let i=0;i<3;i++)alpha(`boredDot${i}`,s.reducedMotion?.7:.35+.65*Math.sin(t*1.4-i*.5)**2);
 const sigh=phase(3.9);move('sighPuff',469+sigh*118,476-sigh*32,-8,.45+sigh*.7);alpha('sighPuff',s.reducedMotion?.6:Math.sin(sigh*Math.PI)**2*.65);
 }
 if(f.triumphant>0)w.attr('victoryStar','transform',`rotate(${n(s.reducedMotion?0:Math.sin(t*2.2)*9)} 400 77)`);
 if(f.inspired>0)move('ideaBulb',636,224+(s.reducedMotion?0:Math.sin(t*2)*4),0,1+(s.reducedMotion?0:Math.sin(t*3)*.035));
 if(f.focused>0){
 w.attr('focusScan','transform',`translate(0 ${n(310+phase(2.6)*142)})`);
 if(bodyVisible)w.attr('focusRing','transform',`rotate(${n(t*48)} 400 742)`);
 }
 if(bodyVisible&&f.enchanted>0){
 move('magicOrb',400,729+(s.reducedMotion?0:Math.sin(t*2)*7),0,1+(s.reducedMotion?0:Math.sin(t*2.4)*.035));
 for(let i=0;i<4;i++){const a=t*1.6+i*Math.PI/2;move(`orbStar${i}`,400+Math.cos(a)*77,729+Math.sin(a)*37,t*20);}
 }
 if(f.whistle>0){
 for(let i=0;i<3;i++){const u=s.reducedMotion?.3+i*.23:phase(2.7,i/3),x=457+180*smooth(0,.46,u),y=478-180*smooth(.25,1,u);move(`whistleNote${i}`,x,y,-10+u*18,.42+u*.45);alpha(`whistleNote${i}`,s.reducedMotion?.85:smooth(.05,.2,u)*(1-smooth(.7,.95,u)));}
 }
 if(f.party>0){
 if(bodyVisible)for(let i=0;i<24;i++){const u=phase(4.5,i/24),seed=(i*73)%467;move(`confetti${i}`,165+seed+Math.sin(t*2+i)*15,20+u*1120,i*31+t*(i%2?65:-48),.6+(i%4)*.15);alpha(`confetti${i}`,s.reducedMotion?.7:smooth(0,.08,u)*(1-smooth(.88,1,u)));}
 for(let i=0;i<3;i++){const u=phase(2.8,i/3);move(`musicNote${i}`,i%2?180-u*25:625+u*25,410-u*180,Math.sin(t+i)*12,.6+i*.1);alpha(`musicNote${i}`,s.reducedMotion?.8:Math.sin(u*Math.PI)**2);}
 }
}
