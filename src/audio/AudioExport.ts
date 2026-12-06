import {validatePatch,type SoundPatch} from './AudioTypes';
export function serializePatch(patch:SoundPatch):string{return JSON.stringify(validatePatch(patch),null,2);}
export function parsePatch(text:string):SoundPatch{if(text.length>65536)throw Error('Preset files must be smaller than 64 KB.');let value:unknown;try{value=JSON.parse(text);}catch{throw Error('This file is not valid JSON.');}return validatePatch(value);}
/** RIFF/WAVE, interleaved signed little-endian PCM16. No normalization or compression. */
export function encodeWav(buffer:AudioBuffer):ArrayBuffer{
  const channels=buffer.numberOfChannels;if(channels<1||channels>2||!buffer.length||!Number.isFinite(buffer.sampleRate))throw Error('Expected a nonempty mono or stereo audio buffer.');
  const bytes=new ArrayBuffer(44+buffer.length*channels*2),view=new DataView(bytes);
  const text=(offset:number,value:string)=>{for(let i=0;i<value.length;i++)view.setUint8(offset+i,value.charCodeAt(i));};
  text(0,'RIFF');view.setUint32(4,bytes.byteLength-8,true);text(8,'WAVE');text(12,'fmt ');view.setUint32(16,16,true);view.setUint16(20,1,true);view.setUint16(22,channels,true);view.setUint32(24,buffer.sampleRate,true);view.setUint32(28,buffer.sampleRate*channels*2,true);view.setUint16(32,channels*2,true);view.setUint16(34,16,true);text(36,'data');view.setUint32(40,buffer.length*channels*2,true);
  const data=Array.from({length:channels},(_,i)=>buffer.getChannelData(i));let offset=44;
  for(let i=0;i<buffer.length;i++)for(let c=0;c<channels;c++){const value=data[c][i];if(!Number.isFinite(value))throw Error('Cannot export non-finite audio samples.');const sample=Math.max(-1,Math.min(1,value));view.setInt16(offset,Math.round(sample*(sample<0?32768:32767)),true);offset+=2;}
  return bytes;
}
