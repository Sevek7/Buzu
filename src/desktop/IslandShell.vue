<script setup lang="ts">
import {computed,nextTick,onBeforeUnmount,onMounted,ref,shallowRef,watch} from 'vue';
import {invoke} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import FlameCharacter from '../flame/FlameCharacter.vue';
import type {AnimationController,AnimationStatus} from '../animation/AnimationController';
import type {FlameExpression} from '../flame/flameDesign';
import {desktopPointerClient,shouldPauseDesktop,desktopFrameRate,ecoActive} from './desktopState';
import {useDesktopSession} from './settingsSession';
import {useTaskbarSwitch} from './useTaskbarSwitch';
import {IslandInteraction} from './islandInteraction';
import IslandIcon from './IslandIcon.vue';
import IslandQuickSettings from './IslandQuickSettings.vue';
import type {DashboardSection} from './dashboardSections';
import {interactionRules} from '../interactions/BuzuInteractionEngine';
import {InterfaceSounds} from './interfaceSounds';
import type {VoiceStatus} from '../audio/FlameVoicePlayer';
import {voiceGroup} from '../audio/recordedVoices';
import {IslandEntrance,type EntrancePhase} from './islandEntrance';
import IslandArrivalArt from './IslandArrivalArt.vue';
import ChatPanel from '../chat/ChatPanel.vue';
import { updateContext, useContext, type Inbox, type NoticeBanner } from './contextClient';
import SpeechPanel from '../speech/SpeechPanel.vue';
import {emptySpeech,speechBusy,type SpeechStatus} from '../speech/speechClient';
import {ConversationActing,type ChatActivity} from '../chat/conversationActing';
import {isSystemAudio,listeningAccessory,mediaTransport,playbackScene,setMediaCinema,useMediaState,type MediaAction} from './mediaClient';
import MediaSpectrum from './MediaSpectrum.vue';
import IslandMediaTitle from './IslandMediaTitle.vue';
import IslandMusicNotes from './IslandMusicNotes.vue';
import IslandCinemaPopcorn from './IslandCinemaPopcorn.vue';
import './surfaceThemes.css';
import './island.css';
import './islandEntrance.css';
const session=useDesktopSession(),{snapshot,ready,error,native}=session;
const { enabled:taskbarEnabled, unavailable:taskbarUnavailable, disabled:taskbarDisabled, status:taskbarStatus, toggle:toggleTaskbar }=useTaskbarSwitch(session);
const islandOnly=new URLSearchParams(location.search).has('island');
const entrancePhase=ref<EntrancePhase>(islandOnly?'done':'pending');
const entranceLocked=computed(()=>entrancePhase.value!=='done');
const cinematicEntrance=ref(false);
const chatBusy=ref(false);
const speechState=ref(emptySpeech()),voiceDraft=ref<{id:string;text:string;send?:boolean}|null>(null);
const speechActive=computed(()=>speechBusy(speechState.value));
let speechVersion=0;
let claimingVoice=0;
let entranceStarted=0,entranceBeat=0,nativeEntrance=false,entranceRelease:Promise<void>|null=null;
let entranceViewportWidth=0,entranceViewportHeight=0;
let entranceVoiceBusy=false;
const welcome=voiceGroup('startup_welcome')[0]!;
const welcomeSmileAt=Math.max(4.65,.65+welcome.onset+welcome.duration+.15);
const motionPreference=matchMedia('(prefers-reduced-motion: reduce)');
const entrance=new IslandEntrance(phase=>{
 const wasPlaying=entrancePhase.value==='playing';entrancePhase.value=phase;
 if(phase==='done'){
  if(wasPlaying){character.value?.entrancePose('neutral');controller.value?.lookAt(0,0);controller.value?.setHeadRotation({yaw:0,pitch:0,roll:0});}
  // A pointer already inside the welcome is not a fresh request to open the
  // panel. Finish compact; ordinary hover resumes on the next real entry.
  void releaseEntrance().then(()=>{if(!disposed)queueSurface(true);});
 }
});
const character=ref<InstanceType<typeof FlameCharacter>>(),controller=shallowRef<AnimationController>();
const surface=ref<HTMLElement>(),compactButton=ref<HTMLButtonElement>();
const expression=ref<FlameExpression>('neutral'),request=ref(0),tab=ref<'home'|'chat'|'mic'|'sound'|'settings'>('home');
const cleanups:UnlistenFn[]=[];
const settings=computed(()=>snapshot.value.settings),expanded=computed(()=>snapshot.value.expanded&&!floating.value),privacy=computed(()=>settings.value.companion.privacy);
const layout=computed(()=>snapshot.value.desktop),floating=computed(()=>!islandOnly&&layout.value.mode==='floating');
const peeked=computed(()=>snapshot.value.peeked&&!floating.value);
const homeContent=ref<HTMLElement>(),homeHeight=ref<number>();
watch([expanded,homeContent],([open,content],_,onCleanup)=>{
 if(!open||!content||!surface.value)return;
 const shell=surface.value,body=content.parentElement;
 const header=shell.querySelector('.island-header'),footer=shell.querySelector('.island-footer');
 if(!body||!header||!footer)return;
 const fit=()=>{
  const padding=getComputedStyle(body),border=getComputedStyle(shell);
  const chrome=parseFloat(padding.paddingTop)+parseFloat(padding.paddingBottom)
   +parseFloat(border.borderTopWidth)+parseFloat(border.borderBottomWidth)
   +header.getBoundingClientRect().height+footer.getBoundingClientRect().height;
  homeHeight.value=Math.ceil(content.getBoundingClientRect().height+chrome);
 };
 // The inner wrapper has its own natural height even when the body scrolls.
 const observer=new ResizeObserver(fit);
 observer.observe(content);
 fit();
 onCleanup(()=>observer.disconnect());
},{flush:'post'});
const media=useMediaState(()=>ready.value&&settings.value.companion.media.enabled&&!privacy.value&&!snapshot.value.peeked&&!shouldPauseDesktop(snapshot.value));
const systemAudio=computed(()=>isSystemAudio(media.value));
const mediaTitle=computed(()=>systemAudio.value?'System audio':media.value?.title??'');
const scene=computed(()=>entranceLocked.value?'idle':playbackScene(media.value));
const documentVisible=ref(!document.hidden),characterDragging=ref(false);
const showPlaybackArt=computed(()=>documentVisible.value&&!islandOnly&&!characterDragging.value
 && !speechActive.value&&!privacy.value&&!peeked.value&&!shouldPauseDesktop(snapshot.value));
