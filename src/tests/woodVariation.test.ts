import {describe,expect,it} from 'vitest';
import {createSoundPatch} from '../audio/SoundVariations';
import {creatureExcitation,creatureGestures} from '../audio/CreatureSynthesizer';
import {soundIds,validatePatch} from '../audio/AudioTypes';
import {voiceIdentities,type Gesture} from '../audio/SoundPresets';

describe('M2 wooden voice variation',()=>{
  it('retains M material and gain while adding a different rhythm',()=>{
    expect(voiceIdentities.woodBongoBounce.creature!.source).toBe(voiceIdentities.woodBongo.creature!.source);
    const original=createSoundPatch('happyChirp','woodBongo'),variation=createSoundPatch('happyChirp','woodBongoBounce');
    expect(variation.parameters.gain).toBe(original.parameters.gain);expect(creatureGestures(original)).toHaveLength(2);expect(creatureGestures(variation)).toHaveLength(3);
    const gesture:Gesture={start:0,length:1,ratio:1,level:1,curve:[1,1,1,1]},matched={...variation,parameters:original.parameters};
    expect(creatureExcitation(matched,gesture,.5,48000)).not.toEqual(creatureExcitation(original,gesture,.5,48000));
  });
  it('keeps sadness lower and longer rather than giving every mood the same bounce',()=>{
    const happy=createSoundPatch('happyChirp','woodBongoBounce'),sad=createSoundPatch('sadWhimper','woodBongoBounce');
    expect(sad.parameters.duration).toBeGreaterThan(happy.parameters.duration*1.4);expect(sad.parameters.pitch).toBeLessThan(happy.parameters.pitch*.8);expect(sad.parameters.brightness).toBeLessThan(happy.parameters.brightness);
    const [first,last]=creatureGestures(sad);expect(last.level).toBeLessThan(first.level);expect(last.ratio).toBeLessThan(first.ratio);
  });
  it('renders reproducible, smooth and bounded full-length performances for every mood',()=>{
    for(const sound of soundIds){
      const patch=createSoundPatch(sound,'woodBongoBounce',2026,2);expect(validatePatch(patch)).toEqual(patch);
      for(const gesture of creatureGestures(patch)){
        expect(gesture.start+gesture.length).toBeLessThanOrEqual(1);
        const seconds=gesture.length*patch.parameters.duration,a=creatureExcitation(patch,gesture,seconds,48000);expect(a).toEqual(creatureExcitation(patch,gesture,seconds,48000));
        let finite=true,peak=0,power=0,jump=0;for(let i=0;i<a.length;i++){finite&&=Number.isFinite(a[i]);peak=Math.max(peak,Math.abs(a[i]));power+=a[i]*a[i];if(i)jump=Math.max(jump,Math.abs(a[i]-a[i-1]));}
        expect(finite).toBe(true);expect(peak).toBeLessThan(1.4);expect(power/a.length).toBeGreaterThan(.0001);expect(jump).toBeLessThan(.22);
      }
    }
  });
});
