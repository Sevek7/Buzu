import {clamp,type SoundId,type SoundPatch,type VoiceId} from './AudioTypes';
import {soundPresets,type CreatureSource,type Gesture} from './SoundPresets';
import {interpolatePitch} from './AudioEnvelope';
import {seededRandom} from './SoundVariations';

type GentleSource=Extract<CreatureSource,'pluck'|'duet'|'cuddle'|'firefly'|'woodCrystal'>;
export const isGentleSource=(source:CreatureSource):source is GentleSource=>['pluck','duet','cuddle','firefly','woodCrystal'].includes(source);
const g=(start:number,length:number,ratio:number,curve:Gesture['curve'],level=.85):Gesture=>({start,length,ratio,curve,level});
const phrases:Record<GentleSource,Partial<Record<SoundId,readonly Gesture[]>>>={
  pluck:{
    happyChirp:[g(0,.29,.92,[.91,1.06,1.12,.95]),g(.37,.25,1.03,[.94,1.12,1.08,.91]),g(.72,.24,1.12,[1,1.15,1.02,.83],.75)],
    curiousHmm:[g(0,.37,.87,[1,.91,1,1.12],.7),g(.52,.43,1.03,[.9,1.07,1.2,1.26])],
    sleepyCoo:[g(.02,.93,.84,[1.08,.99,.87,.77],.65)],
    loveChime:[g(.02,.37,.92,[.9,1.06,1.1,.98],.72),g(.51,.44,1.08,[.94,1.1,1.03,.86],.78)],
  },
  duet:{
    happyChirp:[g(0,.42,.94,[.88,1.07,1.13,.96]),g(.53,.43,1.02,[.94,1.15,1.06,.87])],
    curiousHmm:[g(.02,.93,.97,[.9,.91,1.11,1.25])],
    sleepyCoo:[g(.02,.92,.8,[1.09,.99,.9,.79],.65)],
    loveChime:[g(0,.95,.96,[.88,1.09,1.04,.85],.8)],
  },
  cuddle:{
    happyChirp:[g(.02,.57,.95,[.87,1.08,1.12,.97]),g(.69,.26,1.07,[.96,1.12,1.03,.88],.65)],
    curiousHmm:[g(.04,.91,.94,[.9,.92,1.04,1.22],.8)],
    sleepyCoo:[g(.03,.91,.78,[1.09,.99,.87,.73],.6)],
    loveChime:[g(.02,.94,.91,[.88,1.05,1.07,.82],.75)],
  },
  firefly:{
    happyChirp:[g(0,.22,.95,[.88,1.1,1.14,.96],.72),g(.32,.31,1.05,[.93,1.15,1.09,.92]),g(.74,.22,1.12,[.99,1.16,1.03,.85],.68)],
    curiousHmm:[g(.03,.3,.9,[.97,.92,1.06,1.13],.65),g(.47,.48,1.02,[.91,1.08,1.19,1.27],.8)],
    sleepyCoo:[g(.03,.92,.86,[1.06,.99,.91,.82],.58)],
    loveChime:[g(.02,.4,.96,[.91,1.07,1.11,.96],.68),g(.55,.4,1.11,[.96,1.1,1.05,.88],.75)],
  },
  woodCrystal:{
    happyChirp:[g(0,.39,.96,[.93,1.06,1.08,.96]),g(.49,.47,1.04,[.94,1.13,1.04,.88])],
    curiousHmm:[g(.02,.32,.89,[1,.94,1.02,1.13],.72),g(.47,.49,1.02,[.92,1.08,1.2,1.25])],
    sleepyCoo:[g(.02,.94,.83,[1.07,.99,.88,.78],.66)],
    loveChime:[g(.02,.41,.96,[.91,1.06,1.08,.98],.76),g(.53,.43,1.11,[.94,1.09,1.02,.87],.8)],
  },
};
const expressivePluckPhrases:Record<SoundId,readonly Gesture[]>={
  happyChirp:[g(0,.23,.93,[.91,1.13,1.18,.98],.87),g(.31,.24,1.05,[.93,1.15,1.1,.94],.94),g(.65,.31,1.14,[.96,1.19,1.11,.86],.9)],
  curiousHmm:[g(.02,.23,.9,[1,.92,1.06,1.14],.72),g(.39,.57,1.04,[.91,1.07,1.22,1.32],.85)],
  sleepyCoo:[g(.03,.92,.83,[1.08,.98,.86,.74],.6)],
  loveChime:[g(.03,.34,.94,[.89,1.06,1.1,.99],.74),g(.46,.49,1.06,[.92,1.12,1.05,.83],.8)],
  sadWhimper:[g(.04,.38,.95,[1.06,1,.86,.72],.64),g(.54,.40,.84,[1.01,.94,.83,.69],.48)],
  grumpyPuff:[g(.02,.32,.85,[1.1,1.01,.88,.76],.84),g(.49,.44,.78,[1.08,.97,.84,.71],.7)],
  surprisedPip:[g(.01,.63,1.03,[.8,1.28,1.17,1],.9),g(.78,.17,.96,[1.1,1.02,.94,.87],.5)],
  dizzyWobble:[g(.02,.93,.96,[.9,1.13,.88,1.02],.8)],
  angryGrowl:[g(.02,.50,.83,[1.08,1.03,.92,.78],.9),g(.66,.29,.95,[1.12,1.01,.89,.76],.78)],
  scaredMew:[g(.04,.22,.96,[.87,1.16,1.03,.86],.62),g(.40,.20,1.02,[.9,1.17,1.02,.87],.55),g(.73,.22,.92,[.96,1.09,.95,.79],.44)],
  excitedChatter:[g(0,.16,.94,[.9,1.17,1.12,.97],.68),g(.22,.18,1.02,[.92,1.2,1.13,.94],.84),g(.47,.19,1.09,[.94,1.2,1.11,.92],.95),g(.73,.23,1.12,[.97,1.21,1.1,.84],.88)],
  shyMurmur:[g(.13,.30,.87,[.92,1.04,.97,.82],.48),g(.61,.30,.81,[.96,1.01,.91,.76],.39)],
  attentionCall:[g(0,.22,.96,[.86,1.15,1.12,.96],.82),g(.38,.25,1.04,[.92,1.19,1.12,.95],.9),g(.76,.19,1.08,[.97,1.15,1.05,.86],.7)],
};
export function gentleGestures(source:GentleSource,sound:SoundId,voice?:VoiceId):readonly Gesture[]{
  if(voice==='noriExpressive')return expressivePluckPhrases[sound];
  if(phrases[source][sound])return phrases[source][sound]!;
  // Retain each emotion's established rhythm while giving the new identities
  // distinct, restrained contours. Special happy/curious/rest/love phrasing above.
  const color={pluck:.97,duet:1.02,cuddle:.91,firefly:1.07,woodCrystal:.99}[source];
  return soundPresets[sound].gestures.map(gesture=>({...gesture,ratio:gesture.ratio*color,level:gesture.level*(source==='cuddle'?.86:.94)}));
}

