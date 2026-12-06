import {clamp,type SoundId,type SoundPatch} from './AudioTypes';
import type {CreatureSource,Gesture} from './SoundPresets';
import {seededRandom} from './SoundVariations';
import {interpolatePitch} from './AudioEnvelope';

type WildSource=Extract<CreatureSource,'mumble'|'elastic'|'gloop'>;
export const isWildSource=(source:CreatureSource):source is WildSource=>source==='mumble'||source==='elastic'||source==='gloop';
const g=(start:number,length:number,ratio:number,curve:Gesture['curve'],level=.9):Gesture=>({start,length,ratio,curve,level});

// A performance is part of each identity: interruptions, recoil and suction have
// their own timing, rather than playing the same tune through three filters.
const performances:Record<WildSource,Record<SoundId,readonly Gesture[]>>={
  mumble:{
    happyChirp:[g(0,.17,.83,[.9,1.12,.95,.82],.72),g(.23,.14,1.02,[1,1.17,.96,.9],.8),g(.46,.51,1.08,[.88,1.26,1.08,.79])],
    curiousHmm:[g(.02,.22,.85,[1,.86,.97,1.1],.65),g(.39,.57,1,[.81,.92,1.16,1.31])],
    sleepyCoo:[g(.02,.92,.8,[1.08,.99,.8,.68],.65)],
    loveChime:[g(.02,.32,.93,[.86,1.07,1.1,.96],.7),g(.46,.49,.98,[.9,1.12,1.05,.86],.8)],
    sadWhimper:[g(.05,.22,.85,[1.07,.94,.88,.81],.52),g(.41,.52,.8,[1,.96,.81,.73],.6)],
    grumpyPuff:[g(0,.27,.7,[1.13,.91,.82,.78]),g(.40,.53,.82,[1.05,1.01,.87,.71],.8)],
    surprisedPip:[g(0,.2,1.1,[.72,1.38,1.17,1.02]),g(.44,.5,.95,[1.15,1.02,.94,.86],.55)],
    dizzyWobble:[g(.02,.92,.95,[.81,1.19,.88,1.11],.8)],
    angryGrowl:[g(0,.48,.71,[.94,1.08,.95,.78]),g(.59,.14,.88,[1.15,1.02,.9,.8]),g(.79,.17,.82,[1.14,.96,.85,.73])],
    scaredMew:[g(.03,.16,1,[.85,1.2,1.05,.87],.68),g(.29,.17,.95,[.89,1.18,.99,.83],.65),g(.59,.36,1.05,[.86,1.13,1.2,1.02],.7)],
    excitedChatter:[g(0,.12,.9,[.9,1.18,1.05,.9],.72),g(.18,.14,1,[.9,1.2,1.08,.86]),g(.39,.14,1.12,[.94,1.23,1.06,.91]),g(.66,.3,1.03,[.89,1.28,1.08,.76])],
    shyMurmur:[g(.13,.24,.8,[.88,1,.94,.82],.48),g(.55,.36,.87,[.9,1.07,.96,.79],.56)],
    attentionCall:[g(0,.19,.98,[.85,1.15,1.09,.9],.8),g(.31,.15,.93,[.9,1.11,1.01,.88],.72),g(.59,.37,1.06,[.88,1.19,1.11,.82])],
  },
  elastic:{
    happyChirp:[g(0,.53,.91,[.72,.98,1.35,.95]),g(.66,.30,1.12,[1.2,.83,1.09,.82],.8)],
    curiousHmm:[g(.02,.93,.95,[.78,.81,1.03,1.39],.85)],
    sleepyCoo:[g(.02,.92,.79,[1.16,.99,.83,.65],.67)],
    loveChime:[g(0,.42,.92,[.84,1.13,1.18,.96],.75),g(.54,.42,1.08,[.83,1.15,1.03,.77],.8)],
    sadWhimper:[g(.03,.93,.75,[1.16,1.02,.81,.67],.65)],
    grumpyPuff:[g(0,.58,.71,[.84,1.12,.9,.68]),g(.73,.22,.84,[1.16,.93,.83,.72],.7)],
    surprisedPip:[g(0,.95,1.04,[.65,1.48,1.04,.83])],
    dizzyWobble:[g(0,.96,.95,[.89,1.16,.86,1.08],.85)],
    angryGrowl:[g(0,.56,.71,[.81,1.23,.96,.71]),g(.68,.27,.88,[1.23,.88,1.02,.74])],
    scaredMew:[g(.02,.37,1.07,[1.18,.82,1.2,.93],.7),g(.53,.42,1.03,[1.19,.86,1.16,.82],.65)],
    excitedChatter:[g(0,.23,.92,[.72,1.25,1.13,.82],.8),g(.31,.25,1.07,[.76,1.31,1.08,.81]),g(.66,.30,1.14,[.8,1.3,1.09,.72])],
    shyMurmur:[g(.1,.83,.85,[.77,1.03,1.08,.73],.6)],
    attentionCall:[g(0,.24,.93,[.78,1.19,1.1,.85],.8),g(.42,.54,1.05,[.78,1.23,1.19,.82])],
  },
  gloop:{
    happyChirp:[g(0,.67,.94,[.73,1.12,1.03,.82]),g(.79,.17,1.24,[.8,1.22,1.02,.72],.82)],
    curiousHmm:[g(0,.33,.85,[1,.87,.99,1.09],.72),g(.48,.48,1.05,[.78,.96,1.17,1.3])],
    sleepyCoo:[g(.02,.93,.78,[1.08,.97,.82,.72],.68)],
    loveChime:[g(0,.94,.94,[.79,1.07,1.1,.81],.82)],
    sadWhimper:[g(.04,.91,.76,[1.1,1,.86,.71],.63)],
    grumpyPuff:[g(0,.72,.7,[.95,1.13,.87,.73]),g(.81,.15,.9,[1.08,.98,.83,.72],.68)],
    surprisedPip:[g(0,.3,.92,[.68,1.4,1.13,.93]),g(.48,.47,.86,[1.16,1,.89,.72],.7)],
    dizzyWobble:[g(0,.95,.91,[.82,1.13,.84,1.02],.83)],
    angryGrowl:[g(0,.77,.68,[.91,1.08,1.02,.78]),g(.84,.12,.91,[1.2,1.06,.86,.7],.8)],
    scaredMew:[g(.02,.26,1.01,[.79,1.21,1.09,.81],.65),g(.43,.52,.94,[.83,1.15,.96,.79],.73)],
    excitedChatter:[g(0,.19,.94,[.8,1.2,1.08,.76],.8),g(.27,.2,1.05,[.82,1.25,1.1,.8]),g(.55,.4,1.12,[.77,1.27,1.08,.74])],
    shyMurmur:[g(.12,.8,.83,[.86,1.05,.95,.75],.55)],
    attentionCall:[g(0,.28,.92,[.76,1.18,1.1,.85],.8),g(.46,.5,1.04,[.78,1.21,1.09,.78])],
  },
};
export function wildGestures(source:WildSource,sound:SoundId):readonly Gesture[]{return performances[source][sound];}

