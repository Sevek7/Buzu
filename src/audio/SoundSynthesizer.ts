import {clamp,validatePatch,type SoundPatch} from './AudioTypes';
import {soundPresets,voiceIdentities} from './SoundPresets';
import {seededRandom} from './SoundVariations';
import {amplitudeCurve,interpolatePitch,LEAD,SAMPLE_RATE,soundDuration} from './AudioEnvelope';
import {buildFelineGraph} from './FelineSynthesizer';
import {renderSoundEffect} from './SoundEffects';
import {buildCreatureGraph} from './CreatureSynthesizer';
export interface AudioStats {peak:number;rms:number;duration:number;attenuation:number}
export function inspectAudio(buffer:AudioBuffer):AudioStats{
  let peak=0,sum=0;
  for(let c=0;c<buffer.numberOfChannels;c++){const data=buffer.getChannelData(c);for(const value of data){if(!Number.isFinite(value))throw Error('The renderer produced invalid audio.');peak=Math.max(peak,Math.abs(value));sum+=value*value;}}
  return {peak,rms:Math.sqrt(sum/(buffer.length*buffer.numberOfChannels)),duration:buffer.duration,attenuation:1};
}
/** Attenuate only unexpected over-ceiling renders. Never boost or normalize quiet presets. */
export function protectAudio(buffer:AudioBuffer):AudioStats{
  const stats=inspectAudio(buffer);if(stats.peak>.72){const scale=.72/stats.peak;for(let c=0;c<buffer.numberOfChannels;c++){const data=buffer.getChannelData(c);for(let i=0;i<data.length;i++)data[i]*=scale;}return {...inspectAudio(buffer),attenuation:scale};}return stats;
}
export function buildSoundGraph(ctx:BaseAudioContext,patch:SoundPatch):void{
  const p=validatePatch(patch).parameters,identity=voiceIdentities[patch.voice],definition=soundPresets[patch.sound];
  const output=ctx.createGain();output.gain.value=p.gain*.31;output.connect(ctx.destination);
  if(identity.creature){buildCreatureGraph(ctx,patch,output);return;}
  if(identity.feline){buildFelineGraph(ctx,patch,output);return;}
  const delay=ctx.createDelay(.15),wet=ctx.createGain(),echoFilter=ctx.createBiquadFilter();delay.delayTime.value=.075;wet.gain.value=.07;echoFilter.type='lowpass';echoFilter.frequency.value=1700;output.connect(delay);delay.connect(echoFilter);echoFilter.connect(wet);wet.connect(ctx.destination);
  const random=seededRandom((patch.seed^Math.imul(patch.variation+1,131071))>>>0);
  const noise=ctx.createBuffer(1,Math.ceil(p.duration*SAMPLE_RATE),SAMPLE_RATE),noiseData=noise.getChannelData(0);
  for(let i=0;i<noiseData.length;i++)noiseData[i]=random()*2-1;
  for(const [index,gesture] of definition.gestures.entries()){
    const start=LEAD+gesture.start*p.duration,length=gesture.length*p.duration,end=start+length;
    const env=ctx.createGain(),filter=ctx.createBiquadFilter(),pan=ctx.createStereoPanner();
    const envelope=amplitudeCurve(length,p.attack,p.release,p.softness);
    // Rounded amplitude pulses add articulation without hard gates or extra live nodes.
    if(identity.flutter)for(let i=0;i<envelope.length;i++){
      const phase=i/(envelope.length-1)*length*identity.flutter.rate*2*Math.PI;
      envelope[i]*=1-identity.flutter.depth*(.5-.5*Math.cos(phase));
    }
    env.gain.setValueCurveAtTime(envelope,start,length);
    filter.type='lowpass';filter.Q.value=identity.resonance*(1.15-p.softness*.35);
    filter.frequency.setValueAtTime(700+p.brightness*3300,start);filter.frequency.exponentialRampToValueAtTime(600+p.brightness*2200,end);
    pan.pan.value=definition.gestures.length>1?(index%2?.09:-.09):0;env.connect(filter);filter.connect(pan);pan.connect(output);
    const frequencies=new Float32Array(128),fmFrequencies=new Float32Array(128),subFrequencies=new Float32Array(128);
    for(let i=0;i<frequencies.length;i++){
      const t=i/(frequencies.length-1),sweep=2**(p.pitchSweep*(t-.25)/12),ripple=identity.ripple?Math.sin(t*Math.PI*2*identity.ripple.cycles)*Math.sin(t*Math.PI)*identity.ripple.cents:0,wobble=Math.sin(t*Math.PI*6)*(definition.wobble??0)+ripple;
      const frequency=clamp(p.pitch*gesture.ratio*interpolatePitch(gesture.curve,t)*sweep*2**(wobble/1200),95,1450);
      frequencies[i]=frequency;fmFrequencies[i]=frequency*identity.fmRatio;subFrequencies[i]=frequency*.5;
    }
    const body=ctx.createOscillator(),triangle=ctx.createOscillator(),sub=ctx.createOscillator(),fm=ctx.createOscillator(),vibrato=ctx.createOscillator();
    body.type='sine';triangle.type='triangle';sub.type='sine';fm.type='sine';vibrato.type='sine';
    body.frequency.setValueCurveAtTime(frequencies,start,length);triangle.frequency.setValueCurveAtTime(frequencies,start,length);sub.frequency.setValueCurveAtTime(subFrequencies,start,length);fm.frequency.setValueCurveAtTime(fmFrequencies,start,length);
    triangle.detune.value=-5-p.richness*5;vibrato.frequency.value=p.vibratoRate;
    const fmGain=ctx.createGain(),vibGain=ctx.createGain(),bodyGain=ctx.createGain(),triangleGain=ctx.createGain(),subGain=ctx.createGain();
    fmGain.gain.value=p.pitch*identity.fmDepth*(.25+.75*p.richness);vibGain.gain.value=p.vibratoDepth;
    fm.connect(fmGain);fmGain.connect(body.frequency);vibrato.connect(vibGain);vibGain.connect(body.detune);vibGain.connect(triangle.detune);
    const tri=identity.triangle*(.4+.6*p.richness),low=identity.sub,normal=1+tri+low;
    bodyGain.gain.value=gesture.level/normal;triangleGain.gain.value=gesture.level*tri/normal;subGain.gain.value=gesture.level*low/normal;
    body.connect(bodyGain);bodyGain.connect(env);triangle.connect(triangleGain);triangleGain.connect(env);sub.connect(subGain);subGain.connect(env);
    const air=ctx.createBufferSource(),airFilter=ctx.createBiquadFilter(),airGain=ctx.createGain();air.buffer=noise;airFilter.type='bandpass';airFilter.frequency.value=900+p.brightness*1200;airFilter.Q.value=.55;airGain.gain.value=p.noise*(definition.air??1)*.65;air.connect(airFilter);airFilter.connect(airGain);airGain.connect(env);
    for(const oscillator of [body,triangle,sub,fm,vibrato]){oscillator.start(start);oscillator.stop(end+.008);}air.start(start,0,length);air.stop(end+.008);
  }
}
export type OfflineFactory=(channels:number,length:number,rate:number)=>OfflineAudioContext;
export async function renderSound(patch:SoundPatch,factory:OfflineFactory=(channels,length,rate)=>new OfflineAudioContext(channels,length,rate)):Promise<AudioBuffer>{
  const valid=validatePatch(patch),ctx=factory(2,Math.ceil(soundDuration(valid.parameters.duration)*SAMPLE_RATE),SAMPLE_RATE);
  buildSoundGraph(ctx,valid);const dry=await ctx.startRendering(),buffer=await renderSoundEffect(dry,valid.effect??'none',factory);protectAudio(buffer);return buffer;
}
