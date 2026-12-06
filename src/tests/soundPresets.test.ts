import {describe,expect,it} from 'vitest';
import {parameterSpecs,soundIds,originalSoundIds,expressionSoundIds,voiceIds,validatePatch,validateParameters} from '../audio/AudioTypes';
import {soundPresets,voiceIdentities} from '../audio/SoundPresets';
import {createSoundPatch} from '../audio/SoundVariations';
import {amplitudeCurve,interpolatePitch,soundDuration} from '../audio/AudioEnvelope';
describe('Buzu original sound definitions',()=>{
  it('provides thirteen calls across twenty-seven distinct voice candidates',()=>{expect(originalSoundIds).toHaveLength(8);expect(expressionSoundIds).toHaveLength(5);expect(soundIds).toHaveLength(13);expect(new Set(soundIds).size).toBe(13);expect(voiceIds).toHaveLength(27);expect(new Set(voiceIds.map(id=>JSON.stringify(voiceIdentities[id].parameters))).size).toBe(27);expect(voiceIds.map(id=>voiceIdentities[id].letter)).toEqual(['A','B','C','D','E','F','G','H','I','J','K','L','M','N','O','P','Q','R','S','T','U','V','W','X','Y','Z','M2']);});
  it.each(soundIds)('%s has valid A–I patches and bounded musical gestures',sound=>{
    for(const voice of voiceIds){const patch=createSoundPatch(sound,voice);expect(validatePatch(patch)).toEqual(patch);expect(patch.parameters.gain).toBeLessThanOrEqual(.6);}
    const definition=soundPresets[sound];expect(definition.gestures.length).toBeGreaterThan(0);
    for(const gesture of definition.gestures){expect(gesture.start).toBeGreaterThanOrEqual(0);expect(gesture.start+gesture.length).toBeLessThanOrEqual(1);expect(gesture.level).toBeLessThanOrEqual(1);for(const pitch of gesture.curve)expect(pitch).toBeGreaterThan(0);}
  });
  it('lengthens actual generated gestures by 50% without changing imported patch durations',()=>{
    const former=[.66,.76,1.12,.84,.86,.48,.38,1.04];
    originalSoundIds.forEach((sound,i)=>{
      expect(soundPresets[sound].duration).toBeCloseTo(former[i]*1.5);
      for(const voice of voiceIds)if(voiceIdentities[voice].acting?.[sound]?.duration===undefined)expect(createSoundPatch(sound,voice).parameters.duration).toBeGreaterThan(former[i]*1.4*(voiceIdentities[voice].creature?.tempo??1));
    });
    const saved=createSoundPatch();saved.parameters.duration=.48;expect(validatePatch(saved).parameters.duration).toBe(.48);
  });
  it('uses click-free zero-ended envelopes and includes a quiet export/loop tail',()=>{
    for(const duration of [.05,.2,1,2]){const envelope=amplitudeCurve(duration,.045,.2,.8);expect(envelope[0]).toBe(0);expect(envelope.at(-1)).toBe(0);for(const sample of envelope){expect(sample).toBeGreaterThanOrEqual(0);expect(sample).toBeLessThanOrEqual(1);}}
    expect(soundDuration(.66)).toBeCloseTo(.905);expect(interpolatePitch([1,.8,1.2,1],0)).toBe(1);expect(interpolatePitch([1,.8,1.2,1],1)).toBe(1);
  });
  it('strictly rejects invalid, missing and out-of-range parameters',()=>{
    const patch=createSoundPatch();for(const spec of parameterSpecs)for(const bad of [NaN,Infinity,-Infinity,spec.min-1,spec.max+1,'1'])expect(()=>validateParameters({...patch.parameters,[spec.key]:bad})).toThrow();
    expect(()=>validateParameters({...patch.parameters,unused:2})).toThrow();expect(()=>validatePatch({...patch,voice:'humanVoice'})).toThrow();expect(()=>validatePatch({...patch,version:2})).toThrow();expect(()=>validatePatch({...patch,seed:-1})).toThrow();
  });
});