const showMusicNotes=computed(()=>showPlaybackArt.value&&scene.value==='music');
const showCinema=computed(()=>showPlaybackArt.value&&scene.value==='cinema');
const appearanceAccessory=computed(()=>listeningAccessory(
 settings.value.outfit, settings.value.desktop.accessories[settings.value.outfit],
 scene.value==='music'&&settings.value.companion.media.headphones,
));
const mediaCommandBusy=ref(false);
async function controlMedia(action:MediaAction|'cinema'){
 if(mediaCommandBusy.value)return;
 mediaCommandBusy.value=true;
 try{
  if(action==='cinema'){if(media.value)await setMediaCinema(media.value);}
  else await mediaTransport(action);
 }catch(cause){if(!disposed)error.value=String(cause);}
 finally{mediaCommandBusy.value=false;}
}
const { data: inbox } = useContext<Inbox>('context_inbox', () => ready.value && !privacy.value
 && snapshot.value.visible && !snapshot.value.suspended && !peeked.value
 && (islandOnly ? layout.value.mode==='floating' : !floating.value));
const floatingSize=computed(()=>layout.value.mode==='floating'?layout.value.width:settings.value.desktop.floatingSize);
function resizeBuzu(value:number){if(native)void command('desktop_resize',{width:value});else session.edit('desktop.floatingSize',value);}
function displayBuzu(headOnly:boolean){if(native)void command('desktop_display',{headOnly});else session.edit('headOnly',headOnly);}
async function pickup(){if(entranceLocked.value)return;await releaseEntrance();try{if(native)await invoke('desktop_pickup');else session.accept({...snapshot.value,desktop:{...layout.value,mode:'floating'}});}catch(e){error.value=String(e);character.value?.finishNativeDrag(true);}}
const frameRate=computed(()=>desktopFrameRate(snapshot.value));
const interfaceSounds=new InterfaceSounds(),revealingPeek=ref(false);
let revealTimer:ReturnType<typeof setTimeout>|undefined;
let disposed=false,observer:ResizeObserver|undefined,geometryFrame=0,settleTimer:ReturnType<typeof setTimeout>|undefined;
let previousSurface='',surfacePending=false,surfaceDirty=false;
const panel=new IslandInteraction(value=>{void openPanel(value);},()=>expanded.value);
let lifecyclePaused:boolean|undefined;
function applyLifecycle(){const c=controller.value,next=shouldPauseDesktop(snapshot.value)||peeked.value;if(c&&next!==lifecyclePaused){lifecyclePaused=next;next?c.pause():c.resume();}}
function controllerReady(value:AnimationController){controller.value=value;lifecyclePaused=undefined;applyLifecycle();}
const conversationActing=new ConversationActing({apply:cue=>character.value?.conversationCue(cue)??false,clear:()=>character.value?.clearConversation(),now:()=>performance.now()/1000,canAct:()=>!speechActive.value&&!islandOnly&&entrancePhase.value==='done'&&!shouldPauseDesktop(snapshot.value)&&!peeked.value&&!privacy.value,canSound:()=>!settings.value.muted&&settings.value.island.volume>0,personality:()=>settings.value.companion.personality});
function conversationInterrupted(name:FlameExpression|null){if(name)conversationActing.interrupt();}
async function command(name:string,args?:Record<string,unknown>){try{if(native)await invoke(name,args);}catch(cause){if(!disposed)error.value=String(cause);}}
function releaseEntrance(){
 if(nativeEntrance){nativeEntrance=false;entranceRelease=command('desktop_entrance_done').finally(()=>{entranceRelease=null;});}
 return entranceRelease??Promise.resolve();
}
function finishArrival(){
 if(entrancePhase.value==='playing'){
  interfaceSounds.stop();
  // End shell transforms before a captured pointerdown measures drag geometry;
  // waiting for Vue's next tick would cache the moving entrance coordinates.
  for(const animation of surface.value?.getAnimations({subtree:true})??[])if(animation instanceof CSSAnimation&&animation.animationName.startsWith('buzu-'))animation.cancel();
 }
 entrance.finish();
}
function guardOpeningInput(event:Event){
 if(!entranceLocked.value)return;
 if(event.cancelable)event.preventDefault();
 event.stopImmediatePropagation();
}
function arrivalEnded(event:AnimationEvent){if(event.target===surface.value&&['buzu-arrival','buzu-floating-arrival','buzu-cinematic-arrival'].includes(event.animationName))entrance.finish();}
function arrivalVisibility(){documentVisible.value=!document.hidden;if(document.hidden&&entrancePhase.value==='playing')finishArrival();}
function arrivalMotion(){if(motionPreference.matches)finishArrival();}
let hoveringSurface=false;
function moveOnSurface(event:PointerEvent){
 if(hoveringSurface||event.pointerType!=='mouse'||event.buttons||entranceLocked.value||peeked.value||floating.value)return;
 hoveringSurface=true;
 panel.enter();
}
function leaveSurface(){hoveringSurface=false;panel.leave();}
function startArrival(){
 if(islandOnly)return;
 const s=snapshot.value;
 const allowed=(!native||floating.value||nativeEntrance)&&s.visible&&!s.paused&&!s.suspended&&!s.peeked&&!s.expanded&&!privacy.value&&!settings.value.companion.reducedMotion&&!motionPreference.matches&&!document.hidden;
 if(entrance.start(allowed)){entranceStarted=performance.now();entranceBeat=0;entranceViewportWidth=innerWidth;entranceViewportHeight=innerHeight;}
 else void releaseEntrance();
}
function voiceStatus(value:VoiceStatus){entranceVoiceBusy=!!value.playing||value.loading;if(value.error)error.value=value.error;}
// The existing 5-Hz status callback supplies a few acting beats. It neither
// drives drawing nor creates another timer/frame loop or reactive pose stream.
function arrivalStatus(status:AnimationStatus){
 characterDragging.value=status.dragging;
 conversationActing.update();
 if(entrancePhase.value!=='playing'||!controller.value)return;
 const age=(performance.now()-entranceStarted)/1000;
 const beat=age>=5.8?5:age>=welcomeSmileAt?4:age>=3.3?3:age>=2?2:age>=.65?1:0;
 if(beat>=4&&entranceVoiceBusy)return;
 if(beat<=entranceBeat)return;entranceBeat=beat;
 const c=controller.value;
 if(beat===1){if(!settings.value.muted&&!privacy.value&&settings.value.island.volume>0)character.value?.auditionVoice('startup_welcome');c.lookAt(-.35,.02);c.setHeadRotation({yaw:-7,pitch:0,roll:-3});}
 else if(beat===2){c.lookAt(.5,.03);c.setHeadRotation({yaw:10,pitch:0,roll:3});}
 else if(beat===3){c.lookAt(.2,0);c.setHeadRotation({yaw:2,pitch:-4,roll:-2});}
 else if(beat===4){c.lookAt(0,0);c.setHeadRotation({yaw:0,pitch:0,roll:0});character.value?.entrancePose('proud');}
 else {character.value?.entrancePose('neutral');c.lookAt(0,0);c.setHeadRotation({yaw:0,pitch:0,roll:0});}
}
async function openPanel(value:boolean,focus=false){
 if(!ready.value||entranceLocked.value)return;
 await releaseEntrance();
 const restoreFocus=!value&&!!surface.value?.querySelector('.expanded-content')?.contains(document.activeElement);
 if(native){try{await invoke('desktop_panel',{expanded:value,focus});}catch(cause){if(!disposed){panel.changed();error.value=String(cause);}}}
 else session.accept({...snapshot.value,expanded:value,peeked:false,panelRevision:snapshot.value.panelRevision+1});
 if(restoreFocus){await nextTick();if(document.hasFocus())compactButton.value?.focus({preventScroll:true});}
}
function scheduleSettle(){clearTimeout(settleTimer);const desired=expanded.value,revision=snapshot.value.panelRevision;settleTimer=setTimeout(()=>{void settle(desired,revision);},settings.value.companion.reducedMotion||matchMedia('(prefers-reduced-motion: reduce)').matches?40:520);}
async function settle(desired:boolean,revision:number){if(disposed||desired!==expanded.value||revision!==snapshot.value.panelRevision)return;await command('desktop_settle',{expanded:desired,revision});queueSurface(true);}
function transitionEnd(event:TransitionEvent){if(event.target===surface.value&&event.propertyName==='height'){clearTimeout(settleTimer);void settle(expanded.value,snapshot.value.panelRevision);}}
// Only shell geometry changes schedule this RAF; character and audio retain one clock.
function queueSurface(force=false){if(disposed||entrancePhase.value==='playing')return;if(force)previousSurface='';surfaceDirty=true;if(!geometryFrame)geometryFrame=requestAnimationFrame(()=>{geometryFrame=0;void sendSurface();});}
async function sendSurface(){
 if(disposed||entrancePhase.value==='playing'||!surface.value||!ready.value||surfacePending||!surfaceDirty)return;
 surfaceDirty=false;const rect=surface.value.getBoundingClientRect(),radius=parseFloat(getComputedStyle(surface.value).borderTopLeftRadius)||0;
 const key=`${rect.width.toFixed(2)},${rect.height.toFixed(2)},${radius.toFixed(2)}`;
 if(key===previousSurface)return;previousSurface=key;if(!native)return;
 surfacePending=true;await command('desktop_surface',{width:rect.width,height:rect.height,radius,revision:snapshot.value.panelRevision});surfacePending=false;
 if(surfaceDirty&&!disposed)queueSurface();
}
function chooseTab(value:typeof tab.value){if(entranceLocked.value)return;tab.value=value;panel.lock(value!=='home');void character.value?.unlockVoice();}
async function voiceToChat(text:string){if(chatBusy.value||privacy.value)return;voiceDraft.value={id:crypto.randomUUID(),text};chooseTab('chat');await nextTick();await command('speech_cancel');}
async function claimShortcutMessage(state:SpeechStatus){
 if(!native||disposed||privacy.value||state.phase!=='ready'||!state.sendRequested||claimingVoice===state.id)return;
 claimingVoice=state.id;
 try{
  const text=await invoke<string|null>('speech_take_hotkey',{id:state.id});
  if(!text||disposed||privacy.value||shouldPauseDesktop(snapshot.value))return;
  voiceDraft.value={id:crypto.randomUUID(),text,send:true};
  chooseTab('chat');
  if(!expanded.value)void openPanel(true);
 }catch(cause){if(!disposed)error.value=String(cause);}
 finally{if(claimingVoice===state.id)claimingVoice=0;}
}
watch([speechState,()=>layout.value.mode],([state])=>{void claimShortcutMessage(state);});
async function openSpeechSettings(){await command('desktop_dashboard',{section:'voice'});await openPanel(false);}
function perform(id:string){if(entranceLocked.value||privacy.value)return;conversationActing.interrupt();if(islandOnly&&native){void command('desktop_audition',{id});return;}expression.value=id as FlameExpression;request.value++;void character.value?.unlockVoice();}
async function dashboard(section?:DashboardSection){
 if(native){await command('desktop_dashboard',section?{section}:undefined);await openPanel(false);}
 else window.open(section?`/dashboard.html#${section}`:'/dashboard.html','buzu-dashboard');
}
async function expandChat(id?: string) {
 const section = id ? `chat/${id}` : 'chat';
 if (native) { await command('desktop_dashboard', { section }); await openPanel(false); }
 else window.open(`/dashboard.html#${section}`, 'buzu-dashboard');
}
const markingNotices=ref(false);
async function markAllNoticesRead(){
 if(markingNotices.value)return;
 markingNotices.value=true;
 try{await updateContext({action:'readAll'});}
 catch(cause){if(!disposed)error.value=String(cause);}
 finally{markingNotices.value=false;}
}
function peek(){if(native)void command('desktop_peek',{peeked:true});else session.accept({...snapshot.value,peeked:true,expanded:false,panelRevision:snapshot.value.panelRevision+1});}
function revealPeek(){
 if(revealingPeek.value)return;
 revealingPeek.value=true;const revision=snapshot.value.panelRevision;
 const delay=settings.value.companion.reducedMotion||matchMedia('(prefers-reduced-motion: reduce)').matches?0:140;
 revealTimer=setTimeout(()=>{revealingPeek.value=false;if(!disposed&&snapshot.value.peeked&&snapshot.value.visible&&snapshot.value.panelRevision===revision)void openPanel(true,true);},delay);
}
function keydown(event:KeyboardEvent){
 if(entranceLocked.value){guardOpeningInput(event);return;}
 if(event.key==='Escape'&&speechState.value.hotkeyMode&&(speechActive.value||speechState.value.phase==='ready')){
  event.preventDefault();void command('speech_cancel');return;
 }
 if(event.key==='Escape'&&expanded.value){event.preventDefault();void openPanel(false);}
 if(event.key==='Tab'&&expanded.value&&surface.value){const items=[...surface.value.querySelectorAll<HTMLElement>('button:not([disabled]), input, select, [tabindex="0"]')].filter(el=>el.getClientRects().length&&!el.closest('[inert]'));const first=items[0],last=items.at(-1);if(event.shiftKey&&document.activeElement===first){event.preventDefault();last?.focus();}else if(!event.shiftKey&&document.activeElement===last){event.preventDefault();first?.focus();}}
}
function focusIn(event:FocusEvent){if(event.target instanceof Element&&event.target.matches('input,select,textarea'))panel.lock(true);}
function focusOut(event:FocusEvent){if(event.relatedTarget instanceof Node&&surface.value?.contains(event.relatedTarget))return;panel.lock(false);}
function blurred(){panel.lock(false);}
let down:{id:number;x:number;y:number;dragged:boolean}|null=null;
function headDown(event:PointerEvent){if(event.button===0)down={id:event.pointerId,x:event.clientX,y:event.clientY,dragged:false};}
function headMove(event:PointerEvent){if(down?.id===event.pointerId&&Math.hypot(event.clientX-down.x,event.clientY-down.y)>=interactionRules.dragThreshold)down.dragged=true;}
function headUp(event:PointerEvent){headMove(event);const start=down;down=null;if(start?.id===event.pointerId&&!start.dragged&&!expanded.value&&!floating.value)panel.click();}
function surfaceClick(event:MouseEvent){if(!floating.value&&!expanded.value&&!snapshot.value.peeked&&event.target instanceof Element&&!event.target.closest('button,.island-character'))panel.click();}
const clock=ref('');let clockTimer:ReturnType<typeof setTimeout>|undefined;
function updateClock(){clearTimeout(clockTimer);if(disposed||privacy.value||settings.value.companion.card!=='clock'||!snapshot.value.visible||snapshot.value.peeked||snapshot.value.suspended)return;clock.value=new Intl.DateTimeFormat('en',{hour:'numeric',minute:'2-digit'}).format(new Date());clockTimer=setTimeout(updateClock,60000-Date.now()%60000);}
const compactNotice=ref<NoticeBanner>();
const noticeAllowed=computed(()=>documentVisible.value&&!entranceLocked.value&&!expanded.value&&!floating.value
 && !peeked.value&&!privacy.value&&!shouldPauseDesktop(snapshot.value)&&!speechActive.value
 && speechState.value.phase!=='ready'&&!chatBusy.value&&inbox.value?.attention===true);