/** Four new sources: a fractional-delay string, paired coos, a softly driven
 * self-oscillating reed and a swarm of smooth overlapping tonal grains.
 * The M/N hybrid reuses the actual legacy kernels in CreatureSynthesizer.
 */
export function gentleExcitation(source:Exclude<GentleSource,'woodCrystal'>,patch:SoundPatch,gesture:Gesture,seconds:number,rate:number,index=0):Float32Array{
  const p=patch.parameters,out=new Float32Array(Math.ceil(seconds*rate));
  const random=seededRandom((patch.seed^Math.imul(patch.variation+1,65537)^Math.imul(index+1,8191))>>>0);
  const sleepy=patch.sound==='sleepyCoo',angry=patch.sound==='angryGrowl'||patch.sound==='grumpyPuff',excited=patch.sound==='excitedChatter',scared=patch.sound==='scaredMew';
  const expressive=patch.voice==='noriExpressive',sad=patch.sound==='sadWhimper',shy=patch.sound==='shyMurmur';
  const vulnerable=expressive&&(sad||scared||shy),upbeat=expressive&&(patch.sound==='happyChirp'||excited||patch.sound==='attentionCall');
  const line=new Float32Array(Math.ceil(rate/70)+4);
  for(let i=0;i<line.length;i++)line[i]=(random()*2-1)*.28;
  for(let pass=0;pass<5;pass++)for(let i=0;i<line.length;i++)line[i]=.5*(line[i]+line[(i+1)%line.length]);
  const grains=Array.from({length:6},()=>({age:10,phase:0,ratio:1,length:.1,direction:1,strength:0}));
  let phase=0,replyPhase=0,subPhase=0,noise=0,drift=0,write=0,stringLow=0,stringOutput=0,nextPluck=0,pluckAge=10,nextGrain=0,grainIndex=0,reed=.08,reedVelocity=0;
  for(let i=0;i<out.length;i++){
    const t=i/rate,u=i/Math.max(1,out.length-1),white=random()*2-1;
    noise+=.1*(white-noise);drift+=(1-Math.exp(-2*Math.PI*13/rate))*(white-drift);
    const emotionTremble=vulnerable?Math.sin(Math.PI*u)*(sad?18:shy?9:16)*Math.sin(2*Math.PI*(sad?3.4:5.7)*t+.6*Math.sin(2*Math.PI*1.3*t)):0;
    const vibrato=p.vibratoDepth*Math.sin(2*Math.PI*p.vibratoRate*t)+(scared?30*Math.sin(2*Math.PI*7.6*t):0)+(patch.sound==='dizzyWobble'?95*Math.sin(2*Math.PI*2.7*t):0)+emotionTremble;
    const frequency=clamp(p.pitch*gesture.ratio*interpolatePitch(gesture.curve,u)*2**(p.pitchSweep*(u-.2)/12+vibrato/1200),90,1100);
    phase=(phase+frequency/rate)%1;subPhase=(subPhase+frequency*.5/rate)%1;
    if(source==='pluck'){
      if(t>=nextPluck){pluckAge=0;const interval=expressive?(sad?.62:shy?.49:scared?.40:sleepy?.50:upbeat?.21:angry?.24:.30):(sleepy?.46:excited?.16:.27);nextPluck=t+interval+random()*.045;}
      const delay=rate/frequency,read=(write-delay+line.length*2)%line.length,base=Math.floor(read),fraction=read-base;
      const tap=line[base]*(1-fraction)+line[(base+1)%line.length]*fraction;
      stringLow+=(.38+p.richness*.35)*(tap-stringLow);
      const pluckWidth=vulnerable?.04:.025,pluckStrength=vulnerable?.63:upbeat?1.12:1;
      const excitation=pluckAge<pluckWidth?Math.sin(Math.PI*pluckAge/pluckWidth)**2*(noise*.8+white*p.noise)*.28*pluckStrength:0;
      line[write]=Math.tanh((stringLow*(.985+p.softness*.012)+excitation)*1.02)/1.02;
      write=(write+1)%line.length;pluckAge+=1/rate;
      stringOutput+=(1-Math.exp(-2*Math.PI*(500+p.brightness*800)/rate))*(tap-stringOutput);
      const fragile=vulnerable?.85+.15*Math.sin(2*Math.PI*(sad?2.6:4.1)*t+u):1;
      out[i]=(1.25*Math.tanh(stringOutput*6)+.12*Math.sin(2*Math.PI*phase)*(sleepy?.75:1))*fragile;
    }else if(source==='duet'){
      const exchange=.5-.5*Math.cos(2*Math.PI*(sleepy?1.1:excited?3.8:angry?3.2:2.1)*t);
      replyPhase=(replyPhase+frequency*(1.24+.035*Math.sin(2*Math.PI*2.4*t))/rate)%1;
      const first=Math.sin(2*Math.PI*phase)+p.richness*.23*Math.sin(6*Math.PI*phase);
      const reply=Math.sin(2*Math.PI*replyPhase)+p.richness*.13*Math.sin(4*Math.PI*replyPhase);
      out[i]=.52*first*(.28+.72*(1-exchange))+.42*reply*(.2+.8*exchange)+noise*p.noise*.8;
    }else if(source==='cuddle'){
      // A lightly nonlinear reed has a soft, breathing onset and its own rounded
      // waveform. Bounded feedback keeps arbitrary valid controls well behaved.
      const breath=.78+.22*Math.sin(2*Math.PI*(sleepy?1.3:angry?5.8:3.2)*t);
      const omega=2*Math.PI*frequency*(1+drift*.012);
      reedVelocity+=(omega*(.10+p.richness*.12)*(1-reed*reed)*reedVelocity-omega*omega*reed+noise*p.noise*omega*80)/rate;
      reed=clamp(reed+reedVelocity/rate,-3,3);
      out[i]=.51*Math.tanh(reed*.58)*breath+.07*Math.sin(2*Math.PI*subPhase)+noise*p.noise*.7;
    }else{
      // A bounded grain bank with zero-ended Hann windows. Grain slots are not
      // reused until every prior tail has finished; no phase-reset clicks.
      if(t>=nextGrain){const grain=grains[grainIndex++%grains.length];grain.age=0;grain.phase=random();grain.ratio=.83+random()*.38;grain.length=.07+p.softness*.035;grain.direction=grainIndex%2?1:-1;grain.strength=.7+random()*.3;nextGrain=t+(sleepy?.046:excited?.025:.033)+random()*.008;}
      let swarm=0;
      for(const grain of grains){if(grain.age<grain.length){const progress=grain.age/grain.length,envelope=Math.sin(Math.PI*progress)**2;const chirp=2**(grain.direction*(progress-.5)*1.8/12);grain.phase=(grain.phase+frequency*grain.ratio*chirp/rate)%1;swarm+=envelope*grain.strength*(Math.sin(2*Math.PI*grain.phase)+p.richness*.16*Math.sin(6*Math.PI*grain.phase));}grain.age+=1/rate;}
      out[i]=.58*Math.tanh(swarm*.72)+noise*p.noise*.9;
    }
  }
  return out;
}