class Resonator{
  private a=0;private b=0;
  tick(input:number,frequency:number,bandwidth:number,rate:number):number{
    const radius=Math.exp(-Math.PI*bandwidth/rate),angle=2*Math.PI*frequency/rate;
    // Compensate the pole pair's low-frequency gain before soft saturation.
    const value=(1-radius)*2*Math.sin(angle)*input+2*radius*Math.cos(angle)*this.a-radius*radius*this.b;
    this.b=this.a;this.a=value;return value;
  }
}

export function wildExcitation(source:WildSource,patch:SoundPatch,gesture:Gesture,seconds:number,rate:number,index=0):Float32Array{
  const p=patch.parameters,out=new Float32Array(Math.ceil(seconds*rate));
  const random=seededRandom((patch.seed^Math.imul(patch.variation+1,65537)^Math.imul(index+1,8191))>>>0);
  const angry=patch.sound==='angryGrowl'||patch.sound==='grumpyPuff',sleepy=patch.sound==='sleepyCoo',scared=patch.sound==='scaredMew',excited=patch.sound==='excitedChatter';
  const pace=sleepy?1.8:scared?8.2:angry?5.2:excited?7.4:4.2;
  const mouth=new Resonator(),nose=new Resonator(),throat=new Resonator();
  const droplets=Array.from({length:3},()=>({age:10,phase:0,ratio:1,strength:0}));
  let phase=0,undertone=0,lowNoise=0,drift=0,secondary=0,spring=-.4,velocity=0,nextKick=0,dropIndex=0,nextDrop=0;
  for(let i=0;i<out.length;i++){
    const t=i/rate,u=i/Math.max(1,out.length-1),white=random()*2-1;
    drift+=(1-Math.exp(-2*Math.PI*11/rate))*(white-drift);lowNoise+=.12*(white-lowNoise);
    const vibrato=p.vibratoDepth*Math.sin(2*Math.PI*p.vibratoRate*t)+(scared?44*Math.sin(2*Math.PI*8.3*t):0)+(patch.sound==='dizzyWobble'?120*Math.sin(2*Math.PI*2.6*t):0);
    let frequency=clamp(p.pitch*gesture.ratio*interpolatePitch(gesture.curve,u)*2**(p.pitchSweep*(u-.2)/12+vibrato/1200),80,1100);
    if(source==='elastic'){
      // A struck damped spring bends pitch continuously: no pitch steps. The
      // cheek oscillator is coupled to it, so the timbre stretches with the note.
      if(t>=nextKick){velocity+=(angry?-1:1)*(6+random()*5);nextKick=t+(sleepy?.43:excited?.14:.23)+random()*.05;}
      const omega=2*Math.PI*(sleepy?3.1:angry?7.5:5.3);
      velocity+=(-omega*omega*spring-(7+p.softness*7)*velocity)/rate;spring+=velocity/rate;
      frequency=clamp(frequency*2**(spring*1.9),80,1250);
      phase=(phase+frequency/rate)%1;secondary=(secondary+frequency*(.49+spring*.16)/rate)%1;
      const stretch=Math.sin(2*Math.PI*phase+(1.1+p.richness*1.4)*Math.sin(2*Math.PI*secondary));
      const cheek=.5+.5*Math.sin(2*Math.PI*secondary+spring*2);
      out[i]=.65*Math.tanh(stretch*(.8+p.richness*.45))*(.66+.34*cheek)+.12*Math.sin(2*Math.PI*phase*.5)+lowNoise*p.noise*.5;
      continue;
    }
    phase=(phase+frequency/rate)%1;undertone=(undertone+frequency*.5/rate)%1;
    if(source==='mumble'){
      // Smooth, nasal cartoon chatter. Opening the mouth moves resonances but
      // never follows phonemes, words, sampled voices or a speech model.
      const chatter=.5+.5*Math.sin(2*Math.PI*pace*t+.8*Math.sin(2*Math.PI*1.9*t));
      const opening=chatter**(sleepy?1.2:2),gate=.17+.83*opening;
      const pulse=Math.sin(2*Math.PI*phase)+p.richness*(.52*Math.sin(4*Math.PI*phase)+.26*Math.sin(6*Math.PI*phase)+.12*Math.sin(8*Math.PI*phase));
      const excitation=pulse+lowNoise*p.noise*2.5;
      const nasal=nose.tick(excitation,frequency*(2.2+p.brightness*.8),160,rate);
      const oral=mouth.tick(excitation,520+opening*1050+p.brightness*350,210,rate);
      const rumble=(angry?.19:.08)*Math.sin(2*Math.PI*undertone);
      out[i]=Math.tanh((nasal*1.3+oral*2.1+pulse*.18+rumble)*(1+p.richness*.35))*.72*gate;
    }else{
      // A continuous wet throat plus short suction/release events. These
      // resonators swell BEFORE falling, unlike the earlier falling bubbles.
      const gulp=.5+.5*Math.sin(2*Math.PI*(sleepy?1.7:angry?6.1:3.3)*t+1.8*Math.sin(2*Math.PI*1.1*t));
      const wetPulse=Math.sin(2*Math.PI*phase+.9*Math.sin(2*Math.PI*undertone))+.35*p.richness*Math.sin(4*Math.PI*phase);
      const rumble=throat.tick(wetPulse+lowNoise*.7,frequency*(1.1+gulp*1.6),110+gulp*130,rate);
      if(t>=nextDrop){const drop=droplets[dropIndex++%3];drop.age=0;drop.phase=0;drop.ratio=.85+random()*.5;drop.strength=.65+random()*.35;nextDrop=t+(excited?.14:sleepy?.25:.18)+random()*.07;}
      let wet=0;
      for(const drop of droplets){
        if(drop.age<.4){const age=drop.age,tail=age<=.3?1:.5+.5*Math.cos(Math.PI*(age-.3)/.1);const swell=(1-Math.exp(-age/.016))*Math.exp(-age/(.055+p.softness*.045))*tail;
          drop.phase=(drop.phase+frequency*drop.ratio*(.65+1.8*Math.sin(Math.min(1,age/.12)*Math.PI))/rate)%1;
          wet+=Math.sin(2*Math.PI*drop.phase)*swell*drop.strength;
        }drop.age+=1/rate;
      }
      const suction=lowNoise*(.2+.8*(1-gulp)**3)*(1+p.noise*6);
      out[i]=.72*Math.tanh(wet*.8+rumble*1.9+wetPulse*.13+suction*.6);
    }
  }
  return out;
}
