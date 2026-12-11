import {invoke,isTauri} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
export interface Message {role:'user'|'assistant';content:string;status:string;provider:string;model:string;memories?:number}
/** kind: '' typed chat, 'voice' a voice request the model answered (cleared after 7 days unless kept), 'quick' an instant command (never saved as a chat). */
export interface Conversation {id:string;title:string;updated:number;messages:Message[];kind?:string}
export interface Summary {id:string;title:string;updated:number;kind?:string}
/** One instant command from the last day (the Quick commands log). */
export interface QuickEntry {at:number;text:string;reply:string;ok:boolean}
export const VOICE_DAYS=7;
/** Typed chats and voice requests are listed apart. */
export function splitHistory(history:Summary[]):{chats:Summary[];voice:Summary[]}{
 return {chats:history.filter(c=>c.kind!=='voice'),voice:history.filter(c=>c.kind==='voice')};
}
export interface Profile {id:string;model:string;endpoint:string;cloudConsent:boolean;hasKey:boolean}
export interface Models {selected:string;profiles:Profile[];error?:string|null}
export interface ModelChoice {provider:string;model?:string}
export interface Delta {requestId:string;conversationId:string;text:string}
export interface ChatTransport {call<T>(command:string,args?:Record<string,unknown>):Promise<T>;subscribe(fn:(event:Delta)=>void):Promise<UnlistenFn>}
export const nativeChat:ChatTransport={call:async<T>(name:string,args?:Record<string,unknown>)=>{if(!isTauri())throw Error('Open the Buzu desktop app to use chat. Browser previews do not connect to models.');return invoke<T>(name,args)},subscribe:fn=>listen<Delta>('chat-delta',e=>fn(e.payload))};
/** One request owner per mounted chat view. Ignore late deltas/replies after cancel or disposal. */
export class ChatRequest {
 id='';busy=false;private disposed=false;private unlisten:UnlistenFn|undefined;
 constructor(private transport:ChatTransport,private delta:(s:string)=>void){}
 /** `explain` first lets the user draw an area on screen; the picture goes with this one request only. */
 async start(conversationId:string,text:string,modelChoice?:ModelChoice,explain=false,voice=false):Promise<Conversation>{
  if(this.disposed||this.busy)throw Error('A reply is already running.');this.busy=true;const id=crypto.randomUUID();this.id=id;
  try{this.unlisten=await this.transport.subscribe(e=>{if(!this.disposed&&this.id===e.requestId&&e.conversationId===conversationId)this.delta(e.text)});
   if(this.disposed)throw Error('Chat closed.');
   return await this.transport.call<Conversation>('chat_send',{requestId:id,conversationId,text,...(modelChoice?{modelChoice}:{}),...(explain?{explain:true}:{}),...(voice?{voice:true}:{})});
  }finally{this.unlisten?.();this.unlisten=undefined;this.busy=false;if(this.id===id)this.id='';}
 }
 async cancel(){const id=this.id;if(id)await this.transport.call('chat_cancel',{requestId:id});}
 dispose(){this.disposed=true;void this.cancel().catch(()=>{});this.unlisten?.();this.unlisten=undefined;}
}
/** Native answers for an Explain this area that was not drawn: no error to show. */
export const explainCancelled=(cause:unknown)=>['Cancelled','No area was chosen'].includes(String(cause).replace(/^Error:\s*/,''));
export const EXPLAIN_TEXT='Explain this';
export const providerNames:Record<string,string>={local:'Local · Ollama',openai:'OpenAI',deepseek:'DeepSeek',anthropic:'Claude',compatible:'Compatible API'};
