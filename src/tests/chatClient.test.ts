import {describe,it,expect} from 'vitest';
import {ChatRequest,type ChatTransport,type Conversation,type Delta} from '../chat/chatClient';
describe('chat request ownership',()=>{
 it('listens before sending, accepts only matching deltas, and cleans up',async()=>{
  let listener:(e:Delta)=>void=()=>{},off=0,resolve!:(c:Conversation)=>void;const calls:string[]=[],texts:string[]=[];
  const transport:ChatTransport={subscribe:async fn=>{calls.push('listen');listener=fn;return()=>{off++}},call:async<T>(command:string)=>{calls.push(command);return await new Promise<Conversation>(r=>{resolve=r}) as T}};
  const request=new ChatRequest(transport,s=>texts.push(s));const done=request.start('conversation-1','Hello');await Promise.resolve();
  expect(calls).toEqual(['listen','chat_send']);listener({requestId:'stale',conversationId:'conversation-1',text:'ignored'});listener({requestId:request.id,conversationId:'other',text:'ignored'});listener({requestId:request.id,conversationId:'conversation-1',text:'Hello'});
  expect(texts).toEqual(['Hello']);resolve({id:'conversation-1',title:'Hello',messages:[],updated:0});await done;expect(request.busy).toBe(false);expect(off).toBe(1);
 });
 it('cancels only its current request and rejects overlapping sends',async()=>{
  let finish!:()=>void;const calls:{name:string;args:unknown}[]=[];
  const transport:ChatTransport={subscribe:async()=>()=>{},call:async<T>(name:string,args?:Record<string,unknown>)=>{calls.push({name,args});if(name==='chat_send')await new Promise<void>(r=>{finish=r});return {id:'c',messages:[]} as T}};
  const request=new ChatRequest(transport,()=>{}),done=request.start('c','hello');await Promise.resolve();const id=request.id;
  await expect(request.start('other','duplicate')).rejects.toThrow();await request.cancel();expect(calls.at(-1)).toEqual({name:'chat_cancel',args:{requestId:id}});finish();await done;await request.cancel();expect(calls.length).toBe(2);
 });
 it('does not send if disposed while registering the listener',async()=>{
  let subscribe!:(off:()=>void)=>void,off=0,sends=0;
  const transport:ChatTransport={subscribe:()=>new Promise(r=>{subscribe=r}),call:async<T>(name:string)=>{if(name==='chat_send')sends++;return undefined as T}};
  const request=new ChatRequest(transport,()=>{}),done=request.start('c','hello');request.dispose();subscribe(()=>{off++});await expect(done).rejects.toThrow('Chat closed');expect(sends).toBe(0);expect(off).toBe(1);
 });
 it('forwards an explicit model choice with the turn',async()=>{
  let sent: Record<string,unknown> | undefined;
  const transport:ChatTransport={
   subscribe:async()=>()=>{},
   call:async<T>(name:string,args?:Record<string,unknown>)=>{
    expect(name).toBe('chat_send');
    sent=args;
    return {id:'c',messages:[]} as T;
   },
  };
  const request=new ChatRequest(transport,()=>{});
  const choice={provider:'local',model:'qwen3.5:2b'};
  await request.start('c','Hello',choice);
  expect(sent).toMatchObject({conversationId:'c',text:'Hello',modelChoice:choice});
 });
});
