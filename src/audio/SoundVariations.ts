import {clamp,parameterSpecs,type SoundId,type SoundPatch,type VoiceId} from './AudioTypes';
import {soundPresets,voiceIdentities} from './SoundPresets';
export function seededRandom(seed:number):()=>number{let value=seed>>>0;return ()=>{value=(value+0x6d2b79f5)>>>0;let n=Math.imul(value^(value>>>15),1|value);n^=n+Math.imul(n^(n>>>7),61|n);return ((n^(n>>>14))>>>0)/4294967296;};}
export const variationLabels=['Gentle','Bouncy','Dreamy'] as const;
export function createSoundPatch(sound:SoundId='happyChirp',voice:VoiceId='softMagical',seed=2026,variation=0):SoundPatch{
  const identity=voiceIdentities[voice],definition=soundPresets[sound],style=variation%3;
  const random=seededRandom((seed^Math.imul(variation+1,2654435761))>>>0),jitter=()=>random()*2-1;
  const parameters={...identity.parameters,duration:definition.duration*(identity.creature?.tempo??1)};
  // Emotion changes the acting without replacing a creature's entire timbre.
  const emotional:Partial<typeof parameters>=definition.parameters??{};
  for(const spec of parameterSpecs){const value=emotional[spec.key];if(value!==undefined)parameters[spec.key]=identity.creature?parameters[spec.key]*.70+value*.30:value;}
  // An optional voice-specific performance is applied before the existing seeded
  // take variations. Other identities retain their exact parameter generation.
  Object.assign(parameters,identity.acting?.[sound]);
  parameters.pitch*=definition.pitch*(style===1?1.075:style===2?.94:1)*(1+jitter()*.018);
  parameters.duration*=(style===1?.86:style===2?1.16:1)*(1+jitter()*.025);
  parameters.pitchSweep+=(style===1?.9:style===2?-.65:0)+jitter()*.18;
  parameters.vibratoDepth*=style===1?.75:style===2?1.2:1;parameters.vibratoRate*=1+jitter()*.06;
  parameters.brightness+=(style===1?.08:style===2?-.07:0)+jitter()*.015;
  parameters.attack*=style===1?.8:style===2?1.25:1;parameters.release*=style===1?.82:style===2?1.2:1;
  parameters.richness+=(style===1?.07:style===2?-.04:0)+jitter()*.015;
  for(const spec of parameterSpecs)parameters[spec.key]=clamp(parameters[spec.key],spec.min,spec.max);
  return {version:1,name:`${definition.label} · ${identity.letter} · ${variationLabels[style]}`,voice,sound,seed:seed>>>0,variation,parameters};
}
