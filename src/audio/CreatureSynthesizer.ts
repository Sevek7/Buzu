import {clamp,type SoundId,type SoundPatch} from './AudioTypes';
import {type Gesture,voiceIdentities,soundPresets} from './SoundPresets';
import {seededRandom} from './SoundVariations';
import {amplitudeCurve,interpolatePitch,LEAD} from './AudioEnvelope';
import {isWildSource,wildGestures,wildExcitation} from './WildCreatureSynthesizer';
import {isGentleSource,gentleGestures,gentleExcitation} from './GentleCreatureSynthesizer';
import {isCartoonSource,cartoonGestures,cartoonExcitation} from './CartoonSynthesizer';

const woodPhrase=(start:number,length:number,ratio:number,curve:Gesture['curve'],level=.85):Gesture=>({start,length,ratio,curve,level});
const woodVariationPhrases:Record<SoundId,readonly Gesture[]>={
  happyChirp:[woodPhrase(0,.22,.93,[.92,1.07,1.04,.92],.78),woodPhrase(.30,.24,1.02,[.95,1.13,1.05,.90],.9),woodPhrase(.65,.31,1.07,[.96,1.09,1,.83])],
  curiousHmm:[woodPhrase(.03,.27,.88,[1,.93,1.04,1.12],.70),woodPhrase(.41,.55,1.02,[.91,1.04,1.18,1.27])],
  sleepyCoo:[woodPhrase(.03,.92,.84,[1.06,.99,.88,.77],.62)],
  loveChime:[woodPhrase(.03,.36,.94,[.9,1.06,1.09,.98],.73),woodPhrase(.49,.46,1.07,[.93,1.11,1.02,.84],.8)],
  sadWhimper:[woodPhrase(.04,.35,.94,[1.06,.99,.87,.76],.59),woodPhrase(.55,.39,.85,[1.02,.93,.83,.71],.46)],
  grumpyPuff:[woodPhrase(.02,.36,.82,[1.10,1.01,.89,.77],.84),woodPhrase(.53,.40,.89,[1.08,.99,.85,.73],.70)],
  surprisedPip:[woodPhrase(.02,.64,1.01,[.79,1.22,1.12,.97],.86),woodPhrase(.79,.16,.96,[1.07,1.01,.92,.83],.49)],
  dizzyWobble:[woodPhrase(.02,.93,.95,[.89,1.11,.89,1.01],.79)],
  angryGrowl:[woodPhrase(.02,.48,.81,[1.08,1.03,.93,.79],.88),woodPhrase(.65,.30,.91,[1.11,1.01,.88,.75],.76)],
  scaredMew:[woodPhrase(.03,.27,.98,[.86,1.14,1.02,.85],.63),woodPhrase(.48,.46,.94,[.91,1.12,.98,.79],.53)],
  excitedChatter:[woodPhrase(0,.18,.94,[.90,1.14,1.08,.94],.72),woodPhrase(.25,.19,1.03,[.93,1.16,1.09,.92],.86),woodPhrase(.51,.18,1.08,[.96,1.17,1.07,.91],.91),woodPhrase(.77,.19,1.10,[.97,1.16,1.04,.83],.78)],
  shyMurmur:[woodPhrase(.12,.30,.87,[.91,1.03,.96,.81],.46),woodPhrase(.60,.31,.82,[.94,1.02,.91,.77],.38)],
  attentionCall:[woodPhrase(0,.23,.95,[.87,1.12,1.08,.95],.79),woodPhrase(.38,.25,1.04,[.93,1.16,1.08,.92],.88),woodPhrase(.76,.19,1.07,[.97,1.12,1.02,.85],.67)],
};

/** Deliberately different sound sources. This module does not use the feline
 * glottal exciter or its vocal-tract filters. All are synthesized, nonverbal calls.
 */
