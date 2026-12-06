import {clamp,type SoundId,type SoundPatch} from './AudioTypes';
import {type Gesture,type FelineProfile,voiceIdentities,soundPresets} from './SoundPresets';
import {seededRandom} from './SoundVariations';
import {amplitudeCurve,interpolatePitch,LEAD} from './AudioEnvelope';

// Nonverbal source/filter gestures. No speech, samples, phoneme bank or FM carrier.
// Unlike the melodic candidates, calls bend continuously around one natural register.
export const felineGestures:Record<SoundId,readonly Gesture[]>={
  happyChirp:[{start:0,length:.24,ratio:1,level:.65,curve:[.88,1.15,1.04,.94]},{start:.30,length:.66,ratio:1.02,level:1,curve:[.91,1.12,.97,.76]}],
  curiousHmm:[{start:0,length:.96,ratio:1,level:.9,curve:[.80,.94,1.16,1.04]}],
  sleepyCoo:[{start:0,length:.96,ratio:.82,level:.76,curve:[1,.97,.88,.77]}],
  loveChime:[{start:0,length:.96,ratio:.95,level:.88,curve:[.90,1.04,.99,.84]}],
  sadWhimper:[{start:0,length:.96,ratio:.87,level:.7,curve:[1.03,1,.85,.71]}],
  grumpyPuff:[{start:0,length:.96,ratio:.72,level:.85,curve:[1,.91,.96,.83]}],
  surprisedPip:[{start:0,length:.95,ratio:1.08,level:.9,curve:[.86,1.27,1.11,.88]}],
  dizzyWobble:[{start:0,length:.96,ratio:.95,level:.85,curve:[1,.91,1.04,.86]}],
  angryGrowl:soundPresets.angryGrowl.gestures,
  scaredMew:soundPresets.scaredMew.gestures,
  excitedChatter:soundPresets.excitedChatter.gestures,
  shyMurmur:soundPresets.shyMurmur.gestures,
  attentionCall:soundPresets.attentionCall.gestures,
};

const mrrMewGestures:Record<SoundId,readonly Gesture[]>={
  ...felineGestures,
  happyChirp:[{start:0,length:.96,ratio:1,level:1,curve:[.84,1.16,1.03,.76]}],
};
const personalityCalls:Record<'spry'|'mellow'|'airy',Partial<Record<SoundId,readonly Gesture[]>>>={
  spry:{happyChirp:[{start:0,length:.18,ratio:1,level:.7,curve:[.85,1.13,1.01,.91]},{start:.27,length:.20,ratio:.98,level:.90,curve:[.9,1.17,1.03,.9]},{start:.57,length:.39,ratio:1.04,level:.85,curve:[.9,1.14,1.03,.84]}],curiousHmm:[{start:0,length:.23,ratio:1,level:.65,curve:[.9,1.1,1.05,.96]},{start:.39,length:.57,ratio:1.02,level:.9,curve:[.86,.98,1.13,1.06]}]},
  mellow:{happyChirp:[{start:0,length:.96,ratio:.97,level:.95,curve:[.9,1.02,1,.87]}],curiousHmm:[{start:0,length:.96,ratio:1,level:.9,curve:[.87,.94,1.05,.99]}]},
  airy:{happyChirp:[{start:.03,length:.93,ratio:1,level:.94,curve:[.93,1.08,1.04,.93]}],curiousHmm:[{start:.06,length:.90,ratio:1,level:.85,curve:[.85,.95,1.11,1.02]}]},
};
export function gesturesForFeline(patch:SoundPatch):readonly Gesture[]{const identity=voiceIdentities[patch.voice],profile=identity.feline??identity.creature;return (profile?.personality?personalityCalls[profile.personality][patch.sound]:undefined)??(profile?.articulation?mrrMewGestures[patch.sound]:felineGestures[patch.sound]);}
const smooth=(a:number,b:number,u:number)=>{const t=clamp((u-a)/(b-a),0,1);return t*t*(3-2*t);};
/** One asymmetrical mouth gesture: short closed onset, open body, then a gentle close. */
export const felineMouthOpening=(u:number)=>smooth(.04,.24,u)*(1-smooth(.57,.98,u));
function mouthOpening(u:number,profile:FelineProfile):number{
  if(profile.personality==='spry')return smooth(.025,.15,u)*(1-smooth(.40,.94,u));
  if(profile.personality==='mellow')return smooth(.02,.40,u)*(1-smooth(.64,1,u));
  if(profile.personality==='airy')return smooth(.02,.43,u)*(1-smooth(.55,.99,u));
  return felineMouthOpening(u);
}

