import {clamp,type SoundId,type SoundPatch} from './AudioTypes';
import type {CreatureSource,Gesture} from './SoundPresets';
import {interpolatePitch} from './AudioEnvelope';
import {seededRandom} from './SoundVariations';

type CartoonSource=Extract<CreatureSource,'toonFalsetto'|'toonRound'>;
export const isCartoonSource=(source:CreatureSource):source is CartoonSource=>source==='toonFalsetto'||source==='toonRound';
const g=(start:number,length:number,ratio:number,curve:Gesture['curve'],level=.85):Gesture=>({start,length,ratio,curve,level});
const performances:Record<CartoonSource,Record<SoundId,readonly Gesture[]>>={
  toonFalsetto:{
    happyChirp:[g(0,.19,.89,[.9,1.12,1.18,.98],.75),g(.27,.20,1.03,[.93,1.16,1.12,.96],.9),g(.58,.38,1.08,[.92,1.21,1.1,.85])],
    curiousHmm:[g(.03,.24,.9,[1,.92,1.08,1.16],.68),g(.41,.55,1.03,[.9,1.04,1.22,1.30])],
    sleepyCoo:[g(.03,.92,.84,[1.06,.98,.86,.76],.6)],
    loveChime:[g(.03,.35,.94,[.88,1.06,1.1,.98],.72),g(.49,.46,1.07,[.92,1.14,1.04,.85],.8)],
    sadWhimper:[g(.04,.36,.96,[1.04,.98,.86,.76],.62),g(.55,.39,.86,[1.01,.94,.82,.71],.47)],
    grumpyPuff:[g(.02,.32,.79,[1.12,1.03,.89,.76],.84),g(.48,.45,.89,[1.1,1,.87,.73],.72)],
    surprisedPip:[g(.01,.65,1.01,[.72,1.30,1.17,1.01],.9),g(.8,.15,.96,[1.1,1.02,.94,.84],.5)],
    dizzyWobble:[g(.03,.92,.96,[.86,1.14,.88,1.02],.8)],
    angryGrowl:[g(.02,.42,.79,[1.1,1.03,.94,.81],.9),g(.55,.17,.91,[1.14,1.05,.91,.79],.84),g(.8,.15,.86,[1.12,1.01,.88,.73],.74)],
    scaredMew:[g(.03,.18,.97,[.82,1.18,1.05,.88],.65),g(.32,.20,1.03,[.9,1.19,1.04,.86],.59),g(.69,.26,.94,[.94,1.12,.97,.79],.49)],
    excitedChatter:[g(0,.15,.93,[.88,1.16,1.1,.94],.7),g(.22,.17,1.01,[.91,1.20,1.12,.94],.84),g(.46,.18,1.08,[.94,1.21,1.11,.93],.94),g(.73,.23,1.13,[.97,1.21,1.09,.83],.86)],
    shyMurmur:[g(.13,.29,.88,[.91,1.04,.97,.83],.46),g(.60,.31,.83,[.94,1.03,.92,.77],.39)],
    attentionCall:[g(0,.19,.94,[.85,1.15,1.12,.96],.8),g(.31,.22,1.04,[.9,1.20,1.11,.94],.9),g(.68,.28,1.08,[.94,1.18,1.06,.86],.75)],
  },
  toonRound:{
    happyChirp:[g(0,.34,.91,[.83,1.12,1.18,.98],.8),g(.46,.49,1.05,[.88,1.20,1.08,.81],.9)],
    curiousHmm:[g(.02,.93,.97,[.86,.9,1.11,1.31],.83)],
    sleepyCoo:[g(.04,.91,.82,[1.08,.98,.86,.73],.58)],
    loveChime:[g(.03,.40,.94,[.87,1.08,1.11,.98],.74),g(.55,.40,1.08,[.91,1.12,1.02,.82],.8)],
    sadWhimper:[g(.04,.90,.9,[1.09,1,.84,.69],.58)],
    grumpyPuff:[g(.02,.47,.79,[1.12,1.02,.86,.74],.82),g(.65,.29,.89,[1.1,.98,.86,.72],.66)],
    surprisedPip:[g(.01,.94,1.02,[.72,1.31,1.13,.84],.85)],
    dizzyWobble:[g(.02,.93,.95,[.88,1.15,.86,1.01],.79)],
    angryGrowl:[g(.01,.58,.77,[1.09,1.05,.92,.78],.88),g(.73,.22,.91,[1.15,1.02,.87,.73],.75)],
    scaredMew:[g(.04,.31,.98,[.83,1.18,1.03,.85],.62),g(.51,.44,.94,[.9,1.16,.98,.78],.53)],
    excitedChatter:[g(0,.23,.91,[.83,1.19,1.13,.94],.74),g(.33,.24,1.04,[.89,1.22,1.10,.91],.9),g(.68,.28,1.11,[.93,1.22,1.07,.81],.84)],
    shyMurmur:[g(.14,.78,.86,[.89,1.05,.95,.76],.45)],
    attentionCall:[g(0,.25,.93,[.83,1.16,1.11,.94],.8),g(.43,.52,1.06,[.89,1.2,1.07,.82],.88)],
  },
};
export const cartoonGestures=(source:CartoonSource,sound:SoundId):readonly Gesture[]=>performances[source][sound];

