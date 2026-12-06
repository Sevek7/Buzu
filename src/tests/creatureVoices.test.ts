import {describe,expect,it} from 'vitest';
import {creatureVoiceIds,coreCreatureVoiceIds,additionalCreatureVoiceIds,wildCreatureVoiceIds,soundIds,validatePatch} from '../audio/AudioTypes';
import {creatureExcitation,creatureGestures} from '../audio/CreatureSynthesizer';
import {voiceIdentities,type Gesture} from '../audio/SoundPresets';
import {createSoundPatch} from '../audio/SoundVariations';
import {parsePatch,serializePatch} from '../audio/AudioExport';

describe('different creature source families',()=>{
  it.each(creatureVoiceIds)('%s supports every mood with reproducible organic excitation and portable settings',voice=>{
    for(const sound of soundIds){
      const patch=createSoundPatch(sound,voice),gesture=creatureGestures(patch)[0];
      expect(validatePatch(patch)).toEqual(patch);expect(parsePatch(serializePatch(patch))).toEqual(patch);
      const a=creatureExcitation(patch,gesture,.08,48000),b=creatureExcitation(patch,gesture,.08,48000);
      expect(a).toEqual(b);let power=0,peak=0,finite=true;for(const sample of a){finite&&=Number.isFinite(sample);peak=Math.max(peak,Math.abs(sample));power+=sample*sample;}
      expect(finite).toBe(true);expect(peak).toBeLessThan(1.4);expect(power/a.length).toBeGreaterThan(.0001);
    }
  });
  it('changes phrasing and pace as well as pitch for a common comparison call',()=>{
    const [pip,mochi,luma]=coreCreatureVoiceIds.map(voice=>createSoundPatch('happyChirp',voice));
    expect(creatureGestures(pip)).toHaveLength(2);expect(creatureGestures(mochi)).toHaveLength(1);expect(creatureGestures(luma)).toHaveLength(1);
    expect(pip.parameters.duration).toBeLessThan(luma.parameters.duration);expect(luma.parameters.duration).toBeLessThan(mochi.parameters.duration);
    expect(new Set(creatureVoiceIds.map(id=>voiceIdentities[id].creature!.source))).toEqual(new Set(['rasp','air','bubble','wood','crystal','cloud','mumble','elastic','gloop','pluck','duet','cuddle','firefly','woodCrystal','toonFalsetto','toonRound']));
    expect(mochi.parameters.noise).toBeGreaterThan(pip.parameters.noise*2);
  });
  it('keeps source character distinct even at identical pitch, timing and controls',()=>{
    const gesture:Gesture={start:0,length:1,ratio:1,level:1,curve:[1,1,1,1]};
    const parameters={...createSoundPatch().parameters,pitch:400,pitchSweep:0,duration:.8,brightness:.4,softness:.8,richness:.5,noise:.1,vibratoDepth:0};
    const data=creatureVoiceIds.map(voice=>creatureExcitation({...createSoundPatch('happyChirp',voice),parameters},gesture,.8,48000));
    const crest=(a:Float32Array)=>{let peak=0,power=0;for(const x of a){peak=Math.max(peak,Math.abs(x));power+=x*x;}return peak/Math.sqrt(power/a.length);};
    const correlation=(a:Float32Array,lag:number)=>{let cross=0,power=0,other=0;for(let i=lag;i<a.length;i++){cross+=a[i]*a[i-lag];power+=a[i]*a[i];other+=a[i-lag]*a[i-lag];}return cross/Math.sqrt(power*other);};
    const raspPeriodicity=Math.max(correlation(data[0],120),correlation(data[0],240)),airPeriodicity=Math.max(correlation(data[1],120),correlation(data[1],240));
    expect(raspPeriodicity).toBeGreaterThan(airPeriodicity+.15);
    expect(crest(data[2])).toBeGreaterThan(crest(data[0])*1.25);
  });
  it('preserves creature color when emotional acting is applied',()=>{
    const angry=coreCreatureVoiceIds.map(voice=>createSoundPatch('angryGrowl',voice));
    expect(angry[1].parameters.noise).toBeGreaterThan(angry[0].parameters.noise*1.8);
    expect(angry[0].parameters.richness).toBeGreaterThan(angry[1].parameters.richness+.25);
  });
  it('adds different resonant and unvoiced sources at the same control settings',()=>{
    const gesture:Gesture={start:0,length:1,ratio:1,level:1,curve:[1,1,1,1]},parameters={...createSoundPatch().parameters,pitch:400,pitchSweep:0,duration:.8,brightness:.4,softness:.8,richness:.5,noise:.1,vibratoDepth:0};
    const data=additionalCreatureVoiceIds.map(voice=>creatureExcitation({...createSoundPatch('happyChirp',voice),parameters},gesture,.8,48000));
    const crest=(a:Float32Array)=>{let peak=0,power=0;for(const x of a){peak=Math.max(peak,Math.abs(x));power+=x*x;}return peak/Math.sqrt(power/a.length);};
    const correlation=(a:Float32Array,lag:number)=>{let cross=0,power=0,other=0;for(let i=lag;i<a.length;i++){cross+=a[i]*a[i-lag];power+=a[i]*a[i];other+=a[i-lag]*a[i-lag];}return cross/Math.sqrt(power*other);};
    expect(crest(data[0])).toBeGreaterThan(crest(data[1])*1.2);
    expect(correlation(data[1],120)).toBeGreaterThan(correlation(data[2],120)+.25);
  });
  it('gives each wild creature its own emotional performance with bounded timing',()=>{
    for(const sound of soundIds){
      const gestures=wildCreatureVoiceIds.map(voice=>creatureGestures(createSoundPatch(sound,voice)));
      expect(new Set(gestures.map(g=>JSON.stringify(g))).size).toBe(3);
      for(const performance of gestures)for(const gesture of performance){expect(gesture.start).toBeGreaterThanOrEqual(0);expect(gesture.start+gesture.length).toBeLessThanOrEqual(1);}
    }
  });
  it('keeps wild sources continuous, bounded and different at matched controls',()=>{
    const gesture:Gesture={start:0,length:1,ratio:1,level:1,curve:[1,1,1,1]},parameters={...createSoundPatch().parameters,pitch:320,pitchSweep:0,duration:1,brightness:.4,softness:.8,richness:.6,noise:.08,vibratoDepth:0};
    const data=wildCreatureVoiceIds.map(voice=>creatureExcitation({...createSoundPatch('happyChirp',voice),parameters},gesture,1,48000));
    for(const [voiceIndex,a] of data.entries()){let jump=0,finite=true;for(let i=1;i<a.length;i++){finite&&=Number.isFinite(a[i]);jump=Math.max(jump,Math.abs(a[i]-a[i-1]));}expect(finite).toBe(true);expect(jump,wildCreatureVoiceIds[voiceIndex]).toBeLessThan(.2);}
    for(let i=0;i<data.length;i++)for(let j=0;j<i;j++){
      let cross=0,left=0,right=0;for(let k=0;k<data[i].length;k++){cross+=data[i][k]*data[j][k];left+=data[i][k]**2;right+=data[j][k]**2;}
      expect(Math.abs(cross/Math.sqrt(left*right))).toBeLessThan(.65);
    }
  });
});




