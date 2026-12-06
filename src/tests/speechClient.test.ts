import {describe,it,expect} from 'vitest';
import {bytes,emptySpeech,speechBusy,supportsLanguage,languageOptions,type SpeechModel} from '../speech/speechClient';
const model=(languages:string[])=>({languages} as SpeechModel);
describe('speech settings and lifecycle presentation',()=>{
 it('treats only live capture/transcription as busy',()=>{for(const phase of ['idle','ready','error'] as const)expect(speechBusy({...emptySpeech(),phase})).toBe(false);for(const phase of ['starting','recording','processing'] as const)expect(speechBusy({...emptySpeech(),phase})).toBe(true);});
 it('keeps an English-only model distinct from Arabic-capable models',()=>{expect(supportsLanguage(model(['en']),'ar')).toBe(false);expect(supportsLanguage(model(['en','ar']),'ar')).toBe(true);expect(supportsLanguage(model(['ar-AR']),'ar')).toBe(true);expect(supportsLanguage(model(['en']),'auto')).toBe(true);});
 it('deduplicates regional language choices without promising extra languages',()=>expect(languageOptions(model(['en-US','ar-AR','en-GB']))).toEqual(['ar','en']));
 it('reports download sizes without confusing them with runtime RAM',()=>{expect(bytes(269751136)).toBe('258 MiB');expect(bytes(2*1024**3)).toBe('2.00 GiB');});
});
