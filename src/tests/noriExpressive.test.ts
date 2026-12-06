import {describe,expect,it} from 'vitest';
import {createSoundPatch} from '../audio/SoundVariations';
import {creatureExcitation,creatureGestures} from '../audio/CreatureSynthesizer';
import {voiceIdentities} from '../audio/SoundPresets';
import {soundIds,validatePatch} from '../audio/AudioTypes';

describe('Nori+ emotional acting while preserving the original S',()=>{
  it('keeps the original source and gain, with clearer upbeat articulation',()=>{
    expect(voiceIdentities.noriExpressive.creature!.source).toBe(voiceIdentities.noriPluck.creature!.source);
    expect(voiceIdentities.noriPluck.acting).toBeUndefined();
    for(const sound of ['happyChirp','excitedChatter','attentionCall'] as const){
      const original=createSoundPatch(sound,'noriPluck'),expressive=createSoundPatch(sound,'noriExpressive');
      expect(expressive.parameters.gain).toBe(original.parameters.gain);
      expect(expressive.parameters.brightness).toBeGreaterThan(original.parameters.brightness);
      expect(expressive.parameters.attack).toBeLessThan(original.parameters.attack);
      expect(creatureGestures(expressive)).not.toEqual(creatureGestures(original));
    }
    expect(createSoundPatch('excitedChatter','noriExpressive').parameters.duration).toBeLessThan(createSoundPatch('excitedChatter','noriPluck').parameters.duration);
  });
  it('makes sadness slower, lower, softer and more hesitant for every seeded take',()=>{
    for(const variation of [0,1,2]){
      const original=createSoundPatch('sadWhimper','noriPluck',2026,variation),expressive=createSoundPatch('sadWhimper','noriExpressive',2026,variation);
      expect(expressive.parameters.duration).toBeGreaterThan(original.parameters.duration*1.2);
      expect(expressive.parameters.pitch).toBeLessThan(original.parameters.pitch*.85);
      expect(expressive.parameters.brightness).toBeLessThan(original.parameters.brightness);
      expect(expressive.parameters.release).toBeGreaterThan(original.parameters.release);
      const [first,last]=creatureGestures(expressive);
      expect(creatureGestures(expressive)).toHaveLength(2);expect(last.ratio).toBeLessThan(first.ratio);expect(last.level).toBeLessThan(first.level);expect(last.start).toBeGreaterThan(first.start+first.length);
    }
  });
  it('supports all moods and reproduces each soft, bounded performance',()=>{
    for(const sound of soundIds){
      const patch=createSoundPatch(sound,'noriExpressive',77,2);expect(validatePatch(patch)).toEqual(patch);
      for(const gesture of creatureGestures(patch)){
        const seconds=gesture.length*patch.parameters.duration,a=creatureExcitation(patch,gesture,seconds,48000),b=creatureExcitation(patch,gesture,seconds,48000);
        expect(a).toEqual(b);let finite=true,peak=0,power=0;for(const x of a){finite&&=Number.isFinite(x);peak=Math.max(peak,Math.abs(x));power+=x*x;}
        expect(finite).toBe(true);expect(peak).toBeLessThan(1.4);expect(power/a.length).toBeGreaterThan(.0001);
      }
    }
  });
});