/** Deterministic, gently irregular glottal-flow excitation for a small feline creature.
 * Smooth open/closed pulses provide harmonics; a resonant moving filter supplies
 * the open-to-closed call. Low-rate jitter avoids a perfectly periodic synth tone.
 * The pulse and air amplitudes are bounded before the existing output protector.
 */
export function felineExcitation(patch:SoundPatch,gesture:Gesture,seconds:number,sampleRate:number,index=0):Float32Array{
  const profile=voiceIdentities[patch.voice].feline??voiceIdentities[patch.voice].creature;
  if(!profile)throw Error('A feline identity is required.');
  const p=patch.parameters,expression=soundPresets[patch.sound].feline,roughness=profile.roughness*(expression?.roughness??1),data=new Float32Array(Math.ceil(seconds*sampleRate));
  const random=seededRandom((patch.seed^Math.imul(patch.variation+1,65537)^Math.imul(index+1,8191))>>>0);
  const purring=profile.kind==='purr'||patch.sound==='sleepyCoo'||patch.sound==='loveChime';
  const roll=Math.min(.85,(purring?Math.max(.48,profile.purr):profile.purr)+(expression?.roll??0)),articulated=profile.articulation==='mrr-mew';
  const growl=patch.sound==='grumpyPuff'?1.6:1;
  const driftAlpha=1-Math.exp(-2*Math.PI*28/sampleRate);
  let phase=articulated?0:random(),drift=0,air=0,cyclePitch=1,cycleGain=1,previousFlow=0;
  for(let i=0;i<data.length;i++){
    const t=i/sampleRate,u=i/Math.max(1,data.length-1);
    drift+=driftAlpha*((random()*2-1)-drift);
    air+=.21*((random()*2-1)-air);
    const trill=profile.kind==='trill'?Math.sin(2*Math.PI*(profile.trillRate??8.2)*t)*(.3+.7*Math.sin(Math.PI*u))*38:0;
    const dizzy=patch.sound==='dizzyWobble'?Math.sin(2*Math.PI*2.8*t)*70:0;
    const tremble=Math.sin(2*Math.PI*(expression?.trembleRate??1)*t+drift)*(expression?.trembleCents??0)*Math.sin(Math.PI*u);
    const cents=drift*roughness*180+trill+dizzy+tremble+p.vibratoDepth*Math.sin(2*Math.PI*p.vibratoRate*t+drift);
    const pitch=clamp(p.pitch*gesture.ratio*interpolatePitch(gesture.curve,u)*cyclePitch*2**((p.pitchSweep*(u-.2)/12)+cents/1200),95,1100);
    phase+=pitch/sampleRate;
    if(phase>=1){phase-=1;if(articulated){cyclePitch=1+(random()*2-1)*.009*(expression?.roughness??1);cycleGain=1+(random()*2-1)*.035;}}
    const open=.70-p.richness*.30;
    let pulse=phase<open?.5-.5*Math.cos(2*Math.PI*phase/open):0,excitation=(pulse-open*.5)*1.65;
    if(articulated){
      // Slow opening / faster closure creates a warm, harmonic call rather than
      // a pure sine tone. The differentiated flow has no sustained DC offset.
      const rise=.55-p.richness*.06,close=.18-p.richness*.045;
      pulse=phase<rise?.5-.5*Math.cos(Math.PI*phase/rise):phase<rise+close?.5+.5*Math.cos(Math.PI*(phase-rise)/close):0;
      const derivative=(pulse-previousFlow)*sampleRate/pitch;previousFlow=pulse;
      excitation=(derivative*.10+(pulse-(rise+close)*.5)*.24)*cycleGain;
    }
    const throat=.5+.5*Math.sin(2*Math.PI*(profile.purrRate??(23+profile.roughness*3))*t+drift*2);
    const rollDepth=articulated?Math.min(.8,roll+.32*(1-mouthOpening(u,profile))):roll;
    const rollGain=1-rollDepth*(.5-.5*Math.cos(2*Math.PI*((profile.purrRate??24)+drift*4)*t));
    const breath=p.noise*air*(.5+throat*.5)*growl*(profile.breathScale??1);
    const irregular=1+roughness*drift*.65;
    data[i]=(excitation*rollGain*irregular+breath)*.86;
  }
  return data;
}

