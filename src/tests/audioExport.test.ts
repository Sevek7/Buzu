import {describe,expect,it} from 'vitest';
import {encodeWav,parsePatch,serializePatch} from '../audio/AudioExport';
import {createSoundPatch} from '../audio/SoundVariations';
import {protectAudio} from '../audio/SoundSynthesizer';
export function testBuffer(values:number[][],rate=48000):AudioBuffer{const data=values.map(a=>Float32Array.from(a));return {numberOfChannels:data.length,length:data[0].length,sampleRate:rate,duration:data[0].length/rate,getChannelData:(c:number)=>data[c]} as AudioBuffer;}
describe('sound preset and PCM16 export',()=>{
  it('round-trips all patch fields and rejects foreign/oversize JSON without executing it',()=>{
    const patch=createSoundPatch('sadWhimper','tinyFantasy',99,2);expect(parsePatch(serializePatch(patch))).toEqual(patch);
    for(const value of ['not json','[]','{}',JSON.stringify({...patch,extra:true}),JSON.stringify({...patch,parameters:{...patch.parameters,pitch:'500'}}),' '.repeat(65537)])expect(()=>parsePatch(value)).toThrow();
  });
  it('writes a playable RIFF PCM16 header and correct interleaved samples',()=>{
    const bytes=encodeWav(testBuffer([[-1,-.5,0,1],[1,0,.5,-1]])),view=new DataView(bytes),ascii=(start:number,n:number)=>String.fromCharCode(...new Uint8Array(bytes,start,n));
    expect(ascii(0,4)).toBe('RIFF');expect(ascii(8,4)).toBe('WAVE');expect(ascii(12,4)).toBe('fmt ');expect(ascii(36,4)).toBe('data');expect(view.getUint32(4,true)).toBe(bytes.byteLength-8);expect(view.getUint16(20,true)).toBe(1);expect(view.getUint16(22,true)).toBe(2);expect(view.getUint32(24,true)).toBe(48000);expect(view.getUint32(28,true)).toBe(192000);expect(view.getUint16(32,true)).toBe(4);expect(view.getUint16(34,true)).toBe(16);expect(view.getUint32(40,true)).toBe(16);
    expect(Array.from({length:8},(_,i)=>view.getInt16(44+i*2,true))).toEqual([-32768,32767,-16384,0,0,16384,32767,-32768]);
  });
  it('encodes mono, rejects invalid audio and only attenuates unexpected peaks',()=>{
    expect(new DataView(encodeWav(testBuffer([[0,.1,0]]))).getUint16(22,true)).toBe(1);expect(()=>encodeWav(testBuffer([[NaN]]))).toThrow();
    const quiet=testBuffer([[0,.1,-.1,0]]);expect(protectAudio(quiet).attenuation).toBe(1);expect(quiet.getChannelData(0)[1]).toBeCloseTo(.1);
    const hot=testBuffer([[1,-1,.5,0]]),stats=protectAudio(hot);expect(stats.attenuation).toBe(.72);expect(stats.peak).toBeCloseTo(.72);expect(()=>protectAudio(testBuffer([[Infinity]]))).toThrow();
  });
});
