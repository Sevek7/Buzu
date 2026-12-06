import {describe,expect,it} from 'vitest';
import {cartoonVoiceIds,soundIds,validatePatch} from '../audio/AudioTypes';
import {creatureExcitation,creatureGestures} from '../audio/CreatureSynthesizer';
import {createSoundPatch} from '../audio/SoundVariations';
import {parsePatch,serializePatch} from '../audio/AudioExport';

describe('two nonverbal cartoon falsettos',()=>{
  it.each(cartoonVoiceIds)('%s renders complete soft, finite performances across all moods',voice=>{
    for(const sound of soundIds){
      const patch=createSoundPatch(sound,voice,2026,0);expect(validatePatch(patch)).toEqual(patch);expect(parsePatch(serializePatch(patch))).toEqual(patch);
      for(const gesture of creatureGestures(patch)){
        expect(gesture.start).toBeGreaterThanOrEqual(0);expect(gesture.start+gesture.length).toBeLessThanOrEqual(1);
        const a=creatureExcitation(patch,gesture,gesture.length*patch.parameters.duration,48000);let finite=true,peak=0,jump=0,power=0;
        for(let i=0;i<a.length;i++){finite&&=Number.isFinite(a[i]);peak=Math.max(peak,Math.abs(a[i]));if(i)jump=Math.max(jump,Math.abs(a[i]-a[i-1]));power+=a[i]*a[i];}
        expect(finite).toBe(true);expect(peak).toBeLessThan(1.4);expect(jump,`${voice}/${sound}`).toBeLessThan(.22);expect(power/a.length).toBeGreaterThan(.0001);
      }
    }
  });
  it('keeps the brighter short calls distinct from the warmer rounded calls',()=>{
    const high=createSoundPatch('happyChirp','skippyFalsetto'),warm=createSoundPatch('happyChirp','doodleToon');
    expect(high.parameters.pitch).toBeGreaterThan(warm.parameters.pitch+80);expect(warm.parameters.noise).toBeGreaterThan(high.parameters.noise);
    expect(creatureGestures(high)).toHaveLength(3);expect(creatureGestures(warm)).toHaveLength(2);
    for(const patch of [high,warm]){const gesture=creatureGestures(patch)[0];expect(creatureExcitation(patch,gesture,.2,48000)).toEqual(creatureExcitation(patch,gesture,.2,48000));}
    expect(creatureExcitation(high,creatureGestures(high)[0],.2,48000)).not.toEqual(creatureExcitation(warm,creatureGestures(warm)[0],.2,48000));
  });
});
