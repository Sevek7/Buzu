import {describe,expect,it} from 'vitest';
import {gentleCreatureVoiceIds,soundIds,type SoundPatch} from '../audio/AudioTypes';
import {creatureExcitation,creatureGestures} from '../audio/CreatureSynthesizer';
import {createSoundPatch} from '../audio/SoundVariations';
import type {Gesture} from '../audio/SoundPresets';

describe('four gentle sources and the real M/N hybrid',()=>{
  const steady:Gesture={start:0,length:1,ratio:1,level:1,curve:[1,1,1,1]};
  it('makes the hybrid from both legacy source buffers with a soft glass bloom',()=>{
    const patch=createSoundPatch('happyChirp','woodCrystalBloom'),gesture=creatureGestures(patch)[0];
    const hybrid=creatureExcitation(patch,gesture,.23,48000);
    const wood=creatureExcitation({...patch,voice:'woodBongo',parameters:{...patch.parameters,pitch:patch.parameters.pitch*265/320}},gesture,.23,48000);
    const glass=creatureExcitation({...patch,voice:'crystalPrism',parameters:{...patch.parameters,pitch:patch.parameters.pitch*435/320}},gesture,.23,48000);
    let maxError=0;
    for(let i=0;i<hybrid.length;i++){const u=i/(hybrid.length-1),bloom=.28+.14*u*u*(3-2*u);maxError=Math.max(maxError,Math.abs(hybrid[i]-(wood[i]*.6+glass[i]*bloom)));}
    expect(maxError).toBeLessThan(1e-7);expect(hybrid).not.toEqual(wood);expect(hybrid).not.toEqual(glass);
  });
  it.each(gentleCreatureVoiceIds)('%s keeps full-length performances finite, smooth and inside the shared envelope',voice=>{
    for(const sound of soundIds){
      const patch=createSoundPatch(sound,voice);
      for(const gesture of creatureGestures(patch)){
        expect(gesture.start).toBeGreaterThanOrEqual(0);expect(gesture.start+gesture.length).toBeLessThanOrEqual(1);
        const data=creatureExcitation(patch,gesture,gesture.length*patch.parameters.duration,48000);let finite=true,peak=0,jump=0;
        for(let i=1;i<data.length;i++){finite&&=Number.isFinite(data[i]);peak=Math.max(peak,Math.abs(data[i]));jump=Math.max(jump,Math.abs(data[i]-data[i-1]));}
        expect(finite).toBe(true);expect(peak).toBeLessThan(1.4);expect(jump,`${voice}/${sound}`).toBeLessThan(.22);
      }
    }
  });
  it('uses different excitation at identical controls, with reproducible seeded takes',()=>{
    const parameters={...createSoundPatch().parameters,pitch:360,pitchSweep:0,softness:.9,brightness:.4,richness:.5,noise:.06,vibratoDepth:0};
    const buffers=gentleCreatureVoiceIds.map(voice=>{const patch:SoundPatch={...createSoundPatch('happyChirp',voice),parameters};const a=creatureExcitation(patch,steady,.6,48000);expect(a).toEqual(creatureExcitation(patch,steady,.6,48000));return a;});
    for(let i=0;i<buffers.length;i++)for(let j=0;j<i;j++){
      let cross=0,left=0,right=0;for(let k=0;k<buffers[i].length;k++){cross+=buffers[i][k]*buffers[j][k];left+=buffers[i][k]**2;right+=buffers[j][k]**2;}
      expect(Math.abs(cross/Math.sqrt(left*right))).toBeLessThan(.8);
    }
  });
});