const incomingNotice=computed(()=>inbox.value?.banner);
let seenNoticeDeadline=0;
watch([()=>incomingNotice.value?.expiresAt,noticeAllowed],([deadline,allowed],_previous,onCleanup)=>{
 compactNotice.value=undefined;
 const notice=incomingNotice.value;
 if(!deadline||!notice||deadline<=seenNoticeDeadline)return;
 seenNoticeDeadline=deadline;
 const remaining=deadline-Date.now();
 if(!allowed||remaining<=0)return;
 compactNotice.value=notice;
 const timer=setTimeout(()=>{compactNotice.value=undefined;},remaining);
 onCleanup(()=>clearTimeout(timer));
});
const unread=computed(()=>!privacy.value&&inbox.value?.attention?inbox.value.unread:0);
function activateCompact(){
 if(compactNotice.value){chooseTab('home');void openPanel(true,true);}
 else panel.click();
}
const caption=computed(()=>{
 if(!privacy.value&&speechActive.value)return speechState.value.phase==='recording'?`Listening · ${speechState.value.seconds}s`:speechState.value.phase==='processing'?'Transcribing…':'Preparing voice…';
 if(!privacy.value&&speechState.value.phase==='ready')return 'Voice message ready';
 if(privacy.value)return 'Privacy Shield on';
 if(compactNotice.value)return compactNotice.value.title;
 if(mediaCaption.value)return mediaTitle.value||'Now playing';
 switch(settings.value.companion.card){case 'clock':return clock.value;case 'status':return snapshot.value.paused?'Animation paused':settings.value.muted?'Sound muted':'';default:return '';}
});
const mediaCaption=computed(()=>!privacy.value&&!speechActive.value&&speechState.value.phase!=='ready'
 && !compactNotice.value
 && (scene.value!=='idle'||settings.value.companion.card==='media'&&media.value?.session===true));