export function buildFelineGraph(ctx:BaseAudioContext,patch:SoundPatch,output:GainNode):void{
  const p=patch.parameters,identity=voiceIdentities[patch.voice],profile=(identity.feline??identity.creature)!,expression=soundPresets[patch.sound].feline;
  const rate=ctx.sampleRate;
  for(const [index,gesture] of gesturesForFeline(patch).entries()){
    const start=LEAD+gesture.start*p.duration,length=gesture.length*p.duration,end=start+length;
    const source=ctx.createBufferSource(),samples=felineExcitation(patch,gesture,length,rate,index);
    const buffer=ctx.createBuffer(1,samples.length,rate);buffer.getChannelData(0).set(samples);source.buffer=buffer;
    const envelope=ctx.createGain(),body=ctx.createGain(),mouth=ctx.createGain(),edge=ctx.createGain();
    const low=ctx.createBiquadFilter(),opening=ctx.createBiquadFilter(),upper=ctx.createBiquadFilter();
    const shape=amplitudeCurve(length,p.attack,p.release,p.softness);
    for(let i=0;i<shape.length;i++)shape[i]*=gesture.level*(.94+.06*Math.sin(Math.PI*i/(shape.length-1)));
    envelope.gain.setValueCurveAtTime(shape,start,length);
    const articulated=profile.articulation==='mrr-mew';
    low.type='lowpass';low.Q.value=.5;low.frequency.value=650+p.brightness*1800;body.gain.value=profile.bodyGain??(articulated?.30:.60);
    opening.type='bandpass';opening.Q.value=articulated?2.1:1.8;mouth.gain.value=profile.mouthGain??(articulated?.95:.78);
    upper.type='bandpass';upper.Q.value=1.4;edge.gain.value=articulated?.26+p.richness*.12:.12+p.richness*.17;
    const mouthCurve=new Float32Array(128),upperCurve=new Float32Array(128),mouthGain=new Float32Array(128);
    const closed=profile.kind==='purr'?.38:profile.kind==='trill'?.65:1;
    for(let i=0;i<128;i++){
      const u=i/127,open=(articulated?mouthOpening(u,profile):Math.sin(Math.PI*u)**.8)*(expression?.mouthScale??1)*(profile.mouthScale??1);
      mouthCurve[i]=(600+(articulated?520+p.brightness*650:330+p.brightness*560)*open*closed)*profile.tract;
      upperCurve[i]=(articulated?2300-1000*smooth(.38,1,u):1450+550*open*closed)*profile.tract;
      mouthGain[i]=(.34+.61*open)*((profile.mouthGain??.95)/.95);
    }
    opening.frequency.setValueCurveAtTime(mouthCurve,start,length);upper.frequency.setValueCurveAtTime(upperCurve,start,length);
    if(articulated)mouth.gain.setValueCurveAtTime(mouthGain,start,length);
    source.connect(low);low.connect(body);body.connect(envelope);
    source.connect(opening);opening.connect(mouth);mouth.connect(envelope);
    source.connect(upper);upper.connect(edge);edge.connect(envelope);
    envelope.connect(output);source.start(start);source.stop(end+.008);
  }
}
