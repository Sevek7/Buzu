export const felineVoiceIds=['kittenMew','cozyPurr','catTrill'] as const;
export const coreCreatureVoiceIds=['spryPip','mellowMochi','airyLuma'] as const;
export const additionalCreatureVoiceIds=['woodBongo','crystalPrism','cloudPuff'] as const;
export const wildCreatureVoiceIds=['mumbleImp','elasticWob','gloopCritter'] as const;
export const gentleCreatureVoiceIds=['noriPluck','tutuDuet','mimiCuddle','flickFirefly','woodCrystalBloom','noriExpressive'] as const;
export const cartoonVoiceIds=['skippyFalsetto','doodleToon'] as const;
export const woodVariationVoiceIds=['woodBongoBounce'] as const;
export const creatureVoiceIds=[...coreCreatureVoiceIds,...additionalCreatureVoiceIds,...wildCreatureVoiceIds,...gentleCreatureVoiceIds,...cartoonVoiceIds,...woodVariationVoiceIds] as const;
export const voiceIds=['softMagical','playfulDigital','tinyFantasy','bubbleBuddy','velvetWisp','jellySprite',...felineVoiceIds,...creatureVoiceIds] as const;
export type VoiceId=typeof voiceIds[number];
export const originalSoundIds=['happyChirp','curiousHmm','sleepyCoo','loveChime','sadWhimper','grumpyPuff','surprisedPip','dizzyWobble'] as const;
export const expressionSoundIds=['angryGrowl','scaredMew','excitedChatter','shyMurmur','attentionCall'] as const;
export const soundIds=[...originalSoundIds,...expressionSoundIds] as const;
export type SoundId=typeof soundIds[number];
export const soundEffectIds=['none','purr','velvet','double','magic'] as const;
export type SoundEffectId=typeof soundEffectIds[number];
export interface SoundParameters {
  pitch:number;pitchSweep:number;brightness:number;softness:number;duration:number;attack:number;release:number;
  vibratoDepth:number;vibratoRate:number;richness:number;noise:number;gain:number;
}
export interface SoundPatch {version:1;name:string;voice:VoiceId;sound:SoundId;seed:number;variation:number;parameters:SoundParameters;effect?:SoundEffectId}
export const parameterSpecs=[
  {key:'pitch',label:'Pitch',min:160,max:720,step:1,unit:'Hz'},
  {key:'pitchSweep',label:'Pitch sweep',min:-8,max:8,step:.1,unit:'st'},
  {key:'brightness',label:'Brightness',min:0,max:1,step:.01,unit:'%'},
  {key:'softness',label:'Softness',min:0,max:1,step:.01,unit:'%'},
  {key:'duration',label:'Duration',min:.2,max:2,step:.01,unit:'ms'},
  {key:'attack',label:'Attack',min:.012,max:.25,step:.001,unit:'ms'},
  {key:'release',label:'Release',min:.04,max:.6,step:.005,unit:'ms'},
  {key:'vibratoDepth',label:'Vibrato depth',min:0,max:45,step:1,unit:'ct'},
  {key:'vibratoRate',label:'Vibrato speed',min:1,max:9,step:.1,unit:'Hz'},
  {key:'richness',label:'Harmonic richness',min:0,max:1,step:.01,unit:'%'},
  {key:'noise',label:'Noise texture',min:0,max:.18,step:.002,unit:'%'},
  {key:'gain',label:'Output gain',min:0,max:.8,step:.01,unit:'%'},
] as const satisfies readonly {key:keyof SoundParameters;label:string;min:number;max:number;step:number;unit:string}[];
export const clamp=(n:number,a:number,b:number)=>Math.max(a,Math.min(b,n));
export function validateParameters(input:unknown):SoundParameters{
  if(!input||typeof input!=='object'||Array.isArray(input))throw Error('The preset needs a parameter object.');
  const obj=input as Record<string,unknown>,out={} as SoundParameters;
  if(Object.keys(obj).length!==parameterSpecs.length)throw Error('The preset must contain all 12 supported parameters.');
  for(const spec of parameterSpecs){const value=obj[spec.key];if(typeof value!=='number'||!Number.isFinite(value)||value<spec.min||value>spec.max)throw Error(`Invalid ${spec.label}: expected ${spec.min}–${spec.max}.`);out[spec.key]=value;}
  return out;
}
export function validatePatch(input:unknown):SoundPatch{
  if(!input||typeof input!=='object'||Array.isArray(input))throw Error('Choose a Buzu preset JSON file.');
  const p=input as Record<string,unknown>;
  const required=['version','name','voice','sound','seed','variation','parameters'],allowed=[...required,'effect'];
  if(Object.keys(p).some(k=>!allowed.includes(k))||required.some(k=>!Object.prototype.hasOwnProperty.call(p,k))||p.version!==1)throw Error('Unsupported preset format or version.');
  if(Object.prototype.hasOwnProperty.call(p,'effect')&&!(soundEffectIds as readonly unknown[]).includes(p.effect))throw Error('Unknown sound effect.');
  if(!(voiceIds as readonly unknown[]).includes(p.voice)||!(soundIds as readonly unknown[]).includes(p.sound))throw Error('Unknown voice or sound type.');
  if(typeof p.name!=='string'||!p.name.trim()||p.name.length>64)throw Error('Preset names must contain 1–64 characters.');
  if(typeof p.seed!=='number'||!Number.isInteger(p.seed)||p.seed<0||p.seed>0xffffffff)throw Error('Seed must be an integer from 0 to 4294967295.');
  if(typeof p.variation!=='number'||!Number.isInteger(p.variation)||p.variation<0||p.variation>9999)throw Error('Variation must be an integer from 0 to 9999.');
  return {version:1,name:p.name.trim(),voice:p.voice as VoiceId,sound:p.sound as SoundId,seed:p.seed,variation:p.variation,parameters:validateParameters(p.parameters),...(p.effect!==undefined?{effect:p.effect as SoundEffectId}:{})};
}