export function creatureGestures(patch:SoundPatch):readonly Gesture[]{
  if(patch.voice==='woodBongoBounce')return woodVariationPhrases[patch.sound];
  const source=voiceIdentities[patch.voice].creature?.source;
  if(source&&isCartoonSource(source))return cartoonGestures(source,patch.sound);
  if(source&&isWildSource(source))return wildGestures(source,patch.sound);
  if(source&&isGentleSource(source))return gentleGestures(source,patch.sound,patch.voice);
  if(patch.sound==='happyChirp'){
    if(source==='rasp')return [{start:0,length:.32,ratio:.95,level:.85,curve:[.93,1.1,1,.86]},{start:.43,length:.53,ratio:1,level:1,curve:[.9,1.13,1.03,.82]}];
    if(source==='wood')return [{start:0,length:.35,ratio:.95,level:.85,curve:[.94,1.04,1,.92]},{start:.48,length:.48,ratio:1,level:.95,curve:[.95,1.07,1.02,.9]}];
    if(source==='crystal')return [{start:.02,length:.40,ratio:1,level:.82,curve:[.94,1.05,1.1,1.02]},{start:.52,length:.44,ratio:1.08,level:.85,curve:[.96,1.08,1.04,.92]}];
    if(source==='cloud')return [{start:.02,length:.94,ratio:1,level:1,curve:[.9,1.08,1.02,.87]}];
    return [{start:.02,length:.94,ratio:1,level:.95,curve:source==='air'?[.92,1.08,1.14,.99]:[1.05,.95,1.02,.87]}];
  }
  return soundPresets[patch.sound].gestures;
}

