import {soundEffectIds,type SoundEffectId} from './AudioTypes';

export const soundEffects:Record<SoundEffectId,{label:string;description:string}>={
  none:{label:'الأصلي',description:'نونوة صافية للمقارنة'},
  purr:{label:'خرخرة دافية',description:'ذبذبة حلق أوضح ودفء خفيف'},
  velvet:{label:'مخملي مكتوم',description:'حواف أهدى وطبقة ناعمة'},
  double:{label:'طبقة مزدوجة',description:'نسختان خفيفتان حوالين الصوت'},
  magic:{label:'لمسة سحرية',description:'لمعة رقيقة وصدى قصير جدًا'},
};
export const EFFECT_TAIL=.18;
export type EffectOfflineFactory=(channels:number,length:number,rate:number)=>OfflineAudioContext;

/** Fixed, restrained treatments of the SAME rendered call. No rerolling or feedback.
 * Baking effects offline keeps preview, cached replay and WAV export identical.
 */
export function buildEffectGraph(ctx:BaseAudioContext,buffer:AudioBuffer,effect:SoundEffectId):void{
  const end=buffer.duration+EFFECT_TAIL-.005;
  const source=(offset=0,cents=0,level=1,pan=0,cutoff=0):GainNode=>{
    const node=ctx.createBufferSource(),gain=ctx.createGain();node.buffer=buffer;node.detune.value=cents;gain.gain.value=level;
    if(cutoff){const filter=ctx.createBiquadFilter();filter.type='lowpass';filter.frequency.value=cutoff;filter.Q.value=.5;node.connect(filter);filter.connect(gain);}else node.connect(gain);
    let output:AudioNode=gain;
    if(pan){const panner=ctx.createStereoPanner();panner.pan.value=pan;gain.connect(panner);output=panner;}
    output.connect(ctx.destination);node.start(offset);node.stop(Math.min(end,offset+buffer.duration*2**(-cents/1200)+.008));return gain;
  };
  if(effect==='none'){source();return;}
  if(effect==='purr'){
    const gain=source(0,0,1,0,2100),curve=new Float32Array(2048);
    for(let i=0;i<curve.length;i++){
      const t=i/(curve.length-1)*buffer.duration;
      curve[i]=.78+.22*(.5+.5*Math.cos(2*Math.PI*23.5*t+.28*Math.sin(2*Math.PI*2.1*t)));
    }
    gain.gain.setValueCurveAtTime(curve,0,buffer.duration);return;
  }
  if(effect==='velvet'){source(0,0,.96,0,1150);return;}
  if(effect==='double'){
    source(0,0,.76);source(.017,9,.12,-.2,2100);source(.031,-11,.12,.2,2100);return;
  }
  // A very quiet octave of the creature itself, not an added bell or alarm.
  source(0,0,.86);source(.025,1200,.08,-.12,2300);source(.095,0,.06,.12,1700);
}

export async function renderSoundEffect(buffer:AudioBuffer,effect:SoundEffectId,factory:EffectOfflineFactory=(channels,length,rate)=>new OfflineAudioContext(channels,length,rate)):Promise<AudioBuffer>{
  if(!(soundEffectIds as readonly string[]).includes(effect))throw Error('Unknown sound effect.');
  if(effect==='none')return buffer;
  const ctx=factory(buffer.numberOfChannels,Math.ceil((buffer.duration+EFFECT_TAIL)*buffer.sampleRate),buffer.sampleRate);
  buildEffectGraph(ctx,buffer,effect);return ctx.startRendering();
}
