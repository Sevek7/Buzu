import {describe,expect,it} from 'vitest';
import {soundIds,voiceIds,validatePatch} from '../audio/AudioTypes';
import {createSoundPatch,seededRandom} from '../audio/SoundVariations';
describe('reproducible creature variation',()=>{
  it('replays a seed exactly without using global randomness',()=>{const a=seededRandom(42),b=seededRandom(42);expect(Array.from({length:32},()=>a())).toEqual(Array.from({length:32},()=>b()));expect(createSoundPatch('happyChirp','softMagical',42,2)).toEqual(createSoundPatch('happyChirp','softMagical',42,2));});
  it.each(soundIds)('%s retains its emotion across three bounded, distinct takes for every voice',sound=>{
    for(const voice of voiceIds){const takes=[0,1,2].map(v=>createSoundPatch(sound,voice,2026,v));expect(new Set(takes.map(p=>JSON.stringify(p.parameters))).size).toBe(3);for(const take of takes){expect(validatePatch(take)).toEqual(take);expect(take.sound).toBe(sound);expect(take.voice).toBe(voice);}expect(takes[1].parameters.duration).toBeLessThan(takes[0].parameters.duration);expect(takes[2].parameters.duration).toBeGreaterThan(takes[0].parameters.duration);}
  });
  it('changes the seed while keeping parameters inside their safe ranges',()=>{for(let seed=0;seed<30;seed++){const patch=createSoundPatch('dizzyWobble','tinyFantasy',seed,seed);expect(validatePatch(patch)).toEqual(patch);}expect(createSoundPatch('loveChime','softMagical',1)).not.toEqual(createSoundPatch('loveChime','softMagical',2));});
});
