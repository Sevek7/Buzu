import {onBeforeUnmount,onMounted,ref} from 'vue';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import {speechCall,speechBusy,type SpeechSettings,type SpeechProgress,type SpeechStatus} from './speechClient';
/** On-demand metadata only. Native code owns downloads, files and inference. */
export function useSpeechLibrary(){
 const state=ref<SpeechSettings>(),error=ref(''),notice=ref(''),working=ref(false);let disposed=false,epoch=0;const off:UnlistenFn[]=[];
 async function load(){const token=++epoch;try{const next=await speechCall<SpeechSettings>('speech_settings');if(!disposed&&token===epoch)state.value=next;}catch(e){if(!disposed&&token===epoch)error.value=String(e);}}
 async function action(run:()=>Promise<void>){working.value=true;error.value='';notice.value='';try{await run();}catch(e){if(!disposed)error.value=String(e);}finally{if(!disposed){working.value=false;await load();}}}
 onMounted(async()=>{const results=await Promise.allSettled([
  listen('speech-models-changed',()=>{void load();}),
  listen<SpeechProgress>('speech-download',e=>{if(!disposed&&state.value){state.value.downloading=true;state.value.downloadProgress=e.payload;}}),
  listen<SpeechStatus>('speech-state',e=>{if(!disposed&&state.value)state.value.busy=speechBusy(e.payload);},{target:'companion'})
 ]);for(const r of results){if(r.status==='fulfilled'){if(disposed)r.value();else off.push(r.value);}else if(!disposed)error.value=String(r.reason);}if(!disposed)await load();});
 onBeforeUnmount(()=>{disposed=true;epoch++;while(off.length)off.pop()?.();});
 return {state,error,notice,working,load,action,isDisposed:()=>disposed};
}
