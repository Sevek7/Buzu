import {describe,expect,it,vi} from 'vitest';
import {soundEffectIds,type SoundEffectId,validatePatch} from '../audio/AudioTypes';
import {buildEffectGraph,EFFECT_TAIL,renderSoundEffect} from '../audio/SoundEffects';
import {createSoundPatch} from '../audio/SoundVariations';
import {parsePatch,serializePatch} from '../audio/AudioExport';

class Param {value=0;curve?:Float32Array;setValueCurveAtTime(values:Float32Array){this.curve=values;}}
class Node {gain=new Param();frequency=new Param();Q=new Param();pan=new Param();detune=new Param();type='';buffer:AudioBuffer|null=null;startTime=-1;stopTime=-1;connect(){}start(t=0){this.startTime=t;}stop(t=0){this.stopTime=t;}}
class Context {
  destination=new Node();sources:Node[]=[];gains:Node[]=[];filters:Node[]=[];
  createBufferSource(){const n=new Node();this.sources.push(n);return n;}
  createGain(){const n=new Node();this.gains.push(n);return n;}
  createBiquadFilter(){const n=new Node();this.filters.push(n);return n;}
  createStereoPanner(){return new Node();}
  async startRendering(){return testBuffer;}
}
const testBuffer={duration:.5,numberOfChannels:2,sampleRate:48000} as AudioBuffer;

describe('additional effects preserve the original comparison call',()=>{
  it('leaves dry audio untouched and avoids an extra rendering context',async()=>{
    const factory=vi.fn();expect(await renderSoundEffect(testBuffer,'none',factory)).toBe(testBuffer);expect(factory).not.toHaveBeenCalled();
  });
  it.each(soundEffectIds.filter(id=>id!=='none'))('%s uses bounded, explicitly stopped sources and a native offline render',async effect=>{
    const ctx=new Context(),factory=vi.fn(()=>ctx as unknown as OfflineAudioContext);
    expect(await renderSoundEffect(testBuffer,effect,factory)).toBe(testBuffer);
    expect(factory).toHaveBeenCalledWith(2,Math.ceil((.5+EFFECT_TAIL)*48000),48000);
    expect(ctx.sources.length).toBeGreaterThan(0);expect(ctx.sources.length).toBeLessThanOrEqual(3);
    for(const source of ctx.sources){expect(source.buffer).toBe(testBuffer);expect(source.startTime).toBeGreaterThanOrEqual(0);expect(source.stopTime).toBeGreaterThan(source.startTime);expect(source.stopTime).toBeLessThanOrEqual(.5+EFFECT_TAIL);}
    expect(ctx.gains.reduce((sum,n)=>sum+n.gain.value,0)).toBeLessThanOrEqual(1.001);
    for(const gain of ctx.gains)if(gain.gain.curve)for(const sample of gain.gain.curve){expect(sample).toBeGreaterThanOrEqual(.75);expect(sample).toBeLessThanOrEqual(1);}
  });
  it('imports old version-one patches unchanged and round-trips every optional effect',()=>{
    const base=createSoundPatch('happyChirp','kittenMew');expect(parsePatch(serializePatch(base))).toEqual(base);
    for(const effect of soundEffectIds){const patch={...base,effect};expect(parsePatch(serializePatch(patch))).toEqual(patch);}
    for(const effect of ['unknown',null,3,{}])expect(()=>validatePatch({...base,effect})).toThrow('effect');
    const {parameters:omitted,...incomplete}=base;expect(()=>validatePatch({...incomplete,effect:'purr'})).toThrow();
  });
  it('rejects unknown effect names rather than silently exporting the wrong treatment',async()=>{
    await expect(renderSoundEffect(testBuffer,'bad' as SoundEffectId)).rejects.toThrow('effect');
    const ctx=new Context();buildEffectGraph(ctx as unknown as BaseAudioContext,testBuffer,'double');expect(ctx.sources.some(n=>n.detune.value!==0)).toBe(true);
  });
});