const compactMode=computed(()=>compactNotice.value?'notice':mediaCaption.value?'media':caption.value?'status':'idle');
watch(snapshot,(value,previous)=>{
 if(value.settings.companion.privacy){voiceDraft.value=null;speechState.value=emptySpeech();}
 if(value.settings.companion.privacy||shouldPauseDesktop(value)||value.peeked)conversationActing.reset();
 if(entrancePhase.value==='playing'&&(!value.visible||value.suspended||value.paused||value.peeked||value.expanded||value.settings.companion.privacy||value.settings.companion.reducedMotion||value.desktop.mode!==previous.desktop.mode||value.settings.island.width!==previous.settings.island.width))finishArrival();
 if(ready.value&&value.peeked!==previous.peeked&&!value.desktop.autoPeek&&!previous.desktop.autoPeek&&!value.desktop.reason.startsWith('Full-screen')&&!previous.desktop.reason.startsWith('Full-screen'))interfaceSounds.play(value.peeked?'close':'open',value.settings.companion.interfaceSounds&&!value.settings.muted&&!value.settings.companion.privacy&&value.visible&&!value.suspended,value.settings.island.volume/100);
 if(!value.settings.companion.interfaceSounds||value.settings.muted||value.settings.companion.privacy||!value.visible||value.suspended)interfaceSounds.stop();
 if(!value.peeked||!value.visible||value.suspended){clearTimeout(revealTimer);revealingPeek.value=false;}
 applyLifecycle();if(value.settings.island.activation!==previous.settings.island.activation)panel.configure(value.settings.island.activation);
 if(value.desktop.mode!==previous.desktop.mode)panel.changed();
 if(value.expanded!==previous.expanded||value.peeked!==previous.peeked)panel.changed();
 if(value.settings.companion.privacy&&!previous.settings.companion.privacy){expression.value='neutral';request.value++;}
 if(value.desktop.mode!==previous.desktop.mode||value.desktop.width!==previous.desktop.width||value.desktop.headOnly!==previous.desktop.headOnly||value.panelRevision!==previous.panelRevision||value.settings.island.width!==previous.settings.island.width||value.settings.island.shape!==previous.settings.island.shape)void nextTick().then(()=>{if(!disposed){queueSurface(true);scheduleSettle();}});
 if(value.settings.companion.card!==previous.settings.companion.card||value.settings.companion.privacy!==previous.settings.companion.privacy||value.visible!==previous.visible||value.peeked!==previous.peeked||value.suspended!==previous.suspended)updateClock();
});
onMounted(async()=>{
 window.addEventListener('keydown',keydown);window.addEventListener('blur',blurred);window.addEventListener('resize',resized);
 for(const type of ['pointerdown','click','dblclick','contextmenu'])window.addEventListener(type,guardOpeningInput,true);
 document.addEventListener('visibilitychange',arrivalVisibility);motionPreference.addEventListener('change',arrivalMotion);
 if(surface.value){observer=new ResizeObserver(()=>queueSurface());observer.observe(surface.value);}
 if(native){
  const results=await Promise.allSettled([
   listen<'settings'|'mic'>('desktop-tab',e=>{if(!disposed)chooseTab(e.payload);}),
   listen<SpeechStatus>('speech-state',e=>{if(!disposed){speechVersion++;speechState.value=e.payload;}}),
   listen<{x:number;y:number;screenX?:number;screenY?:number;sampleTime?:number}>('desktop-pointer',e=>{if(islandOnly||disposed||entrancePhase.value!=='done'||shouldPauseDesktop(snapshot.value)||peeked.value)return;const data=e.payload;if(data.screenX!==undefined&&data.screenY!==undefined&&data.sampleTime!==undefined)character.value?.trackNativePointer(data.screenX,data.screenY,window.devicePixelRatio,data.sampleTime);if(settings.value.island.tracking!=='off'){const p=desktopPointerClient(data,window.devicePixelRatio);if(p)character.value?.trackDesktopPointer(p.x,p.y);}}),
   // The auxiliary shell must not forward the owner's emitted audition back
   // to native code: Tauri's default Any listener also receives targeted events.
   listen<FlameExpression>('desktop-expression',e=>{if(!disposed&&!islandOnly)perform(e.payload);}),
   listen<{cancelled?:boolean}>('desktop-drag-ended',e=>{if(!disposed)character.value?.finishNativeDrag(e.payload?.cancelled===true);}),
   listen<string>('desktop-error',e=>{if(!disposed)error.value=e.payload;}),
   listen<ChatActivity>('chat-activity',e=>{if(!disposed&&!islandOnly)conversationActing.accept(e.payload);}),
   listen('buzu-focus-finished', () => {
    if (disposed || islandOnly || entrancePhase.value!=='done' || speechActive.value || entranceVoiceBusy
      || privacy.value || peeked.value || shouldPauseDesktop(snapshot.value)
      || settings.value.companion.personality==='quiet') return;
    character.value?.conversationCue({phase:'complete',voice:false});
   })
  ]);
  for(const result of results)if(result.status==='fulfilled'){if(disposed)result.value();else cleanups.push(result.value);}else error.value=String(result.reason);
 }
 if(disposed)return;await session.start();if(disposed)return;if(!ready.value){finishArrival();return;}
 if(native){const version=speechVersion;try{const current=await invoke<SpeechStatus>('speech_state');if(!disposed&&version===speechVersion)speechState.value=current;}catch(cause){if(!disposed)error.value=String(cause);}}
 panel.configure(settings.value.island.activation);applyLifecycle();updateClock();await nextTick();
 if(!disposed&&ready.value){
  const wanted=!islandOnly&&!snapshot.value.paused&&!snapshot.value.suspended&&!privacy.value&&!snapshot.value.peeked&&!snapshot.value.expanded&&!settings.value.companion.reducedMotion&&!motionPreference.matches;
  if(native&&!islandOnly){try{nativeEntrance=await invoke<boolean>('desktop_show',{entrance:wanted});}catch(cause){error.value=String(cause);}}
  cinematicEntrance.value=(native?nativeEntrance:wanted)&&!floating.value;
  await nextTick();
  if(!disposed){startArrival();queueSurface(true);}else await releaseEntrance();
 }
});
function resized(){
 // WebView2 can deliver its preparation WM_SIZE after the show reply. Ignore
 // that duplicate notification; only an actual viewport change interrupts.
 if(entrancePhase.value==='playing'&&(innerWidth!==entranceViewportWidth||innerHeight!==entranceViewportHeight))finishArrival();
 queueSurface(true);
}
onBeforeUnmount(()=>{if(native&&!islandOnly)void command('speech_cancel');conversationActing.reset();void releaseEntrance();disposed=true;entrance.destroy();for(const type of ['pointerdown','click','dblclick','contextmenu'])window.removeEventListener(type,guardOpeningInput,true);document.removeEventListener('visibilitychange',arrivalVisibility);motionPreference.removeEventListener('change',arrivalMotion);session.stop();panel.destroy();interfaceSounds.destroy();observer?.disconnect();cancelAnimationFrame(geometryFrame);clearTimeout(settleTimer);clearTimeout(clockTimer);clearTimeout(revealTimer);window.removeEventListener('keydown',keydown);window.removeEventListener('blur',blurred);window.removeEventListener('resize',resized);while(cleanups.length)cleanups.pop()?.();controller.value?.pause();});
</script>
<template>
 <main class="island-host" :data-theme="settings.island.theme" :inert="entranceLocked" :style="{'--island-max-width':`${settings.island.width}px`,'--buzu-width':`${layout.width/220*48}px`,'--floating-width':`${layout.width}px`,'--floating-height':`${layout.width*(layout.headOnly?1.27:1.6)}px`}" @contextmenu.prevent="command('desktop_menu')">
  <section ref="surface" class="island" :data-compact="compactMode" :class="{'is-cinematic':cinematicEntrance&&entrancePhase==='playing','awaiting-arrival':entrancePhase==='pending','is-arriving':entrancePhase==='playing','is-floating':floating,'is-expanded':expanded,'without-character':islandOnly,'is-rounded':settings.island.shape==='rounded','is-peeked':peeked,'peek-left':settings.companion.peekEdge==='left','is-revealing-peek':revealingPeek,'reduce-motion':settings.companion.reducedMotion}" :style="tab==='home'&&!privacy&&homeHeight?{'--home-height':`${homeHeight}px`}:undefined" aria-label="Buzu companion" @pointermove.capture="moveOnSurface" @pointerleave="leaveSurface" @focusin="focusIn" @focusout="focusOut" @transitionend="transitionEnd" @animationend="arrivalEnded" @click="surfaceClick">
   <div v-if="ready&&!islandOnly" class="island-character" :inert="peeked" :style="{visibility:peeked?'hidden':undefined}" @pointerdown="headDown" @pointermove="headMove" @pointerup="headUp" @pointercancel="down=null">
    <FlameCharacter ref="character" accessible-label="Buzu: follow the pointer, click for a reaction, or drag to move and detach. Right-click for controls." :native-drag="native" :accessory="appearanceAccessory" :cinema-glasses="showCinema" :view="0" :outfit="settings.outfit" :outfit-color="settings.companion.colors[settings.outfit]" :body-visible="floating&&!layout.headOnly" :idle-body-motion="settings.companion.idleMotion" :listening-to-music="showMusicNotes&&!chatBusy" :frame-rate="frameRate" :voice-enabled="!settings.muted&&!privacy&&!speechActive" :voice-volume="settings.island.volume/100" :expression="expression" :expression-request="request" :tracking-mode="entrancePhase==='done'?settings.island.tracking:'off'" :pointer-source="native?'desktop':'window'" :approach-profile="privacy||entrancePhase!=='done'?'quiet':settings.companion.personality" :reduced-motion="settings.companion.reducedMotion" :flame-strength="1" @native-drag="pickup" @ready="controllerReady" @status="arrivalStatus" @voice-status="voiceStatus" @interaction="conversationInterrupted"/>
    <IslandMusicNotes v-if="showMusicNotes" :floating="floating" :full-body="floating&&!layout.headOnly" :reduced-motion="settings.companion.reducedMotion" :eco="ecoActive(snapshot)"/>
    <IslandCinemaPopcorn v-if="showCinema" :floating="floating" :full-body="floating&&!layout.headOnly"/>
   </div>
   <IslandArrivalArt v-if="entrancePhase==='playing'"/>
   <button v-if="peeked" class="peek-return" aria-label="Return Buzu to the island" :title="`Return Buzu · ${settings.island.shortcut}`" @click="revealPeek">
    <svg class="peek-spark" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
     <path d="M10 1c1.1 5.1 3.9 7.9 9 9-5.1 1.1-7.9 3.9-9 9-1.1-5.1-3.9-7.9-9-9 5.1-1.1 7.9-3.9 9-9Z"/>
    </svg>
   </button>
   <div class="compact-content" :inert="expanded||snapshot.peeked" :aria-hidden="expanded||snapshot.peeked">
    <button ref="compactButton" class="compact-summary" :aria-expanded="expanded" aria-controls="island-panel" :aria-label="`Open Buzu Island. Shortcut ${settings.island.shortcut}${caption?`. ${caption}`:''}${unread?`. ${unread} unread`:''}`" @click="activateCompact" @keydown.enter.prevent="openPanel(true)" @keydown.space.prevent="openPanel(true)">
      <span v-if="compactNotice" class="compact-bell" aria-hidden="true"><IslandIcon name="bell"/></span>
      <span v-if="mediaCaption" class="compact-media">
       <MediaSpectrum v-if="!expanded&&!floating&&media?.spectrum==='live'" :style-id="settings.companion.media.style" :reduced-motion="settings.companion.reducedMotion"/>
       <IslandMediaTitle :title="caption" :animated="!expanded&&!floating&&!peeked&&documentVisible&&snapshot.visible&&!settings.companion.reducedMotion&&(media?.playing||systemAudio)===true"/>
      </span>
      <span v-else-if="caption" class="compact-caption" dir="auto">{{caption}}</span>
      <IslandIcon v-else name="expand" class="compact-expand"/>
      <span v-if="unread&&!compactNotice" class="compact-unread" aria-hidden="true"/>
    </button>
   </div>
   <span class="sr-only" role="status">{{compactNotice?`${compactNotice.source}: ${compactNotice.title}`:''}}</span>
   <div id="island-panel" class="expanded-content" :inert="!expanded" :aria-hidden="!expanded">
    <header class="island-header">
     <nav class="island-tabs" aria-label="Navigation">
      <button :aria-pressed="tab==='home'" aria-label="Home" title="Home" @click="chooseTab('home')"><IslandIcon name="home"/><span aria-hidden="true">Home</span></button>
      <button :aria-pressed="tab==='chat'" aria-label="Chat" title="Chat" @click="chooseTab('chat')"><IslandIcon name="chat"/><span aria-hidden="true">Chat</span></button>
      <button :aria-pressed="tab==='mic'" aria-label="Microphone" title="Microphone" @click="chooseTab('mic')"><IslandIcon name="mic"/><span aria-hidden="true">Voice</span></button>
     </nav>
     <nav class="island-tools" aria-label="Controls">
      <button :aria-pressed="tab==='settings'" aria-label="Quick settings" title="Quick settings" @click="chooseTab('settings')"><IslandIcon name="settings"/></button>
      <button :aria-pressed="tab==='sound'" aria-label="Sound" title="Sound" @click="chooseTab('sound')"><IslandIcon :name="settings.muted?'mute':'sound'"/></button>
      <button aria-label="Collapse island" title="Collapse · Esc" @click="openPanel(false)"><IslandIcon name="close"/></button>
     </nav>
    </header>
    <div class="panel-content" :class="{'island-home':tab==='home'&&!privacy,'island-chat':tab==='chat'&&!privacy}" dir="ltr">
     <ChatPanel v-if="!privacy&&((tab==='chat'&&expanded)||chatBusy||voiceDraft?.send)" v-show="tab==='chat'&&expanded" :active="tab==='chat'&&expanded" :inert="tab!=='chat'||!expanded" :prefill="voiceDraft" @prefill-used="voiceDraft=null" @busy="chatBusy=$event" @expand="expandChat"/>
     <template v-if="privacy"><div class="future-panel"><IslandIcon name="shield"/><h1>A little privacy.</h1><p>Context and expression previews are hidden. Your preferences stay saved.</p><button class="primary-button" @click="session.edit('companion.privacy',false)">Turn Privacy Shield off</button></div></template>
     <div v-else-if="tab==='home'" ref="homeContent" class="island-home-content">
      <section v-if="media&&(media.session||systemAudio)" class="island-media" aria-label="Windows media">
       <span class="island-media-art" aria-hidden="true"><span/></span>
       <div class="island-media-track">
        <span class="island-media-status" :class="{'is-playing':media.playing||systemAudio}">{{media.playing||systemAudio?'Now playing':'Paused'}}</span>
        <strong dir="auto">{{mediaTitle}}</strong>
        <small v-if="!systemAudio&&media.artist" dir="auto">{{media.artist}}</small>
       </div>
       <div class="island-media-actions">
        <MediaSpectrum v-if="expanded&&media.spectrum==='live'" :style-id="settings.companion.media.style" :reduced-motion="settings.companion.reducedMotion"/>
        <div class="island-media-controls">
        <button v-if="systemAudio||media.kind!=='video'" class="cinema-toggle" :aria-pressed="media.cinema" :disabled="mediaCommandBusy" :title="systemAudio?'Use Cinema while system audio plays':'Use Cinema for this media item'" @click="controlMedia('cinema')">Cinema</button>
        <template v-if="!systemAudio">
         <button :disabled="!media.canPrevious||mediaCommandBusy" aria-label="Previous track" title="Previous track" @click="controlMedia('previous')"><IslandIcon name="previous"/></button>
         <button class="media-play" :disabled="!media.canToggle||mediaCommandBusy" :aria-label="media.playing?'Pause':'Play'" :title="media.playing?'Pause':'Play'" @click="controlMedia('toggle')"><IslandIcon :name="media.playing?'pause':'play'"/></button>
         <button :disabled="!media.canNext||mediaCommandBusy" aria-label="Next track" title="Next track" @click="controlMedia('next')"><IslandIcon name="next"/></button>
        </template>
        </div>
       </div>
      </section>
      <section class="home-notifications" aria-labelledby="notifications-heading">
       <div class="home-notifications-summary">
        <span class="notification-bell"><IslandIcon name="bell"/></span>
        <div><h1 id="notifications-heading">Notifications</h1><small v-if="inbox?.unread">{{inbox.unread}} unread</small><small v-else-if="!inbox?.items.length">No notifications yet</small></div>
        <button v-if="inbox?.unread" class="text-button mark-notices" :disabled="markingNotices" @click="markAllNoticesRead">Mark all read</button>
        <button class="text-button inbox-link" aria-label="Open inbox" @click="dashboard('notifications')">Inbox <IslandIcon name="chevron"/></button>
       </div>
       <ul v-if="inbox?.items.length" class="island-notice-list">
        <li v-for="notice in inbox.items.slice(0,2)" :key="notice.id">
         <div><strong dir="auto"><i v-if="!notice.read" class="compact-unread" aria-hidden="true"/>{{notice.title}}</strong><small dir="auto">{{notice.source}}</small></div>
        </li>
       </ul>
      </section>
      <section class="home-controls" aria-labelledby="quick-controls-heading">
       <h2 id="quick-controls-heading">Quick controls</h2>
       <div class="home-control-grid">
        <button type="button" title="Follow Windows playback" :aria-pressed="settings.companion.media.enabled" @click="session.edit('companion.media.enabled',!settings.companion.media.enabled)">
         <IslandIcon name="playback"/><span>Media</span>
        </button>
        <button type="button" :title="settings.companion.media.enabled?'Show the audio spectrum':'Turn on Media first'" :aria-pressed="settings.companion.media.enabled&&settings.companion.media.spectrum" :disabled="!settings.companion.media.enabled" @click="session.edit('companion.media.spectrum',!settings.companion.media.spectrum)">
         <IslandIcon name="spectrum"/><span>Spectrum</span>
        </button>
        <button type="button" title="Limit Buzu’s drawing to 15 FPS" :aria-pressed="settings.companion.eco" @click="session.edit('companion.eco',!settings.companion.eco)">
         <IslandIcon name="eco"/><span>Eco Mode</span>
        </button>
       </div>
      </section>
      <nav class="island-destinations" aria-label="Buzu tools">
       <button @click="dashboard('studio')"><IslandIcon name="studio"/><span>Buzu Studio<small>Outfits &amp; reactions</small></span><IslandIcon name="chevron"/></button>
       <div class="island-taskbar">
        <button class="island-taskbar-settings" type="button" aria-label="Taskbar settings" title="Taskbar settings" @click="dashboard('taskbar')"><IslandIcon name="taskbar"/><span>Taskbar<small role="status">{{taskbarStatus}}</small></span></button>
        <button class="island-switch island-taskbar-switch" type="button" role="switch" aria-label="Buzu taskbar" :title="taskbarUnavailable||(taskbarEnabled?'Turn off Buzu taskbar':'Turn on Buzu taskbar')" :aria-checked="taskbarEnabled" :disabled="taskbarDisabled" @click="toggleTaskbar"/>
       </div>
      </nav>
     </div>
     <template v-else-if="tab==='settings'">
      <div class="island-section-heading">
       <h1>Quick settings</h1>
       <small v-if="ecoActive(snapshot)" id="quick-eco-limit">Eco Mode · 15 FPS</small>
      </div>
      <IslandQuickSettings :settings="settings" :floating-size="floatingSize" :head-only="layout.headOnly" :eco-active="ecoActive(snapshot)" @edit="session.edit" @resize="resizeBuzu" @display="displayBuzu"/>
     </template>
     <template v-else-if="tab==='sound'">
      <h1 class="island-section-title">Buzu’s sound</h1>
      <section class="island-sound" aria-label="Voice and interface sound controls">
       <div class="sound-volume">
        <div><label for="island-voice-volume">Voice volume</label><output for="island-voice-volume">{{settings.muted?'Muted':`${settings.island.volume}%`}}</output></div>
        <div><button class="sound-toggle" :aria-pressed="settings.muted" :aria-label="settings.muted?'Unmute Buzu':'Mute Buzu'" @click="session.edit('muted',!settings.muted)"><IslandIcon :name="settings.muted?'mute':'sound'"/></button><input id="island-voice-volume" :value="settings.island.volume" type="range" min="0" max="100" step="5" @change="session.edit('island.volume',Number(($event.target as HTMLInputElement).value))"></div>
       </div>
       <label class="sound-interface"><span>Interface sounds</span><input class="island-switch" type="checkbox" role="switch" :checked="settings.companion.interfaceSounds" @change="session.edit('companion.interfaceSounds',($event.target as HTMLInputElement).checked)"></label>
       <button class="sound-preview" :disabled="settings.muted||settings.island.volume===0||speechActive" @click="perform('happy')"><IslandIcon name="play"/> Play voice sample</button>
      </section>
     </template>
     <SpeechPanel v-else-if="tab==='mic'&&expanded" :status="speechState" :chat-busy="chatBusy" @use="voiceToChat" @settings="openSpeechSettings"/>
    </div>
    <footer v-if="privacy||tab==='home'||tab==='settings'" class="island-footer">
     <template v-if="privacy||tab==='settings'">
      <button @click="peek"><IslandIcon name="peek"/>Peek at edge</button>
      <button @click="command('desktop_visibility',{visible:false})"><IslandIcon name="hide"/>Hide Buzu</button>
     </template>
     <button class="island-dashboard" @click="dashboard()"><IslandIcon name="dashboard"/>All settings</button>
    </footer>
   </div>
   <div v-if="error" class="island-error" role="alert"><button aria-label="Dismiss error" @click="error=''">×</button>{{privacy?'Buzu could not complete that action. Turn Privacy Shield off to see details.':error}}</div>
  </section>
 </main>
</template>