export function creatureExcitation(patch:SoundPatch,gesture:Gesture,seconds:number,rate:number,index=0):Float32Array{
  const model=voiceIdentities[patch.voice].creature?.source;
  if(!model)throw Error('A creature source is required.');
  if(isCartoonSource(model))return cartoonExcitation(model,patch,gesture,seconds,rate,index);
  if(isWildSource(model))return wildExcitation(model,patch,gesture,seconds,rate,index);
  if(model==='woodCrystal'){
    // Actual M + N source kernels, kept at their characteristic relative pitches.
    // The glass blooms behind the wooden onset instead of doubling the attack.
    const wood=creatureExcitation({...patch,voice:'woodBongo',parameters:{...patch.parameters,pitch:patch.parameters.pitch*265/320}},gesture,seconds,rate,index);
    const glass=creatureExcitation({...patch,voice:'crystalPrism',parameters:{...patch.parameters,pitch:patch.parameters.pitch*435/320}},gesture,seconds,rate,index);
    for(let i=0;i<wood.length;i++){const u=i/Math.max(1,wood.length-1),bloom=.28+.14*(u*u*(3-2*u));wood[i]=wood[i]*.60+glass[i]*bloom;}
    return wood;
  }
  if(isGentleSource(model))return gentleExcitation(model,patch,gesture,seconds,rate,index);
  const p=patch.parameters,expression=soundPresets[patch.sound].feline,out=new Float32Array(Math.ceil(seconds*rate)),woodVariation=patch.voice==='woodBongoBounce';
  const random=seededRandom((patch.seed^Math.imul(patch.variation+1,65537)^Math.imul(index+1,8191))>>>0);
  const driftAlpha=1-Math.exp(-2*Math.PI*19/rate);
  let phase=0,subPhase=0,drift=0,noiseLow=0,cycle=0,cyclePitch=1,res1=0,res2=0,nextBubble=0;
  const bubbles=Array.from({length:3},()=>({age:10,phase:0,ratio:1,strength:0}));let bubbleIndex=0;
  const woodModes=[{ratio:1,weight:.72},{ratio:2.756,weight:.24},{ratio:5.404,weight:.10}],woodStrikes=Array.from({length:woodVariation?4:3},()=>({age:10,phases:[0,0,0],strength:0}));let woodIndex=0;
  const glassPhases=[0,0,0],glassRatios=[1,2.71,4.19],glassWeights=[.45,.12+p.richness*.12,.045+p.richness*.07];let nextWood=0,cloudLow=0,cloudMid=0;
  for(let i=0;i<out.length;i++){
    const t=i/rate,u=i/Math.max(1,out.length-1),white=random()*2-1;
    drift+=driftAlpha*(white-drift);noiseLow+=.14*(white-noiseLow);
    const wobble=p.vibratoDepth*Math.sin(2*Math.PI*p.vibratoRate*t)+Math.sin(2*Math.PI*2.8*t)*(patch.sound==='dizzyWobble'?70:0)+Math.sin(2*Math.PI*(expression?.trembleRate??1)*t)*(expression?.trembleCents??0)*Math.sin(Math.PI*u);
    const frequency=clamp(p.pitch*gesture.ratio*interpolatePitch(gesture.curve,u)*2**(p.pitchSweep*(u-.2)/12+wobble/1200),95,1100);
    phase+=frequency*cyclePitch/rate;if(phase>=1){phase-=1;cycle++;cyclePitch=1+(random()*2-1)*.022*(expression?.roughness??1);}
    subPhase=(subPhase+frequency*.5/rate)%1;
    if(model==='rasp'){
      // Softly saturated pulse train plus irregular subharmonic creak.
      const throat=.78+.22*Math.sin(2*Math.PI*(18+drift*8)*t);
      const alternating=cycle%2?.73:1;
      const voiced=.69*Math.tanh((1.4+p.richness*3.5)*Math.sin(2*Math.PI*phase))+.19*Math.sin(2*Math.PI*subPhase);
      out[i]=(.70*voiced*throat*alternating+noiseLow*p.noise*.65);
    }else if(model==='air'){
      // A breath-excited pipe: stochastic resonance plus a quiet whistle.
      const center=clamp(frequency*(1.45+p.brightness*.35),180,2100),radius=Math.exp(-Math.PI*(100+p.brightness*230)/rate);
      const resonance=2*radius*Math.cos(2*Math.PI*center/rate)*res1-radius*radius*res2+(1-radius)*white;
      res2=res1;res1=resonance;
      const breath=.25+.75*p.noise/.18;
      out[i]=.54*Math.tanh(resonance*2.2)*breath+(.12+p.richness*.10)*Math.sin(2*Math.PI*phase)+noiseLow*p.noise*.14;
    }else if(model==='bubble'){
      // Three bounded resonators excited at irregular intervals. Each bubble
      // has a fast downward pitch glide and a soft, exponentially damped body.
      if(t>=nextBubble){const bubble=bubbles[bubbleIndex++%bubbles.length];bubble.age=0;bubble.phase=0;bubble.ratio=.85+random()*.30;bubble.strength=.72+random()*.28;nextBubble=t+.075+random()*.075;}
      let sum=0;
      for(const bubble of bubbles){
        const age=bubble.age,tau=.026+p.softness*.035;
        if(age<.32){const attack=1-Math.exp(-age/.003),envelope=attack*Math.exp(-age/tau)*bubble.strength;const pitch=frequency*bubble.ratio*(.57+1.03*Math.exp(-age/.026));bubble.phase=(bubble.phase+pitch/rate)%1;sum+=envelope*(Math.sin(2*Math.PI*bubble.phase)+p.richness*.25*Math.sin(4*Math.PI*bubble.phase));}
        bubble.age+=1/rate;
      }
      out[i]=.78*Math.tanh(sum*1.18)+noiseLow*p.noise*.28;
    }else if(model==='wood'){
      // A soft mallet excites short, fixed-frequency wooden modes. Unlike the
      // bubbles, these have no rapid pitch drop; a low hum ties the knocks into a call.
      if(t>=nextWood){const strike=woodStrikes[woodIndex++%woodStrikes.length];strike.age=0;strike.strength=.75+random()*.25;strike.phases.fill(0);nextWood=woodVariation?t+(patch.sound==='sleepyCoo'||patch.sound==='sadWhimper'?.40:woodIndex%2?.11:.25)+random()*.025:t+.14+random()*.075;}
      let modes=0;
      for(const strike of woodStrikes){
        if(strike.age<.4){const tail=strike.age<=.32?1:.5+.5*Math.cos(Math.PI*(strike.age-.32)/.08);for(let k=0;k<woodModes.length;k++){const mode=woodModes[k];strike.phases[k]=(strike.phases[k]+frequency*mode.ratio/rate)%1;const tau=(woodVariation?.085+p.softness*.06:.065+p.softness*.045)/Math.sqrt(mode.ratio);modes+=mode.weight*Math.sin(2*Math.PI*strike.phases[k])*Math.exp(-strike.age/tau)*(1-Math.exp(-strike.age/(woodVariation?.009:.004)))*strike.strength*tail;}}
        strike.age+=1/rate;
      }
      const hum=woodVariation?(.23*Math.sin(2*Math.PI*subPhase)+.06*Math.sin(2*Math.PI*phase))*(.45+.55*Math.sin(Math.PI*u)):.16*Math.sin(2*Math.PI*subPhase)*(.65+.35*Math.sin(Math.PI*u));
      out[i]=.77*Math.tanh(modes*(1+p.richness*.5))+hum+noiseLow*p.noise*.18;
    }else if(model==='crystal'){
      // Continuous bowed-glass modes, not a hard notification bell. Independent
      // phases and inharmonic ratios give a long, gently beating crystalline body.
      let glass=0;
      for(let k=0;k<3;k++){glassPhases[k]=(glassPhases[k]+frequency*glassRatios[k]*(1+drift*.006*(k+1))/rate)%1;glass+=glassWeights[k]*Math.sin(2*Math.PI*glassPhases[k]);}
      const shimmer=.84+.16*Math.sin(2*Math.PI*(3.2+p.vibratoRate*.35)*t+u);
      out[i]=glass*shimmer+noiseLow*p.noise*.35;
    }else{
      // Unvoiced broad turbulence: no oscillator/whistle or tuned pipe. Pitch
      // controls the breath coloration, while slow puffs shape its character.
      const lowAlpha=1-Math.exp(-2*Math.PI*frequency*.45/rate),midAlpha=1-Math.exp(-2*Math.PI*frequency*(2.5+p.brightness*3)/rate);
      cloudLow+=lowAlpha*(white-cloudLow);cloudMid+=midAlpha*(white-cloudMid);
      const turbulence=cloudLow*(.9+p.richness*.6)+(cloudMid-cloudLow)*(.65+p.richness*.3);
      const puff=.26+.74*(.5+.5*Math.sin(2*Math.PI*(2.4+u*.8)*t+drift*2))**2;
      out[i]=.86*Math.tanh(turbulence*3.6)*puff*(.50+.50*p.noise/.18);
    }
  }
  return out;
}

