import {describe,expect,it} from 'vitest';
import {felineVoiceIds,soundIds,expressionSoundIds} from '../audio/AudioTypes';
import {felineExcitation,felineGestures,felineMouthOpening,gesturesForFeline} from '../audio/FelineSynthesizer';
import {createSoundPatch} from '../audio/SoundVariations';
import {parsePatch,serializePatch} from '../audio/AudioExport';

describe('nonverbal feline source',()=>{
  it.each(felineVoiceIds)('%s produces reproducible, finite organic excitation and survives JSON export',voice=>{
    for(const sound of soundIds){
      const patch=createSoundPatch(sound,voice,42,2),gesture=felineGestures[sound][0];
      const a=felineExcitation(patch,gesture,.12,48000),b=felineExcitation(patch,gesture,.12,48000);
      expect(a).toEqual(b);expect(parsePatch(serializePatch(patch))).toEqual(patch);
      let power=0,sum=0;for(const value of a){expect(Number.isFinite(value)).toBe(true);expect(Math.abs(value)).toBeLessThan(1.4);power+=value*value;sum+=value;}
      expect(Math.sqrt(power/a.length)).toBeGreaterThan(.02);expect(Math.abs(sum/a.length)).toBeLessThan(.07);
      expect(felineExcitation({...patch,seed:43},gesture,.12,48000)).not.toEqual(a);
    }
  });
  it('uses bounded continuous calls without the old rising musical intervals',()=>{
    for(const sound of soundIds)for(const gesture of felineGestures[sound]){
      expect(gesture.start+gesture.length).toBeLessThanOrEqual(1);expect(gesture.start).toBeGreaterThanOrEqual(0);expect(gesture.length).toBeGreaterThan(0);
    }
    expect(felineGestures.happyChirp).toHaveLength(2);
    expect(Math.abs(felineGestures.happyChirp[0].ratio-felineGestures.happyChirp[1].ratio)).toBeLessThan(.03);
    expect(()=>felineExcitation(createSoundPatch(),felineGestures.happyChirp[0],.12,48000)).toThrow('feline');
  });
  it('gives the refined mew a connected call with a closed/open/closed mouth gesture',()=>{
    expect(gesturesForFeline(createSoundPatch('happyChirp','kittenMew'))).toHaveLength(1);
    expect(gesturesForFeline(createSoundPatch('happyChirp','cozyPurr'))).toHaveLength(2);
    expect(felineMouthOpening(0)).toBe(0);expect(felineMouthOpening(1)).toBe(0);expect(felineMouthOpening(.4)).toBe(1);
    expect(felineMouthOpening(.15)).toBeLessThan(felineMouthOpening(.25));expect(felineMouthOpening(.85)).toBeLessThan(felineMouthOpening(.65));
  });
  it('gives the new emotions different call rhythms and expressive source parameters',()=>{
    expect(felineGestures.angryGrowl).toHaveLength(2);expect(felineGestures.scaredMew).toHaveLength(2);expect(felineGestures.excitedChatter).toHaveLength(4);expect(felineGestures.shyMurmur).toHaveLength(1);expect(felineGestures.attentionCall).toHaveLength(2);
    const patches=expressionSoundIds.map(sound=>createSoundPatch(sound,'kittenMew'));
    expect(new Set(patches.map(p=>JSON.stringify(p.parameters))).size).toBe(5);
    const angry=patches[0],scared=patches[1],shy=patches[3];expect(angry.parameters.pitch).toBeLessThan(scared.parameters.pitch);expect(scared.parameters.vibratoDepth).toBeGreaterThan(shy.parameters.vibratoDepth);expect(shy.parameters.attack).toBeGreaterThan(angry.parameters.attack);
  });
});