class Resonance{
  a=0;b=0;
  tick(input:number,frequency:number,bandwidth:number,rate:number){
    const radius=Math.exp(-Math.PI*bandwidth/rate),angle=2*Math.PI*frequency/rate;
    const value=(1-radius)*2*Math.sin(angle)*input+2*radius*Math.cos(angle)*this.a-radius*radius*this.b;
    this.b=this.a;this.a=value;return value;
  }
}

/** Original nonverbal cartoon falsettos. Procedural flow pulses, breath and
 * moving resonances only: no samples, actor recordings, words or speech model.
 */
export function cartoonExcitation(source:CartoonSource,patch:SoundPatch,gesture:Gesture,seconds:number,rate:number,index=0):Float32Array{
  const p=patch.parameters,out=new Float32Array(Math.ceil(seconds*rate)),thin=source==='toonFalsetto';
  const random=seededRandom((patch.seed^Math.imul(patch.variation+1,65537)^Math.imul(index+1,8191))>>>0);
  const mid=new Resonance(),upper=new Resonance();
  const sad=patch.sound==='sadWhimper',scared=patch.sound==='scaredMew',sleepy=patch.sound==='sleepyCoo',shy=patch.sound==='shyMurmur';
  const playful=patch.sound==='happyChirp'||patch.sound==='excitedChatter'||patch.sound==='attentionCall',angry=patch.sound==='angryGrowl'||patch.sound==='grumpyPuff';
  let phase=0,sub=0,previousFlow=0,noise=0,drift=0,cyclePitch=1;
  for(let i=0;i<out.length;i++){
    const t=i/rate,u=i/Math.max(1,out.length-1),white=random()*2-1;
    noise+=.14*(white-noise);drift+=(1-Math.exp(-2*Math.PI*15/rate))*(white-drift);
    const tremble=(sad?24:scared?35:shy?12:0)*Math.sin(2*Math.PI*(sad?3.9:6.5)*t+.4*Math.sin(2*Math.PI*1.3*t))*Math.sin(Math.PI*u);
    const vibrato=p.vibratoDepth*Math.sin(2*Math.PI*p.vibratoRate*t)+tremble+(patch.sound==='dizzyWobble'?100*Math.sin(2*Math.PI*2.7*t):0);
    const frequency=clamp(p.pitch*gesture.ratio*interpolatePitch(gesture.curve,u)*2**(p.pitchSweep*(u-.2)/12+vibrato/1200),95,1100);
    phase+=frequency*cyclePitch/rate;if(phase>=1){phase-=1;cyclePitch=1+(random()*2-1)*(thin?.006:.01);}
    sub=(sub+frequency*.5/rate)%1;
    const opening=(thin?.70:.59)+.035*Math.sin(2*Math.PI*(sleepy?1.4:3.1)*t);
    const flow=phase<opening?Math.sin(Math.PI*phase/opening)**2:0;
    const pulse=(flow-previousFlow)*rate/frequency*.22;previousFlow=flow;
    const mouth=.5+.5*Math.sin(Math.PI*u+.35*Math.sin(2*Math.PI*(angry?5:2.6)*t));
    const nasal=mid.tick(pulse+noise*p.noise, (thin?1100:850)+mouth*(thin?650:550)+p.brightness*250,thin?240:300,rate);
    const smile=upper.tick(pulse, (thin?2400:1950)+mouth*420,450,rate);
    const voiced=(thin?.30:.42)*Math.sin(2*Math.PI*phase)+(.20+p.richness*.12)*pulse+(thin?.52:.40)*nasal+(thin?.16:.10)*smile+(thin?0:.05)*Math.sin(2*Math.PI*sub);
    const chuckle=playful?(thin?.67+.33*(.5+.5*Math.sin(2*Math.PI*5.7*t)):.79+.21*(.5+.5*Math.sin(2*Math.PI*3.8*t))):1;
    const breath=noise*p.noise*(thin?1.2:1.7)*(.4+.6*mouth);
    out[i]=.73*Math.tanh(voiced*(1.35+p.richness*.25))*chuckle+breath;
  }
  return out;
}