export function buildCreatureGraph(ctx:BaseAudioContext,patch:SoundPatch,output:GainNode):void{
  const p=patch.parameters,model=voiceIdentities[patch.voice].creature!.source;
  for(const [index,gesture] of creatureGestures(patch).entries()){
    const start=LEAD+gesture.start*p.duration,length=gesture.length*p.duration;
    const samples=creatureExcitation(patch,gesture,length,ctx.sampleRate,index),buffer=ctx.createBuffer(1,samples.length,ctx.sampleRate);buffer.getChannelData(0).set(samples);
    const source=ctx.createBufferSource(),gain=ctx.createGain(),filter=ctx.createBiquadFilter(),dc=ctx.createBiquadFilter();source.buffer=buffer;
    const curve=amplitudeCurve(length,p.attack,p.release,p.softness);for(let i=0;i<curve.length;i++)curve[i]*=gesture.level;
    gain.gain.setValueCurveAtTime(curve,start,length);filter.type='lowpass';filter.Q.value=.5;
    filter.frequency.value=model==='wood'?1000+p.brightness*1900:model==='crystal'?1800+p.brightness*2600:model==='cloud'?1000+p.brightness*1800:(model==='air'?1300:model==='bubble'?900:1100)+p.brightness*(model==='air'?2600:2300);
    dc.type='highpass';dc.frequency.value=45;dc.Q.value=.5;
    source.connect(dc);dc.connect(filter);filter.connect(gain);gain.connect(output);source.start(start);source.stop(start+length+.008);
  }
}
