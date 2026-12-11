<script setup lang="ts">
import {checkinBubble} from './checkin';
import {computed,nextTick,onBeforeUnmount,onMounted,ref,shallowRef,watch} from 'vue';
import {invoke} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import FlameCharacter from '../flame/FlameCharacter.vue';
import type {AnimationController,AnimationStatus} from '../animation/AnimationController';
import type {FlameExpression} from '../flame/flameDesign';
import {desktopPointerClient,shouldPauseDesktop,desktopFrameRate,ecoActive} from './desktopState';
import {useDesktopSession} from './settingsSession';
import {ONBOARDING_VERSION,shouldOfferTour} from './onboarding';
import {whatsNewDecision} from './whatsNew';
import {appVersion} from 'virtual:buzu-release-notes';
import {useTaskbarSwitch} from './useTaskbarSwitch';
import {IslandInteraction} from './islandInteraction';
import {fittedHomeHeight} from './islandFit';
import IslandIcon from './IslandIcon.vue';
import IslandQuickSettings from './IslandQuickSettings.vue';
import type {DashboardSection} from './dashboardSections';
import {interactionRules} from '../interactions/BuzuInteractionEngine';
import {InterfaceSounds} from './interfaceSounds';
import {WakeFeedback,levelBar,wakeText,type WakePhase} from './wakeFeedback';
import type {VoiceStatus} from '../audio/FlameVoicePlayer';
import {voiceGroup} from '../audio/recordedVoices';
import {IslandEntrance,type EntrancePhase} from './islandEntrance';
import IslandArrivalArt from './IslandArrivalArt.vue';
import ChatPanel from '../chat/ChatPanel.vue';
import {voiceReplyMs,voiceReplyView,type VoiceReply} from './voiceReply';
import IslandInbox from './IslandInbox.vue';
import {NOTICE_LINGER_MS,newestNoticeId,previewDelay,readSeenNotice,seenNoticeKey,unreadBadge,unseenGlow,writeSeenNotice} from './islandInbox';
import AssistantCard from './AssistantCard.vue';
import { updateContext, useContext, type Inbox, type NoticeBanner } from './contextClient';
import SpeechPanel from '../speech/SpeechPanel.vue';
import {emptySpeech,speechBusy,type SpeechStatus} from '../speech/speechClient';
import {ConversationActing,type ChatActivity} from '../chat/conversationActing';
import {SpokenReply,type SpokenEvent} from './spokenReply';
import {MoodActing,decideMood,nextMoodBoundary} from './mood';
import {greetingText} from './greeting';
import IslandWidgets from './IslandWidgets.vue';
import IslandMacros from './IslandMacros.vue';
import IslandClipboard from './IslandClipboard.vue';
import {homeNow} from './islandHome';
import {finishDelay,weatherMood,type WidgetState,type WidgetWeather} from './widgets';
import {idlePomodoro,nudgeText,type PomodoroNudge,type PomodoroView} from './pomodoro';
import {reactionText,type NotifyReaction} from './notificationReactions';
import type {Mood} from '../character/characterTypes';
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
const speechState=ref(emptySpeech()),voiceDraft=ref<{id:string;text:string;send?:boolean;explain?:boolean}|null>(null);
const speechActive=computed(()=>speechBusy(speechState.value));
let speechVersion=0;
let claimingVoice=0;
// "Hey Buzu": native owns the listener; the island only shows that the
// microphone is listening and plays the short cue when "Buzu" is heard.
const wakeListening=ref(false);let voicePlaying=false;
// Buzu's spoken answer (Kokoro, synthesized natively) plays here with his mouth.
const spoken=native&&!islandOnly?new SpokenReply():null,speaking=ref(false);
if(spoken){spoken.onActive=active=>{speaking.value=active;};spoken.onFinished=generation=>{void invoke('tts_finished',{generation}).catch(()=>{});};}
const spokenLevel=()=>spoken?.level()??null;
function stopSpeaking(){spoken?.stop();void invoke('tts_stop').catch(()=>{});}
function reportVoice(playing:boolean){if(!native||islandOnly||playing===voicePlaying)return;voicePlaying=playing;void invoke('wake_voice',{playing}).catch(()=>{});}
// Hearing "Buzu" answers at once: the ready chime (feedback, so Quiet still
// plays it; never muted or at zero volume), an attentive face and the
// Listening pill. Pure timing lives in wakeFeedback.ts; one timer, no polling.
const wakeFeedback=new WakeFeedback(()=>performance.now()),wakePhase=ref<WakePhase>('idle'),micLevel=ref(0);
let wakeTimer=0,levelFrame=0,pendingLevel=0;
const wakeActive=computed(()=>!privacy.value&&wakePhase.value!=='idle');
function syncWake(){
 wakePhase.value=wakeFeedback.phase;clearTimeout(wakeTimer);
 if(wakeFeedback.phase!=='listening'){cancelAnimationFrame(levelFrame);levelFrame=0;micLevel.value=0;}
 const deadline=wakeFeedback.deadline();
 if(deadline!==Infinity&&!disposed)wakeTimer=window.setTimeout(()=>{wakeFeedback.expire();syncWake();},Math.max(0,deadline-performance.now()));
}
function wakeLevel(rms:number){
 if(disposed||wakePhase.value!=='listening')return;
 pendingLevel=levelBar(rms);
 // Coalesce to at most one paint per animation frame, only while listening.
 if(!levelFrame)levelFrame=requestAnimationFrame(()=>{levelFrame=0;if(wakePhase.value==='listening')micLevel.value=pendingLevel;});
}
function wakeCue(sound:boolean){
 if(disposed||privacy.value||shouldPauseDesktop(snapshot.value))return;
 wakeFeedback.detected();syncWake();
 if(expanded.value)chooseTab('mic');
 if(islandOnly)return;
 conversationActing.interrupt();
 character.value?.moodCue('curious',1,false);
 if(sound&&!silent.value&&settings.value.island.volume>0)interfaceSounds.play('ready',true,settings.value.island.volume/100);
}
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
const expression=ref<FlameExpression>('neutral'),request=ref(0),tab=ref<'home'|'chat'|'mic'|'clipboard'|'settings'|'inbox'|'answer'>('home');
const cleanups:UnlistenFn[]=[];
const settings=computed(()=>snapshot.value.settings),gaming=computed(()=>!!snapshot.value.desktop.gaming),silent=computed(()=>settings.value.muted||gaming.value),expanded=computed(()=>snapshot.value.expanded&&!floating.value),privacy=computed(()=>settings.value.companion.privacy);
const layout=computed(()=>snapshot.value.desktop),floating=computed(()=>!islandOnly&&layout.value.mode==='floating');
const peeked=computed(()=>snapshot.value.peeked&&!floating.value);
const homeContent=ref<HTMLElement>(),homeHeight=ref<number>();
watch([expanded,homeContent],([open,content],_,onCleanup)=>{
 if(!open||!content||!surface.value)return;
 const shell=surface.value,body=content.parentElement;
 const header=shell.querySelector('.island-header');
 if(!body||!header)return;
 const fit=()=>{
  const padding=getComputedStyle(body),border=getComputedStyle(shell);
  const chrome=parseFloat(padding.paddingTop)+parseFloat(padding.paddingBottom)
   +parseFloat(border.borderTopWidth)+parseFloat(border.borderBottomWidth)
   +header.getBoundingClientRect().height+(shell.querySelector('.island-footer')?.getBoundingClientRect().height??0);
  homeHeight.value=fittedHomeHeight(content.getBoundingClientRect().height,chrome);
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
const conversationActing=new ConversationActing({apply:cue=>character.value?.conversationCue(cue)??false,clear:()=>character.value?.clearConversation(),now:()=>performance.now()/1000,canAct:()=>!speechActive.value&&!islandOnly&&entrancePhase.value==='done'&&!shouldPauseDesktop(snapshot.value)&&!peeked.value&&!privacy.value,canSound:()=>!silent.value&&settings.value.island.volume>0&&!speaking.value,personality:()=>settings.value.companion.personality});
function conversationInterrupted(name:FlameExpression|null){if(name)conversationActing.interrupt();}
// Resting mood: local time plus Windows power events already in the snapshot.
// One one-shot timer waits for the next mood boundary; no polling.
const moodHour=ref(new Date().getHours()),restingMood=ref<Mood>('neutral');
let moodTimer:ReturnType<typeof setTimeout>|undefined;
const moodAllowed=computed(()=>ready.value&&!islandOnly&&entrancePhase.value==='done'&&!speechActive.value&&!chatBusy.value
 && !shouldPauseDesktop(snapshot.value)&&!peeked.value&&!privacy.value&&settings.value.companion.mood);
// Widgets: native state (city, countdown), latest weather for the mood hook.
const widgetState=ref<WidgetState>({location:null,countdown:null}),lastWeather=ref<WidgetWeather|null>(null);
const moodWeather=computed(()=>settings.value.companion.widgetWeather&&widgetState.value.location?weatherMood(lastWeather.value):null);
const moodDecision=computed(()=>decideMood({enabled:settings.value.companion.mood,hour:moodHour.value,onBattery:snapshot.value.onBattery,batteryPercent:snapshot.value.batteryPercent??null,weather:moodWeather.value}));
const moodActing=new MoodActing({setIdle:value=>{restingMood.value=value;},apply:(name,strength,voice)=>character.value?.moodCue(name,strength,voice)??false,
 now:()=>performance.now()/1000,canAct:()=>moodAllowed.value,canSound:()=>!silent.value&&!privacy.value&&settings.value.island.volume>0,
 reducedMotion:()=>settings.value.companion.reducedMotion||motionPreference.matches,personality:()=>settings.value.companion.personality});
function scheduleMoodClock(){
 clearTimeout(moodTimer);moodTimer=undefined;moodHour.value=new Date().getHours();
 if(disposed||islandOnly||!settings.value.companion.mood)return;
 const now=new Date();moodTimer=setTimeout(scheduleMoodClock,Math.max(1000,nextMoodBoundary(now).getTime()-now.getTime()+500));
}
watch(moodDecision,value=>moodActing.set(value),{immediate:true});
watch(()=>[snapshot.value.onBattery,snapshot.value.batteryPercent,settings.value.companion.mood] as const,([onBattery,batteryPercent,enabled])=>moodActing.battery({onBattery,batteryPercent:batteryPercent??null},enabled),{immediate:true});
watch(()=>settings.value.companion.mood,scheduleMoodClock);
// Re-read the hour after sleep/hide; a late one-shot timer cannot leave a stale mood.
watch(moodAllowed,allowed=>{if(allowed)scheduleMoodClock();else moodActing.suspend();});
// Sign-in greeting: on launch (after the entrance) and on Windows logon/unlock
// events. Native code owns the 30-minute cooldown and the yearly birthday wish.
const greeting=ref('');let greetingTimer:ReturnType<typeof setTimeout>|undefined,launchGreeted=false,greetingPending=false;
const greetAllowed=()=>native&&!disposed&&!islandOnly&&ready.value&&entrancePhase.value==='done'&&!gaming.value&&settings.value.companion.greet
 && !privacy.value&&!peeked.value&&snapshot.value.visible&&!shouldPauseDesktop(snapshot.value)&&!speechActive.value;
function clearGreeting(){clearTimeout(greetingTimer);greetingTimer=undefined;greeting.value='';whatsNewBubble=false;}
async function greet(){
 if(greetingPending||!greetAllowed())return;
 greetingPending=true;const now=new Date();
 try{
  const result=await invoke<{name:string;birthday:boolean}|null>('profile_greeting',{year:now.getFullYear(),month:now.getMonth()+1,day:now.getDate()});
  if(!result||!greetAllowed())return;
  clearGreeting();greeting.value=greetingText({name:result.name,hour:now.getHours(),birthday:result.birthday});
  greetingTimer=setTimeout(clearGreeting,6500);
  // Silent: the launch welcome already speaks, and Quiet stays quiet.
  character.value?.moodCue(result.birthday?'excited':'happy',1,false);
 }catch(cause){if(!disposed)error.value=String(cause);}
 finally{greetingPending=false;}
}
// First-run tour: opened once in Settings after the launch entrance; the
// tour itself always offers Skip and can be reopened from Overview.
let tourOffered=false;
async function offerTour(){
 if(tourOffered||!native||disposed||islandOnly||!ready.value)return;
 const state=snapshot.value,companion=state.settings.companion;
 if(!shouldOfferTour({onboardingVersion:companion.onboardingVersion,visible:state.visible,peeked:state.peeked,paused:state.paused,suspended:state.suspended,privacy:companion.privacy}))return;
 tourOffered=true;
 try{await invoke('desktop_dashboard',{section:'welcome'});session.edit('companion.onboardingVersion',ONBOARDING_VERSION);}
 catch(cause){tourOffered=false;if(!disposed)error.value=String(cause);}
}
// "What's new" after an update: one bubble after the launch greeting; clicking
// it opens Settings at the release notes. Fresh installs and first-run tour
// users only record this version. Unshown (hidden, private…) waits for the next launch.
let whatsNewBubble=false,whatsNewTimer:ReturnType<typeof setTimeout>|undefined,whatsNewTries=0;
function offerWhatsNew(){
 if(!native||disposed||islandOnly||!ready.value)return;
 const companion=settings.value.companion;
 const decision=whatsNewDecision({seen:companion.seenVersion,current:appVersion,onboardingVersion:companion.onboardingVersion});
 if(decision==='record'){session.edit('companion.seenVersion',appVersion);return;}
 if(decision!=='show'||whatsNewTimer)return;
 whatsNewTimer=setTimeout(()=>{
  whatsNewTimer=undefined;
  if(disposed||privacy.value||peeked.value||!snapshot.value.visible||shouldPauseDesktop(snapshot.value))return;
  if(whatsNewDecision({seen:settings.value.companion.seenVersion,current:appVersion,onboardingVersion:settings.value.companion.onboardingVersion})!=='show')return;
  // Wait for a greeting, chat status or voice to finish (a few tries).
  if(greeting.value||speechActive.value||expanded.value){if(++whatsNewTries<4)offerWhatsNew();return;}
  showBubble(`✨ Buzu ${appVersion} is here · see what’s new`,12000);whatsNewBubble=true;
  session.edit('companion.seenVersion',appVersion);
 },7000);
}
watch(entrancePhase,phase=>{if(phase==='done')void offerTour();if(phase==='done')offerWhatsNew();if(phase==='done'&&!launchGreeted){launchGreeted=true;void greet();}if(phase==='done'&&countdownDue)void finishCountdown();});
let widgetsVersion=0;
async function loadWidgets(){
 const version=++widgetsVersion;
 if(!native||disposed||!ready.value||privacy.value){widgetState.value={location:null,countdown:null};lastWeather.value=null;return;}
 try{const state=await invoke<WidgetState>('widgets_state');if(version===widgetsVersion&&!disposed)widgetState.value=state;}
 catch(cause){if(!disposed&&!privacy.value)error.value=String(cause);}
}
watch([ready,privacy],()=>{void loadWidgets();});
const widgetsActive=computed(()=>expanded.value&&tab.value==='home'&&!privacy.value&&documentVisible.value&&!peeked.value&&!shouldPauseDesktop(snapshot.value));
// The countdown's end: one one-shot timer, even while collapsed (owner window only).
let countdownTimer:ReturnType<typeof setTimeout>|undefined,countdownDue=false;
watch(()=>widgetState.value.countdown?.targetMs,target=>{
 clearTimeout(countdownTimer);countdownTimer=undefined;countdownDue=false;
 if(!target||islandOnly||!native)return;
 const arm=()=>{const delay=finishDelay(target,Date.now());countdownTimer=setTimeout(()=>{if(Date.now()+1000<target)arm();else void finishCountdown();},delay);};
 arm();
},{immediate:true});
async function finishCountdown(){
 const countdown=widgetState.value.countdown;if(!countdown||disposed)return;
 if(entranceLocked.value){countdownDue=true;return;}
 countdownDue=false;
 try{
  if(!await invoke<boolean>('widgets_finish_countdown',{targetMs:countdown.targetMs}))return;
  showBubble(privacy.value?'Time’s up!':`${countdown.label} · time’s up!`,8000);
  if(privacy.value||peeked.value||shouldPauseDesktop(snapshot.value))return;
  const voice=settings.value.companion.personality!=='quiet'&&!silent.value&&settings.value.island.volume>0;
  character.value?.moodCue('excited',1,voice);
 }catch(cause){if(!disposed)error.value=String(cause);}
}
// Pomodoro: native owns the clock and decides when a nudge may show.
const pomodoro=ref<PomodoroView>(idlePomodoro());
async function loadPomodoro(){if(!native||disposed||!ready.value)return;try{pomodoro.value=await invoke<PomodoroView>('pomodoro_state');}catch{/* shown on the card */}}
watch(ready,value=>{if(value)void loadPomodoro();});
const reactionAllowed=()=>!disposed&&!islandOnly&&entrancePhase.value==='done'&&!speechActive.value&&!privacy.value&&!peeked.value&&!shouldPauseDesktop(snapshot.value);
function pomodoroNudge(nudge:PomodoroNudge){
 if(!reactionAllowed())return;
 showBubble(nudgeText(nudge),9000);
 conversationActing.interrupt();
 character.value?.moodCue(nudge.kind==='break'?'happy':'curious',1,false);
 const companion=settings.value.companion;
 if(companion.personality!=='quiet'&&!silent.value&&settings.value.island.volume>0)interfaceSounds.play('open',true,settings.value.island.volume/100);
}
function notificationArrived(reaction:NotifyReaction){
 if(!reactionAllowed()||chatBusy.value)return;
 showBubble(reactionText(privacy.value?{...reaction,title:'',body:''}:reaction),7000);
 conversationActing.interrupt();
 character.value?.moodCue('curious',1,false);
}
function reminderDue(title:string){
 if(!reactionAllowed())return;
 showBubble(`⏰ ${title}`,10000);
 conversationActing.interrupt();
 const voice=settings.value.companion.personality!=='quiet'&&!silent.value&&settings.value.island.volume>0;
 character.value?.moodCue('surprised',1,voice);
}
// Bubbles wait out games: nothing pops up over the player.
function showBubble(text:string,ms:number){if(gaming.value)return;clearGreeting();greeting.value=text;greetingTimer=setTimeout(clearGreeting,ms);}
watch(()=>privacy.value||peeked.value||!snapshot.value.visible||shouldPauseDesktop(snapshot.value),hidden=>{if(hidden)clearGreeting();});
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
function voiceStatus(value:VoiceStatus){entranceVoiceBusy=!!value.playing||value.loading;reportVoice(entranceVoiceBusy);if(value.error)error.value=value.error;}
// The existing 5-Hz status callback supplies a few acting beats. It neither
// drives drawing nor creates another timer/frame loop or reactive pose stream.
function arrivalStatus(status:AnimationStatus){
 characterDragging.value=status.dragging;
 conversationActing.update();moodActing.update();
 if(entrancePhase.value!=='playing'||!controller.value)return;
 const age=(performance.now()-entranceStarted)/1000;
 const beat=age>=5.8?5:age>=welcomeSmileAt?4:age>=3.3?3:age>=2?2:age>=.65?1:0;
 if(beat>=4&&entranceVoiceBusy)return;
 if(beat<=entranceBeat)return;entranceBeat=beat;
 const c=controller.value;
 if(beat===1){if(!silent.value&&!privacy.value&&settings.value.island.volume>0)character.value?.auditionVoice('startup_welcome');c.lookAt(-.35,.02);c.setHeadRotation({yaw:-7,pitch:0,roll:-3});}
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
 const glow=glowShown.value;
 const key=`${rect.width.toFixed(2)},${rect.height.toFixed(2)},${radius.toFixed(2)},${glow}`;
 if(key===previousSurface)return;previousSurface=key;if(!native)return;
 surfacePending=true;await command('desktop_surface',{width:rect.width,height:rect.height,radius,revision:snapshot.value.panelRevision,glow});surfacePending=false;
 if(surfaceDirty&&!disposed)queueSurface();
}
function chooseTab(value:typeof tab.value){if(entranceLocked.value)return;tab.value=value;panel.lock(value!=='home');void character.value?.unlockVoice();}
watch(chatBusy,busy=>{if(!busy&&wakeFeedback.chat('idle'))syncWake();});
watch(gaming,on=>{if(on)clearGreeting();});
watch(()=>silent.value||privacy.value?0:settings.value.island.volume/100,value=>{spoken?.setVolume(value);if(value===0&&speaking.value)stopSpeaking();},{immediate:true});
// Opening Chat or Voice loads the local model ahead of the first message.
// Native code checks the selected provider, privacy and visibility.
let lastWarm=-Infinity;
watch([tab,expanded],([value,open])=>{
 if(!native||!open||(value!=='chat'&&value!=='mic')||privacy.value||chatBusy.value)return;
 const now=performance.now();if(now-lastWarm<60_000)return;lastWarm=now;
 void invoke('chat_prepare_local').catch(()=>{});
});
const voiceReply=ref<VoiceReply|null>(null),chatTarget=ref<{id:string}>(),answerSaved=ref(false);
let voiceMoved=false,answerTimer:ReturnType<typeof setTimeout>|undefined;
function clearAnswer(){clearTimeout(answerTimer);answerTimer=undefined;}
/** Where a voice answer shows: a bubble, the island's answer card, or the chat. */
function onVoiceReply(reply:VoiceReply){
 if(disposed||privacy.value)return;
 voiceReply.value=reply;
 const view=voiceReplyView(reply.answer);
 if(!voiceMoved&&(view==='chat'||reply.done&&reply.failed)){
  // Long, structured or failed: the chat shows it as it streams.
  voiceMoved=true;clearAnswer();chooseTab('chat');if(!expanded.value)void openPanel(true);return;
 }
 if(!reply.done||voiceMoved)return;
 voiceReply.value=null;
 const answer=reply.answer.trim();
 if(!answer||reply.failed)return;
 if(view==='bubble'&&!expanded.value){showBubble(answer,voiceReplyMs(answer));return;}
 answerSaved.value=false;answerCard.value={...reply,answer};clearAnswer();
 if(!expanded.value||tab.value==='home'||tab.value==='answer'){chooseTab('answer');if(!expanded.value)void openPanel(true);}
 // Instant answers are not saved as chats: only saved ones offer Open in chat.
 void invoke('chat_read',{id:reply.conversationId}).then(()=>{if(answerCard.value?.conversationId===reply.conversationId)answerSaved.value=true;}).catch(()=>{});
 answerTimer=setTimeout(closeAnswer,voiceReplyMs(answer));
}
const answerCard=ref<VoiceReply|null>(null);
function closeAnswer(){
 clearAnswer();
 // Leave it open while the pointer or keyboard is on the island.
 if(tab.value==='answer'&&expanded.value&&(surface.value?.matches(':hover')||surface.value?.contains(document.activeElement))){answerTimer=setTimeout(closeAnswer,3000);return;}
 if(tab.value==='answer'){void openPanel(false);chooseTab('home');}
 answerCard.value=null;
}
function openAnswerInChat(){const id=answerCard.value?.conversationId;clearAnswer();answerCard.value=null;if(id)chatTarget.value={id};chooseTab('chat');}
async function voiceToChat(text:string){if(chatBusy.value||privacy.value)return;voiceDraft.value={id:crypto.randomUUID(),text};chooseTab('chat');await nextTick();await command('speech_cancel');}
async function claimShortcutMessage(state:SpeechStatus){
 if(!native||disposed||privacy.value||state.phase!=='ready'||!state.sendRequested||claimingVoice===state.id)return;
 claimingVoice=state.id;
 try{
  const text=await invoke<string|null>('speech_take_hotkey',{id:state.id});
  if(!text||disposed||privacy.value||shouldPauseDesktop(snapshot.value))return;
  // The reply runs in the hidden chat; the island shows short answers itself
  // and opens the chat only for long or structured ones (onVoiceReply).
  voiceDraft.value={id:crypto.randomUUID(),text,send:true};
  voiceReply.value={conversationId:'',question:text,answer:'',done:false,failed:false};voiceMoved=false;
  // A request the chat refused (busy, no model) never starts: drop the pill.
  setTimeout(()=>{if(!chatBusy.value&&voiceReply.value?.question===text&&!voiceReply.value.answer)voiceReply.value=null;},8000);
  if(wakeFeedback.sending())syncWake();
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
async function noticeAction(action:'snooze'|'dismiss'|'read',id:number){
 try{await updateContext({action,id});}catch(cause){if(!disposed)error.value=String(cause);}
}
async function noticeAll(action:'readAll'|'clearAll'){
 try{await updateContext({action});}catch(cause){if(!disposed)error.value=String(cause);}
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
 if(event.key==='Escape'&&speaking.value){event.preventDefault();stopSpeaking();return;}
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
let seenNoticeDeadline=0,noticeTimer:ReturnType<typeof setTimeout>|undefined;
// A new notification widens the collapsed island for a short preview, then it
// shrinks back. The pointer resting on the preview holds it open.
const noticeHovered=ref(false);
function hideNoticeAfter(delay:number){
 clearTimeout(noticeTimer);
 noticeTimer=setTimeout(()=>{if(!noticeHovered.value)compactNotice.value=undefined;},delay);
}
function noticeLeave(){noticeHovered.value=false;if(compactNotice.value)hideNoticeAfter(NOTICE_LINGER_MS);}
watch(noticeAllowed,allowed=>{if(!allowed){clearTimeout(noticeTimer);compactNotice.value=undefined;}});
watch(()=>incomingNotice.value?.expiresAt,deadline=>{
 const notice=incomingNotice.value;
 if(!deadline||!notice||deadline<=seenNoticeDeadline)return;
 seenNoticeDeadline=deadline;
 const delay=previewDelay(deadline);
 if(!noticeAllowed.value||delay<=0)return;
 compactNotice.value=notice;hideNoticeAfter(delay);
});
// The one item the Home "Now" line shows; hidden when nothing is unread.
const now=computed(()=>privacy.value?null:homeNow(inbox.value));
const unread=computed(()=>!privacy.value&&inbox.value?.attention?inbox.value.unread:0);
// The soft outer glow: unread notifications that came after the bell panel was
// last opened. Opening the panel (or reading them) clears it.
const seenNotice=ref(readSeenNotice());
const unseen=computed(()=>unseenGlow(inbox.value,seenNotice.value,privacy.value));
const glowShown=computed(()=>unseen.value&&!expanded.value&&!floating.value&&!peeked.value&&!wakeActive.value&&entrancePhase.value==='done');
watch([()=>expanded.value&&tab.value==='inbox',()=>newestNoticeId(inbox.value)],([open,newest])=>{
 if(open&&newest>seenNotice.value){seenNotice.value=newest;writeSeenNotice(newest);}
},{immediate:true});
watch(glowShown,()=>queueSurface(true));
function seenElsewhere(event:StorageEvent){if(event.key===seenNoticeKey)seenNotice.value=readSeenNotice();}
function activateCompact(){
 if(whatsNewBubble&&greeting.value){clearGreeting();void command('desktop_dashboard',{section:'whats-new'});return;}
 if(compactNotice.value||unseen.value){chooseTab('inbox');void openPanel(true,true);}
 else panel.click();
}
const caption=computed(()=>{
 if(wakeActive.value)return wakeText[wakePhase.value];
 if(!privacy.value&&speechActive.value&&speechState.value.dictation)return speechState.value.phase==='recording'?`Dictating · ${speechState.value.seconds}s · pause to finish`:speechState.value.phase==='processing'?'Typing what you said…':'Preparing dictation…';
 if(!privacy.value&&speechActive.value)return speechState.value.phase==='recording'?`Listening · ${speechState.value.seconds}s`:speechState.value.phase==='processing'?'Transcribing…':'Preparing voice…';
 if(!privacy.value&&speechState.value.phase==='ready')return 'Voice message ready';
 if(privacy.value)return 'Privacy Shield on';
 if(compactNotice.value)return compactNotice.value.title;
 if(greeting.value)return greeting.value;
 if(!privacy.value&&voiceReply.value&&!voiceMoved&&voiceReply.value.question)return voiceReply.value.answer?'Answering…':'Thinking…';
 if(mediaCaption.value)return mediaTitle.value||'Now playing';
 switch(settings.value.companion.card){case 'clock':return clock.value;case 'status':return snapshot.value.paused?'Animation paused':settings.value.muted?'Sound muted':'';default:return '';}
});
const mediaCaption=computed(()=>!privacy.value&&!speechActive.value&&speechState.value.phase!=='ready'
 && !compactNotice.value&&!greeting.value
 && (scene.value!=='idle'||settings.value.companion.card==='media'&&media.value?.session===true));
// Greetings and reactions (reminders, notifications, focus nudges) get the full
// island width and two lines, so the message itself is readable.
const compactMode=computed(()=>wakeActive.value?'listening':compactNotice.value?'notice':mediaCaption.value?'media':greeting.value&&caption.value===greeting.value?'bubble':caption.value?'status':'idle');
watch(snapshot,(value,previous)=>{
 if(value.settings.companion.privacy){voiceDraft.value=null;voiceReply.value=null;answerCard.value=null;clearAnswer();speechState.value=emptySpeech();}
 if(value.settings.companion.privacy||shouldPauseDesktop(value)||value.peeked){conversationActing.reset();if(wakeFeedback.reset())syncWake();}
 if(entrancePhase.value==='playing'&&(!value.visible||value.suspended||value.paused||value.peeked||value.expanded||value.settings.companion.privacy||value.settings.companion.reducedMotion||value.desktop.mode!==previous.desktop.mode||value.settings.island.width!==previous.settings.island.width))finishArrival();
 if(ready.value&&value.peeked!==previous.peeked&&!value.desktop.autoPeek&&!previous.desktop.autoPeek&&!value.desktop.reason.startsWith('Full-screen')&&!previous.desktop.reason.startsWith('Full-screen'))interfaceSounds.play(value.peeked?'close':'open',value.settings.companion.interfaceSounds&&!value.settings.muted&&!value.desktop.gaming&&!value.settings.companion.privacy&&value.visible&&!value.suspended,value.settings.island.volume/100);
 if(!value.settings.companion.interfaceSounds||value.settings.muted||value.desktop.gaming||value.settings.companion.privacy||!value.visible||value.suspended)interfaceSounds.stop();
 if(!value.peeked||!value.visible||value.suspended){clearTimeout(revealTimer);revealingPeek.value=false;}
 applyLifecycle();if(value.settings.island.activation!==previous.settings.island.activation)panel.configure(value.settings.island.activation);
 if(value.desktop.mode!==previous.desktop.mode)panel.changed();
 if(value.expanded!==previous.expanded||value.peeked!==previous.peeked)panel.changed();
 if(value.settings.companion.privacy&&!previous.settings.companion.privacy){expression.value='neutral';request.value++;}
 if(value.desktop.mode!==previous.desktop.mode||value.desktop.width!==previous.desktop.width||value.desktop.headOnly!==previous.desktop.headOnly||value.panelRevision!==previous.panelRevision||value.settings.island.width!==previous.settings.island.width||value.settings.island.shape!==previous.settings.island.shape)void nextTick().then(()=>{if(!disposed){queueSurface(true);scheduleSettle();}});
 if(value.settings.companion.card!==previous.settings.companion.card||value.settings.companion.privacy!==previous.settings.companion.privacy||value.visible!==previous.visible||value.peeked!==previous.peeked||value.suspended!==previous.suspended)updateClock();
});
onMounted(async()=>{
 window.addEventListener('keydown',keydown);window.addEventListener('blur',blurred);window.addEventListener('resize',resized);window.addEventListener('storage',seenElsewhere);
 for(const type of ['pointerdown','click','dblclick','contextmenu'])window.addEventListener(type,guardOpeningInput,true);
 document.addEventListener('visibilitychange',arrivalVisibility);motionPreference.addEventListener('change',arrivalMotion);
 if(surface.value){observer=new ResizeObserver(()=>queueSurface());observer.observe(surface.value);}
 if(native){
  const results=await Promise.allSettled([
   listen<'settings'|'mic'|'clipboard'>('desktop-tab',e=>{if(!disposed)chooseTab(e.payload);}),
   listen('clipboard-first',()=>{if(!disposed&&!privacy.value)showBubble('I keep your clipboard history now: on this PC only, encrypted. Settings → Privacy & Data to change it.',9000);}),
   listen<SpeechStatus>('speech-state',e=>{if(!disposed){speechVersion++;speechState.value=e.payload;if(wakeFeedback.speech(e.payload))syncWake();}}),
   listen<number>('speech-level',e=>{wakeLevel(e.payload);}),
   listen('speech-silent',()=>{if(!disposed&&!privacy.value&&wakeFeedback.silent())syncWake();}),
   listen<{listening:boolean}>('wake-state',e=>{if(!disposed){wakeListening.value=e.payload.listening;if(e.payload.listening&&!islandOnly)interfaceSounds.prepareReady();}}),
   listen<{sound:boolean}>('wake-detected',e=>{if(!disposed)wakeCue(e.payload.sound);}),
   // A finished assistant action gets a small silent reaction from the companion.
   listen<{ok:boolean}|null>('assistant-result',e=>{if(!disposed&&!islandOnly&&e.payload&&!privacy.value&&!shouldPauseDesktop(snapshot.value)){conversationActing.interrupt();character.value?.moodCue(e.payload.ok?'happy':'worried',1,false);}}),
   listen<{x:number;y:number;screenX?:number;screenY?:number;sampleTime?:number}>('desktop-pointer',e=>{if(islandOnly||disposed||entrancePhase.value!=='done'||shouldPauseDesktop(snapshot.value)||peeked.value)return;const data=e.payload;if(data.screenX!==undefined&&data.screenY!==undefined&&data.sampleTime!==undefined)character.value?.trackNativePointer(data.screenX,data.screenY,window.devicePixelRatio,data.sampleTime);if(settings.value.island.tracking!=='off'){const p=desktopPointerClient(data,window.devicePixelRatio);if(p)character.value?.trackDesktopPointer(p.x,p.y);}}),
   // The auxiliary shell must not forward the owner's emitted audition back
   // to native code: Tauri's default Any listener also receives targeted events.
   listen<FlameExpression>('desktop-expression',e=>{if(!disposed&&!islandOnly)perform(e.payload);}),
   listen<{cancelled?:boolean}>('desktop-drag-ended',e=>{if(!disposed)character.value?.finishNativeDrag(e.payload?.cancelled===true);}),
   listen<string>('desktop-error',e=>{if(!disposed)error.value=e.payload;}),
   listen('buzu-widgets-changed',()=>{if(!disposed)void loadWidgets();}),
   listen<PomodoroView>('pomodoro-state',e=>{if(!disposed)pomodoro.value=e.payload;}),
   listen<PomodoroNudge>('pomodoro-nudge',e=>{if(!disposed)pomodoroNudge(e.payload);}),
   listen<string>('buzu-reminder-due',e=>{if(!disposed)reminderDue(e.payload);}),
   listen<NotifyReaction>('buzu-notification',e=>{if(!disposed)notificationArrived(e.payload);}),
   listen('profile-greet',()=>{if(!disposed&&!islandOnly)void greet();}),
   listen<SpokenEvent>('tts-reply',e=>{if(!disposed)spoken?.accept(e.payload);}),
   listen('tts-stop',()=>{spoken?.stop();}),
   // Check-ins: one short bubble, only when native decided there's a reason.
   listen<{kind:string;text:string}>('buzu-checkin',e=>{if(!disposed&&!privacy.value&&!islandOnly)showBubble(checkinBubble(e.payload.text),10000);}),
   // The Explain this shortcut: open Chat and start Explain this… (draw an area).
   listen('explain-request',()=>{if(disposed||privacy.value||chatBusy.value||speechActive.value)return;voiceDraft.value={id:crypto.randomUUID(),text:'',explain:true};chooseTab('chat');}),
   listen<ChatActivity>('chat-activity',e=>{if(disposed)return;if(wakeFeedback.chat(e.payload.phase))syncWake();if(!islandOnly)conversationActing.accept(e.payload);}),
   listen('buzu-focus-finished', () => {
    if (disposed || islandOnly || entrancePhase.value!=='done' || speechActive.value || entranceVoiceBusy
      || privacy.value || peeked.value || shouldPauseDesktop(snapshot.value)
      || settings.value.companion.personality==='quiet') return;
    character.value?.conversationCue({phase:'complete',voice:false});
   })
  ]);
  for(const result of results)if(result.status==='fulfilled'){if(disposed)result.value();else cleanups.push(result.value);}else error.value=String(result.reason);
  void invoke<{listening:boolean}>('wake_state').then(state=>{if(!disposed){wakeListening.value=state.listening;if(state.listening&&!islandOnly)interfaceSounds.prepareReady();}}).catch(()=>{});
 }
 if(disposed)return;await session.start();if(disposed)return;if(!ready.value){finishArrival();return;}
 if(native){const version=speechVersion;try{const current=await invoke<SpeechStatus>('speech_state');if(!disposed&&version===speechVersion)speechState.value=current;}catch(cause){if(!disposed)error.value=String(cause);}}
 panel.configure(settings.value.island.activation);applyLifecycle();updateClock();scheduleMoodClock();await nextTick();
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
onBeforeUnmount(()=>{if(native&&!islandOnly)void command('speech_cancel');spoken?.destroy();conversationActing.reset();void releaseEntrance();disposed=true;entrance.destroy();for(const type of ['pointerdown','click','dblclick','contextmenu'])window.removeEventListener(type,guardOpeningInput,true);document.removeEventListener('visibilitychange',arrivalVisibility);motionPreference.removeEventListener('change',arrivalMotion);session.stop();panel.destroy();interfaceSounds.destroy();observer?.disconnect();cancelAnimationFrame(geometryFrame);clearTimeout(settleTimer);clearTimeout(clockTimer);clearTimeout(moodTimer);clearTimeout(greetingTimer);clearTimeout(whatsNewTimer);clearTimeout(countdownTimer);clearTimeout(revealTimer);clearTimeout(wakeTimer);clearTimeout(noticeTimer);cancelAnimationFrame(levelFrame);window.removeEventListener('storage',seenElsewhere);window.removeEventListener('keydown',keydown);window.removeEventListener('blur',blurred);window.removeEventListener('resize',resized);while(cleanups.length)cleanups.pop()?.();controller.value?.pause();});
</script>
<template>
 <main class="island-host" :data-theme="settings.island.theme" :inert="entranceLocked" :style="{'--island-max-width':`${settings.island.width}px`,'--buzu-width':`${layout.width/220*48}px`,'--floating-width':`${layout.width}px`,'--floating-height':`${layout.width*(layout.headOnly?1.27:1.6)}px`}" @contextmenu.prevent="command('desktop_menu')">
  <section ref="surface" class="island" :data-compact="compactMode" :class="{'is-cinematic':cinematicEntrance&&entrancePhase==='playing','awaiting-arrival':entrancePhase==='pending','is-arriving':entrancePhase==='playing','is-floating':floating,'is-expanded':expanded,'has-unseen':glowShown,'without-character':islandOnly,'is-rounded':settings.island.shape==='rounded','is-peeked':peeked,'peek-left':settings.companion.peekEdge==='left','is-revealing-peek':revealingPeek,'reduce-motion':settings.companion.reducedMotion}" :style="(tab==='home'||tab==='settings'||tab==='inbox'||tab==='answer')&&!privacy&&homeHeight?{'--home-height':`${homeHeight}px`}:undefined" aria-label="Buzu companion" @pointermove.capture="moveOnSurface" @pointerleave="leaveSurface" @focusin="focusIn" @focusout="focusOut" @transitionend="transitionEnd" @animationend="arrivalEnded" @click="surfaceClick">
   <div v-if="ready&&!islandOnly" class="island-character" :inert="peeked" :style="{visibility:peeked?'hidden':undefined}" @pointerdown="headDown" @pointermove="headMove" @pointerup="headUp" @pointercancel="down=null">
    <FlameCharacter ref="character" accessible-label="Buzu: follow the pointer, click for a reaction, or drag to move and detach. Right-click for controls." :native-drag="native" :accessory="appearanceAccessory" :cinema-glasses="showCinema" :view="0" :outfit="settings.outfit" :outfit-color="settings.companion.colors[settings.outfit]" :body-visible="floating&&!layout.headOnly" :idle-body-motion="settings.companion.idleMotion" :listening-to-music="showMusicNotes&&!chatBusy" :frame-rate="frameRate" :voice-enabled="!silent&&!privacy&&!speechActive" :voice-volume="settings.island.volume/100" :expression="expression" :expression-request="request" :tracking-mode="entrancePhase==='done'?settings.island.tracking:'off'" :pointer-source="native?'desktop':'window'" :approach-profile="privacy||entrancePhase!=='done'?'quiet':settings.companion.personality" :reduced-motion="settings.companion.reducedMotion" :resting-mood="restingMood" :speech-level="spokenLevel" :flame-strength="1" @native-drag="pickup" @ready="controllerReady" @status="arrivalStatus" @voice-status="voiceStatus" @interaction="conversationInterrupted"/>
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
    <button ref="compactButton" class="compact-summary" :aria-expanded="expanded" aria-controls="island-panel" :aria-label="`Open Buzu Island. Shortcut ${settings.island.shortcut}${gaming?'. Game mode':''}${wakeListening&&!privacy?'. Listening for Buzu':''}${caption?`. ${caption}`:''}${unread?`. ${unread} unread`:''}`" :title="unseen&&!compactNotice?`${unread} new notification${unread===1?'':'s'}. Click to see them`:undefined" @pointerenter="noticeHovered=true" @pointerleave="noticeLeave" @click="activateCompact" @keydown.enter.prevent="openPanel(true)" @keydown.space.prevent="openPanel(true)">
      <span v-if="wakeActive" class="compact-listen" :data-phase="wakePhase">
       <span class="listen-ring" aria-hidden="true"><IslandIcon name="mic"/></span>
       <span class="listen-body"><span class="compact-caption">{{wakeText[wakePhase]}}</span><span v-if="wakePhase==='listening'" class="listen-level" aria-hidden="true"><i :style="{transform:`scaleX(${micLevel})`}"/></span></span>
      </span>
      <template v-else>
      <span v-if="gaming" class="compact-game" title="Game mode: Buzu is quiet until the game closes" aria-hidden="true"><IslandIcon name="game"/></span>
      <span v-if="wakeListening&&!privacy" class="compact-wake" title="Listening for “Buzu”" aria-hidden="true"><IslandIcon name="mic"/></span>
      <span v-if="compactNotice" class="compact-notice-icon" :class="{reminder:compactNotice.reminder}" aria-hidden="true"><IslandIcon name="bell"/></span>
      <span v-if="mediaCaption" class="compact-media">
       <MediaSpectrum v-if="!expanded&&!floating&&media?.spectrum==='live'" :style-id="settings.companion.media.style" :reduced-motion="settings.companion.reducedMotion"/>
       <IslandMediaTitle :title="caption" :animated="!expanded&&!floating&&!peeked&&documentVisible&&snapshot.visible&&!settings.companion.reducedMotion&&(media?.playing||systemAudio)===true"/>
      </span>
      <span v-else-if="compactNotice" class="compact-notice-text"><span class="cn-line"><small dir="auto">{{compactNotice.reminder?'Reminder':compactNotice.source}}</small><strong dir="auto">{{compactNotice.title}}</strong></span><span v-if="compactNotice.detail" class="cn-detail" dir="auto">{{compactNotice.detail}}</span></span>
      <span v-else-if="caption" class="compact-caption" dir="auto">{{caption}}</span>
      <IslandIcon v-else name="expand" class="compact-expand"/>
      </template>
    </button>
   </div>
   <span class="sr-only" role="status">{{wakeActive?wakeText[wakePhase]:compactNotice?`${compactNotice.source}: ${compactNotice.title}`:''}}</span>
   <div id="island-panel" class="expanded-content" :inert="!expanded" :aria-hidden="!expanded">
    <header class="island-header">
     <nav class="island-tabs" aria-label="Navigation">
      <button :aria-pressed="tab==='home'" aria-label="Home" title="Home" @click="chooseTab('home')"><IslandIcon name="home"/><span aria-hidden="true">Home</span></button>
      <button :aria-pressed="tab==='chat'" aria-label="Chat" title="Chat" @click="chooseTab('chat')"><IslandIcon name="chat"/><span aria-hidden="true">Chat</span></button>
      <button :aria-pressed="tab==='mic'" aria-label="Microphone" title="Microphone" @click="chooseTab('mic')"><IslandIcon name="mic"/><span aria-hidden="true">Voice</span></button>
      <button :aria-pressed="tab==='clipboard'" aria-label="Clipboard history" title="Clipboard history" @click="chooseTab('clipboard')"><IslandIcon name="clipboard"/><span aria-hidden="true">Clips</span></button>
     </nav>
     <nav class="island-tools" aria-label="Controls">
      <button class="island-bell" :aria-pressed="tab==='inbox'" :aria-label="inbox?.unread?`Notifications, ${inbox.unread} unread`:'Notifications'" title="Notifications · the last 10" @click="chooseTab('inbox')"><IslandIcon name="bell"/><i v-if="inbox?.unread&&!privacy" class="island-bell-count" aria-hidden="true">{{unreadBadge(inbox.unread)}}</i></button>
      <button :aria-pressed="tab==='settings'" aria-label="Quick settings" title="Quick settings, sound and all settings" @click="chooseTab('settings')"><IslandIcon name="settings"/></button>
      <button aria-label="Collapse island" title="Collapse · Esc" @click="openPanel(false)"><IslandIcon name="close"/></button>
     </nav>
    </header>
    <div class="panel-content" :class="{'island-home':tab==='home'&&!privacy,'island-chat':tab==='chat'&&!privacy}" dir="ltr">
     <AssistantCard v-if="native&&!privacy" v-show="tab==='chat'&&expanded"/>
     <ChatPanel v-if="!privacy&&((tab==='chat'&&expanded)||chatBusy||voiceDraft?.send||voiceDraft?.explain)" v-show="tab==='chat'&&expanded" :active="tab==='chat'&&expanded" :inert="tab!=='chat'||!expanded" :prefill="voiceDraft" @prefill-used="voiceDraft=null" @busy="chatBusy=$event" @expand="expandChat" :requested-chat="chatTarget" @voice-reply="onVoiceReply"/>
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
      <section v-if="now" class="home-now" :data-kind="now.kind" aria-label="Needs your attention">
       <span class="home-now-icon" aria-hidden="true"><IslandIcon name="bell"/></span>
       <div class="home-now-text"><strong dir="auto" :title="now.notice.title">{{now.notice.title}}</strong><small dir="auto">{{now.kind==='reminder'?'Reminder':now.notice.source}}</small></div>
       <div class="home-now-actions">
        <template v-if="now.kind==='reminder'">
         <button type="button" class="text-button" @click="noticeAction('snooze',now.notice.id)">Snooze 10m</button>
         <button type="button" class="text-button" @click="noticeAction('dismiss',now.notice.id)">Done</button>
        </template>
        <button v-else type="button" class="text-button" @click="noticeAction('read',now.notice.id)">Mark read</button>
        <button v-if="now.more" type="button" class="home-now-more" :aria-label="`${now.more} more notifications`" :title="`${now.more} more notifications`" @click="chooseTab('inbox')">+{{now.more}}</button>
       </div>
      </section>
      <IslandWidgets :prefs="settings.companion" :location="widgetState.location" :countdown="widgetState.countdown" :active="widgetsActive" :native="native" :pomodoro="native&&!privacy?pomodoro:null" @weather="lastWeather=$event" @settings="dashboard('notifications')" @pomodoro="pomodoro=$event"/>
      <nav class="home-toggles" aria-label="Quick toggles">
       <button type="button" class="home-chip" :aria-pressed="settings.muted" :aria-label="settings.muted?'Unmute Buzu':'Mute Buzu'" :title="settings.muted?'Unmute Buzu':'Mute Buzu'" @click="session.edit('muted',!settings.muted)"><IslandIcon :name="settings.muted?'mute':'sound'"/></button>
       <button type="button" class="home-chip" aria-label="Media" title="Media · follow Windows playback" :aria-pressed="settings.companion.media.enabled" @click="session.edit('companion.media.enabled',!settings.companion.media.enabled)"><IslandIcon name="playback"/></button>
       <button type="button" class="home-chip" aria-label="Spectrum" :title="settings.companion.media.enabled?'Spectrum · show the audio spectrum':'Spectrum · turn on Media first'" :aria-pressed="settings.companion.media.enabled&&settings.companion.media.spectrum" :disabled="!settings.companion.media.enabled" @click="session.edit('companion.media.spectrum',!settings.companion.media.spectrum)"><IslandIcon name="spectrum"/></button>
       <button type="button" class="home-chip" aria-label="Eco Mode" title="Eco Mode · limit Buzu’s drawing to 15 FPS" :aria-pressed="settings.companion.eco" @click="session.edit('companion.eco',!settings.companion.eco)"><IslandIcon name="eco"/></button>
       <button type="button" class="home-chip" aria-label="Buzu taskbar" :title="taskbarUnavailable||`Buzu taskbar · ${taskbarStatus}`" :aria-pressed="taskbarEnabled" :disabled="taskbarDisabled" @click="toggleTaskbar"><IslandIcon name="taskbar"/></button>
       <span class="home-chip-divider" aria-hidden="true"/>
       <button type="button" class="home-chip" aria-label="Open Buzu Studio" title="Buzu Studio · outfits &amp; reactions" @click="dashboard('studio')"><IslandIcon name="studio"/></button>
       <button type="button" class="home-chip" aria-label="Notifications" title="Notifications" @click="chooseTab('inbox')"><IslandIcon name="bell"/><i v-if="inbox?.unread" class="home-chip-dot" aria-hidden="true"/></button>
      </nav>
      <IslandMacros v-if="native&&!privacy&&widgetsActive" @more="dashboard('actions')"/>
     </div>
     <div v-else-if="tab==='answer'&&answerCard" ref="homeContent" class="island-answer-content">
      <section class="voice-answer" aria-live="polite">
       <p class="voice-answer-question" dir="auto"><IslandIcon name="mic"/><span>{{answerCard.question}}</span></p>
       <p class="voice-answer-text" dir="auto">{{answerCard.answer}}</p>
       <div class="voice-answer-actions"><button v-if="answerSaved" type="button" class="text-button" @click="openAnswerInChat">Open in chat</button><button type="button" class="text-button" @click="closeAnswer">Close</button></div>
      </section>
     </div>
     <div v-else-if="tab==='inbox'" ref="homeContent" class="island-inbox-content"><IslandInbox :inbox="inbox" @action="noticeAction" @all="noticeAll" @settings="dashboard('notifications')"/></div>
     <IslandClipboard v-else-if="tab==='clipboard'" @settings="dashboard('privacy')"/>
     <div v-else-if="tab==='settings'" ref="homeContent" class="island-settings-content">
      <div class="island-section-heading">
       <h1>Quick settings</h1>
       <small v-if="ecoActive(snapshot)" id="quick-eco-limit">Eco Mode · 15 FPS</small>
      </div>
      <IslandQuickSettings :settings="settings" :floating-size="floatingSize" :head-only="layout.headOnly" :eco-active="ecoActive(snapshot)" @edit="session.edit" @resize="resizeBuzu" @display="displayBuzu"/>
      <section class="island-sound" aria-label="Voice and interface sound controls">
       <div class="sound-volume">
        <button class="sound-toggle" :aria-pressed="settings.muted" :aria-label="settings.muted?'Unmute Buzu':'Mute Buzu'" :title="settings.muted?'Unmute Buzu':'Mute Buzu'" @click="session.edit('muted',!settings.muted)"><IslandIcon :name="settings.muted?'mute':'sound'"/></button>
        <input id="island-voice-volume" aria-label="Voice volume" :value="settings.island.volume" type="range" min="0" max="100" step="5" @change="session.edit('island.volume',Number(($event.target as HTMLInputElement).value))">
        <output for="island-voice-volume">{{settings.muted?'Muted':`${settings.island.volume}%`}}</output>
       </div>
       <div class="sound-row">
        <label class="sound-interface"><input class="island-switch" type="checkbox" role="switch" :checked="settings.companion.interfaceSounds" @change="session.edit('companion.interfaceSounds',($event.target as HTMLInputElement).checked)"><span>Interface sounds</span></label>
        <button class="sound-preview" :disabled="settings.muted||settings.island.volume===0||speechActive" @click="perform('happy')"><IslandIcon name="play"/> Voice sample</button>
       </div>
      </section>
     </div>
     <SpeechPanel v-else-if="tab==='mic'&&expanded" :status="speechState" :chat-busy="chatBusy" :level="micLevel" :listening="wakePhase==='listening'" @use="voiceToChat" @settings="openSpeechSettings"/>
    </div>
    <footer v-if="privacy||tab==='settings'" class="island-footer">
     <button @click="peek"><IslandIcon name="peek"/>Peek at edge</button>
     <button @click="command('desktop_visibility',{visible:false})"><IslandIcon name="hide"/>Hide Buzu</button>
     <button class="island-dashboard" @click="dashboard()"><IslandIcon name="dashboard"/>All settings</button>
    </footer>
   </div>
   <div v-if="error" class="island-error" role="alert"><button aria-label="Dismiss error" @click="error=''">×</button>{{privacy?'Buzu could not complete that action. Turn Privacy Shield off to see details.':error}}</div>
  </section>
 </main>
</template>
