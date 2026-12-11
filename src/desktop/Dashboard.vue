<script setup lang="ts">
import {computed,defineAsyncComponent,nextTick,onBeforeUnmount,onMounted,ref,watch,watchEffect} from 'vue';
import {invoke} from '@tauri-apps/api/core';
import ModelSettings from '../chat/ModelSettings.vue';
import SpeechSettings from '../speech/SpeechSettings.vue';
import SpeechModels from '../speech/SpeechModels.vue';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import ChatPolicySettings from '../chat/ChatPolicySettings.vue';
import ChatPanel from '../chat/ChatPanel.vue';
import {frameRateOptions,type FrameRateLimit} from '../animation/AnimationController';
import type {FlameExpression} from '../flame/flameDesign';
import {outfitBaseColors} from '../flame/flameOutfitColors';
import {desktopOutfits,expressionNames,activationModes} from './desktopCatalog';
import expressionCatalog from './expressionCatalog.json';
import {useDesktopSession,type SettingsPatch} from './settingsSession';
import {useTaskbarSwitch} from './useTaskbarSwitch';
import {exportSettings,importSettings,changedSettings,backupPreferenceLabels,describePreference} from './settingsBackup';
import {desktopFrameRate,ecoActive} from './desktopState';
import {shortcutFromEvent} from './islandInteraction';
import {dashboardSections,findSections,type DashboardSection} from './dashboardSections';
import PreferenceControl from './PreferenceControl.vue';
import SettingsGroup from './SettingsGroup.vue';
import SurfaceThemeChoices from './SurfaceThemeChoices.vue';
import PlacementControls from './PlacementControls.vue';
import {accessoryOutfits} from '../flame/flameAccessories';
import IslandIcon from './IslandIcon.vue';
import DashboardIcon from './DashboardIcon.vue';
import ContextNotifications from './ContextNotifications.vue';
import ContextIntegrations from './ContextIntegrations.vue';
import McpServers from './McpServers.vue';
import ContextMemory from './ContextMemory.vue';
import AboutYou from './AboutYou.vue';
import PomodoroSettings from './PomodoroSettings.vue';
import CheckinSettings from './CheckinSettings.vue';
import NotificationReactions from './NotificationReactions.vue';
import WidgetSettings from './WidgetSettings.vue';
import UpdateSettings from './UpdateSettings.vue';
import WhatsNew from './WhatsNew.vue';
import SettingsBackup from './SettingsBackup.vue';
import ClipboardSettings from './ClipboardSettings.vue';
import ReportProblem from './ReportProblem.vue';
import {whatsNewDecision} from './whatsNew';
import {appVersion} from 'virtual:buzu-release-notes';
import VoiceAssistant from './VoiceAssistant.vue';
import OnboardingTour from './OnboardingTour.vue';
import {ONBOARDING_VERSION,closedTour,tourSteps,tourTransition,type TourEvent,type TourState} from './onboarding';
import {dockStorageKey,readDockPreferences,updateDockPreferences,type DockTheme} from './dockPreferences';
import ActionCenter from './ActionCenter.vue';
import ComputerTools from './ComputerTools.vue';
import {spectrumStyles,useMediaState} from './mediaClient';
import './surfaceThemes.css';
import './desktopTheme.css';
import './dashboard.css';
import './studioPreview.css';
import '../chat/workspace.css';
import './context.css';
import './actions.css';
const session=useDesktopSession(),{snapshot,ready,error,pending,native}=session;
const StudioPreview=defineAsyncComponent(()=>import('./StudioPreview.vue'));
const ActivityDashboard=defineAsyncComponent(()=>import('./ActivityDashboard.vue'));
const settings=computed(()=>snapshot.value.settings),prefs=computed(()=>settings.value.companion);
watchEffect(()=>{document.documentElement.dataset.theme=settings.value.dashboardTheme;});
const [initialSection, initialChat] = window.location.hash.slice(1).split('/');
const section=ref<DashboardSection>(dashboardSections.some(s=>s.id===initialSection)?initialSection as DashboardSection:'overview'),query=ref(''),search=ref<HTMLInputElement>();
const visitedChat = ref(section.value === 'chat');
// "What's new" after an update: shown on Overview until Got it, or when the
// island bubble opens #whats-new. Always available on the Updates page.
const whatsNewRequested = ref(initialSection === 'whats-new');
const whatsNewCard = computed(() => ready.value && (whatsNewRequested.value || whatsNewDecision({ seen: prefs.value.seenVersion, current: appVersion, onboardingVersion: prefs.value.onboardingVersion }) === 'show'));
function whatsNewDone() {
  whatsNewRequested.value = false;
  if (prefs.value.seenVersion !== appVersion) edit('companion.seenVersion', appVersion);
}
// First-run tour: the companion opens #welcome once; Overview can reopen it.
// Settings links inside it pause it (in memory) behind a Resume pill.
const tour = ref<TourState>(initialSection === 'welcome' ? { phase: 'open', step: 0 } : closedTour);
const requestedChat = ref<{ id: string } | undefined>(initialSection === 'chat' && initialChat ? { id: initialChat } : undefined);
const initialRun = Number(initialChat);
const requestedRun = ref<{ id: number } | undefined>(initialSection==='actions'&&Number.isSafeInteger(initialRun)&&initialRun>0?{id:initialRun}:undefined);
const chatBlocked = computed(() => {
  if (!snapshot.value.visible) return 'Show Buzu to send a message.';
  if (snapshot.value.paused || snapshot.value.suspended) return 'Resume Buzu to send a message.';
  return undefined;
});
const navigationOpen = ref(false);
const main = ref<HTMLElement>();
const searching = computed(() => Boolean(query.value.trim()));
const matches = computed(() => findSections(query.value));
const current = computed(() => dashboardSections.find(item => item.id === section.value)!);
const dockPreferences = ref(readDockPreferences());
const currentOutfit = computed(() => desktopOutfits.find(outfit => outfit.id === settings.value.outfit));
const companionStatus = computed(() => {
  if (snapshot.value.peeked) return 'At the screen edge';
  if (!snapshot.value.visible) return 'Hidden in the tray';
  return snapshot.value.desktop.mode === 'floating' ? 'Floating on your desktop' : 'In the Dynamic Island';
});
const groups: { label: string; sections: DashboardSection[] }[] = [
  { label: 'Companion', sections: ['overview', 'studio', 'layout', 'taskbar', 'activity', 'about', 'behavior', 'profiles'] },
  { label: 'Intelligence', sections: ['chat', 'actions', 'computer-tools', 'models', 'assistant', 'speech-models', 'voice', 'integrations'] },
  { label: 'Preferences', sections: ['appearance', 'notifications', 'performance', 'privacy', 'accessibility'] },
  { label: 'System', sections: ['updates', 'diagnostics'] },
];
const navigation = groups.map(group => ({
  label: group.label,
  items: group.sections.map(id => dashboardSections.find(item => item.id === id)!),
}));
const monitors=ref<{id:string;label:string}[]>([]),recording=ref(false),shortcutHint=ref(''),notice=ref('');
const islandDisplays = computed(() => {
  const selected = settings.value.monitor;
  if (!monitors.value.length) return [{ id: selected ?? '', label: 'Current screen' }];
  if (selected && !monitors.value.some(monitor => monitor.id === selected)) {
    return [...monitors.value, { id: selected, label: 'Disconnected display (using primary)' }];
  }
  return monitors.value;
});
const dockDisplays = computed(() => {
  const entries = [
    { id: 'follow', label: "Follow Buzu's display" },
    { id: 'all', label: 'All displays' },
    ...monitors.value.map(monitor => ({
      id: monitor.id,
      label: monitor.label.replace(/^.*DISPLAY(\d+) · /i, 'Display $1 · '),
    })),
  ];
  const selected = settings.value.taskbar.display;
  if (!entries.some(entry => entry.id === selected)) {
    entries.push({ id: selected, label: 'Disconnected display (using primary)' });
  }
  return entries;
});
const { active:taskbarReplacement, enabled:taskbarEnabled, unavailable:taskbarAvailability, disabled:taskbarDisabled, status:taskbarStatus, toggle:switchTaskbar }=useTaskbarSwitch(session);
const startWithWindows = ref<boolean | null>(null);
const startupBusy = ref(false);
/** Executable Windows starts at sign-in, when it is not this running copy. */
const startupPath = ref('');
const startupHelp = (base: string) => startupPath.value ? `${base} Starts ${startupPath.value}` : base;
const startupDisabled = computed(() => !native || startWithWindows.value === null || startupBusy.value);
const taskbarWindowBehavior = computed(() => {
  const { smartHide, floatOverWindows } = settings.value.taskbar;
  return smartHide ? 'hide' : floatOverWindows ? 'float' : 'reserve';
});
const taskbarWindowChoices = [
  {id:'reserve',label:'Reserve screen space'},
  {id:'float',label:'Float over windows'},
  {id:'hide',label:'Hide when covered'},
];
const taskbarWindowHelp = {
  reserve: 'Maximized apps leave space for the taskbar.',
  float: 'The taskbar sits above apps without shrinking their workspace.',
  hide: 'Stays above normal and maximized windows. Steps aside only for full-screen apps and videos; move the pointer to the screen edge to bring it back.',
};
const backup=ref<SettingsPatch|null>(null),backupError=ref(''),importing=ref(false),fileInput=ref<HTMLInputElement>();
const changes=computed(()=>backup.value?changedSettings(settings.value,backup.value):[]);
const previewView=ref(0),previewHeadOnly=ref(false),previewPaused=ref(false),previewExpression=ref<FlameExpression>('neutral'),previewRequest=ref(0);
const previewRate=computed<FrameRateLimit>(()=>{const rate=desktopFrameRate(snapshot.value);return rate==='unlimited'?30:Math.min(30,rate) as FrameRateLimit;});
function previewReaction(id:string){previewExpression.value=id as FlameExpression;previewRequest.value++;}
let disposed=false,offSection:UnlistenFn|undefined,offDisplays:UnlistenFn|undefined;const urls=new Set<string>();
const rates=frameRateOptions.map(id=>({id,label:id==='unlimited'?'Unlimited':`${id} FPS`}));
const sizes=[{id:160,label:'Small'},{id:220,label:'Medium'},{id:280,label:'Large'}];
const tracking=[{id:'head',label:'Eyes & head'},{id:'eyes',label:'Eyes only'},{id:'off',label:'Off'}];
const cards=[{id:'quiet',label:'Quiet'},{id:'clock',label:'Local time'},{id:'status',label:'Companion status'},{id:'nectar',label:'Next task · Nectar unavailable'},{id:'media',label:'Now playing'}];
const mediaStatus=useMediaState(()=>ready.value&&prefs.value.media.enabled&&!prefs.value.privacy);
const colors=[{id:'#25252b',label:'Midnight'},{id:'#6a2eff',label:'Violet'},{id:'#235b51',label:'Forest'},{id:'#345f9e',label:'Ocean'},{id:'#ad3863',label:'Berry'}];
function edit(path:string,value:unknown){session.edit(path,value);}
async function navigate(id: DashboardSection, focusHeading = true) {
  if (id === 'chat') visitedChat.value = true;
  section.value = id;
  history.replaceState(null, '', `#${id}`);
  query.value = '';
  recording.value = false;
  shortcutHint.value = '';
  notice.value = '';
  navigationOpen.value = false;
  await nextTick();
  if (section.value !== id || searching.value) return;
  main.value?.scrollTo({ top: 0 });
  if (focusHeading) document.getElementById(`heading-${id}`)?.focus({ preventScroll: true });
}
function openFirstResult() {
  if (searching.value && matches.value[0]) void navigate(matches.value[0].id);
}
async function command(name:string,args?:Record<string,unknown>){error.value='';try{if(native)await invoke(name,args);else if(name==='desktop_visibility')session.accept({...snapshot.value,visible:!!args?.visible,peeked:false});else if(name==='desktop_peek')session.accept({...snapshot.value,peeked:!!args?.peeked});else if(name==='desktop_audition')notice.value='Expression previews play on the native Buzu island.';}catch(e){if(!disposed)error.value=String(e);}}
interface WindowsStartupStatus { enabled: boolean; path: string | null; current: boolean; installed?: string | null }
async function updateWindowsStartup(enabled?: boolean) {
  if (!native || startupBusy.value) return;
  startupBusy.value = true;
  if (enabled !== undefined) error.value = '';
  try {
    const status = await invoke<WindowsStartupStatus>('desktop_startup', { enabled });
    if (!disposed) {
      startWithWindows.value = status.enabled;
      // Sign-in starts the installed Buzu; a test copy says so instead of taking over.
      startupPath.value = status.path && !status.current ? (status.installed && status.path.toLowerCase() === status.installed.toLowerCase() ? `the installed Buzu (${status.path}).` : `${status.path}.`) : '';
    }
  } catch (cause) {
    if (!disposed) error.value = String(cause);
  } finally { startupBusy.value = false; }
}
watch([section, ready], ([page, initialized]) => {
  if (initialized && (page === 'overview' || page === 'behavior')) void updateWindowsStartup();
});
function setTaskbarWindowBehavior(value: unknown) {
  if (value === 'hide') {
    edit('taskbar.smartHide', true);
  } else if (value === 'float' || value === 'reserve') {
    void session.update({'taskbar.smartHide':false,'taskbar.floatOverWindows':value==='float'}).catch(()=>{});
  }
}
function setColor(color:string|null){const next={...prefs.value.colors};if(color===null)delete next[settings.value.outfit];else next[settings.value.outfit]=color;edit('companion.colors',next);}
async function chooseMonitor(value:unknown){try{await session.update({monitor:value,'island.offsetX':0,'island.offsetY':12});}catch{/* Session displays the failure. */}}
function keydown(event:KeyboardEvent){
 if(section.value==='chat')return;
 // A shortcut is recorded only while its button has focus: clicking the search
 // box (or anything else) ends recording instead of swallowing every key.
 if(recording.value&&!(document.activeElement as HTMLElement|null)?.closest('.shortcut-recorder'))recording.value=false;
 if(recording.value){event.preventDefault();event.stopPropagation();if(event.key==='Escape'){recording.value=false;return;}if(event.repeat)return;const chord=shortcutFromEvent(event);if(chord){recording.value=false;edit('island.shortcut',chord);shortcutHint.value='';}else shortcutHint.value='Use Ctrl, Alt or Win with a letter, number or F1–F12.';return;}
 if((event.ctrlKey||event.metaKey)&&event.key.toLowerCase()==='k'){event.preventDefault();search.value?.focus();}
 if(event.key==='Escape'&&query.value){query.value='';event.preventDefault();}
}
function download(){const text=exportSettings(settings.value),url=URL.createObjectURL(new Blob([text],{type:'application/json'}));urls.add(url);const link=document.createElement('a');link.href=url;link.download='buzu-settings-v1.json';link.click();setTimeout(()=>{URL.revokeObjectURL(url);urls.delete(url);},0);notice.value='Settings exported. Keys, history, shortcuts and screen positions are excluded.';}
async function readBackup(event:Event){const input=event.target as HTMLInputElement,file=input.files?.[0];backup.value=null;backupError.value='';if(!file)return;try{if(file.size>524288)throw Error('This settings file is larger than 512 KB.');const parsed=importSettings(await file.text());if(!disposed)backup.value=parsed;}catch(e){if(!disposed)backupError.value=String(e);}finally{input.value='';}}
async function applyBackup(){if(!backup.value||importing.value)return;importing.value=true;try{await session.update(backup.value);backup.value=null;notice.value='Your preferences have been restored.';}catch{/* Live state is unchanged on native failure. */}finally{importing.value=false;}}
function blur(){recording.value=false;}
function refreshDockPreferences(event:StorageEvent){
  if(event.key===dockStorageKey||event.key===null)dockPreferences.value=readDockPreferences();
}
function chooseDockTheme(theme:DockTheme){
  error.value='';
  try{dockPreferences.value=updateDockPreferences({theme});}catch(cause){error.value=String(cause);}
}
function toggleDockSuggestions(enabled:unknown){
  error.value='';
  try{dockPreferences.value=updateDockPreferences({suggestions:{...readDockPreferences().suggestions,enabled:enabled===true}});}catch(cause){error.value=String(cause);}
}
function toggleDockContextControls(enabled:unknown){
  error.value='';
  try{dockPreferences.value=updateDockPreferences({contextControls:enabled===true});}catch(cause){error.value=String(cause);}
}
function toggleDockModeWindows(enabled:unknown){
  error.value='';
  try{dockPreferences.value=updateDockPreferences({keepOpenAppsInModes:enabled===true});}catch(cause){error.value=String(cause);}
}
function tourEvent(event: TourEvent) {
  const next = tourTransition(tour.value, event);
  tour.value = next.state;
  if (next.record && prefs.value.onboardingVersion < ONBOARDING_VERSION) edit('companion.onboardingVersion', ONBOARDING_VERSION);
}
const finishTour = () => tourEvent({ type: 'finish' });
function resumeTour() {
  // The tour does not draw over the chat workspace, so return to Overview first.
  if (section.value === 'chat') void navigate('overview', false);
  tourEvent({ type: 'resume' });
}
function tourNavigate(route: string, step: number) {
  tourEvent({ type: 'pause', step });
  openRoute(route);
}
function openRoute(route: string) {
  if (disposed) return;
  if (route === 'whats-new') {
    whatsNewRequested.value = true;
    void navigate('overview', false);
    return;
  }
  if (route === 'welcome') {
    void navigate('overview', false);
    tourEvent({ type: 'open' });
    return;
  }
  const [id, chatId] = route.split('/');
  if (id === 'chat' && chatId) requestedChat.value = { id: chatId };
  if (id === 'actions') {
    const target = Number(chatId);
    requestedRun.value=Number.isSafeInteger(target)&&target>0?{id:target}:undefined;
  }
  if (dashboardSections.some(item => item.id === id)) void navigate(id as DashboardSection);
}
async function refreshDisplays() {
  try {
    const result = await invoke<{id:string;label:string}[]>('desktop_monitors');
    if (!disposed) monitors.value = result;
  } catch (cause) {
    if (!disposed) error.value = String(cause);
  }
}
onMounted(async()=>{window.addEventListener('keydown',keydown);window.addEventListener('blur',blur);window.addEventListener('storage',refreshDockPreferences);if(native){try{const off=await listen<string>('desktop-section',e=>openRoute(e.payload));if(disposed)off();else offSection=off;}catch(e){if(!disposed)error.value=String(e);}}await session.start();});
onMounted(async () => {
  if (!native) return;
  try {
    const stopDisplays = await listen('desktop-displays-changed', refreshDisplays);
    if (disposed) { stopDisplays(); return; }
    offDisplays = stopDisplays;
    await refreshDisplays();
  } catch (cause) {
    if (!disposed) error.value = String(cause);
  }
});
onBeforeUnmount(()=>{disposed=true;offSection?.();offDisplays?.();session.stop();window.removeEventListener('keydown',keydown);window.removeEventListener('blur',blur);window.removeEventListener('storage',refreshDockPreferences);for(const url of urls)URL.revokeObjectURL(url);});
</script>
<template>
 <div v-show="section!=='chat'" class="dashboard" :class="{'reduced-motion':prefs.reducedMotion}" :inert="tour.phase==='open'&&ready">
  <header class="dashboard-toolbar">
   <a class="skip-link" href="#dashboard-main">Skip to settings</a>
   <div class="dashboard-brand"><span class="brand-spark" aria-hidden="true">✦</span><span>Buzu</span><small>Settings</small></div>
   <label class="dashboard-search">
    <DashboardIcon name="search"/>
    <input ref="search" v-model="query" type="search" placeholder="Find a setting" aria-label="Find a setting" @keydown.enter.prevent="openFirstResult"
     @input="navigationOpen=false;main?.scrollTo({top:0})">
    <kbd v-if="!query">Ctrl K</kbd>
   </label>
   <div class="dashboard-toolbar-actions">
    <span class="save-status" role="status"><DashboardIcon v-if="ready&&!pending" name="check"/>{{!ready?'Connecting…':pending?'Saving…':'Saved on this device'}}</span>
    <button class="privacy-pill" :aria-pressed="prefs.privacy" :disabled="!ready" aria-label="Privacy Shield" title="Privacy Shield"
     @click="edit('companion.privacy',!prefs.privacy)"><DashboardIcon name="privacy"/><span>{{prefs.privacy?'Privacy on':'Privacy Shield'}}</span></button>
    <button class="dashboard-nav-toggle" type="button" :aria-expanded="navigationOpen" aria-controls="dashboard-navigation"
     :aria-label="navigationOpen?'Close settings sections':'Open settings sections'" @click="navigationOpen=!navigationOpen"><DashboardIcon name="menu"/></button>
   </div>
  </header>
  <aside class="dashboard-sidebar">
   <nav id="dashboard-navigation" aria-label="Dashboard sections" :class="{open:navigationOpen}">
    <div v-for="group in navigation" :key="group.label" class="dashboard-nav-group">
     <p>{{group.label}}</p>
     <button v-for="item in group.items" :key="item.id" :title="item.title" :aria-current="!searching&&section===item.id?'page':undefined" @click="navigate(item.id)">
      <DashboardIcon :name="item.id"/><span>{{item.title}}</span>
     </button>
    </div>
   </nav>
   <div class="sidebar-bottom" :class="{open:navigationOpen}"><button @click="command('desktop_visibility',{visible:true})"><DashboardIcon name="show"/>Show Buzu</button></div>
  </aside>
  <main id="dashboard-main" ref="main" class="dashboard-main" tabindex="-1">
   <div v-if="!native" class="preview-banner">Browser preview. Native window controls are available in the Windows app.</div>
   <div v-if="error" role="alert" class="dashboard-alert"><span>{{prefs.privacy?'The action failed. Turn Privacy Shield off to see details.':error}}</span><button aria-label="Dismiss error" @click="error=''">×</button></div>
   <p v-if="notice" role="status" class="dashboard-notice">{{notice}}</p>
   <div class="dashboard-body" :inert="!ready">
    <section v-if="searching" aria-labelledby="settings-search-heading">
     <header class="section-title">
      <span class="section-icon"><DashboardIcon name="search"/></span>
      <div><h1 id="settings-search-heading">Search settings</h1><p role="status">{{matches.length}} {{matches.length===1?'section matches':'sections match'}} “{{query.trim()}}”</p></div>
     </header>
     <div v-if="matches.length" class="settings-search-results">
      <button v-for="result in matches" :key="result.id" @click="navigate(result.id)">
       <DashboardIcon :name="result.id"/><span><strong>{{result.title}}</strong><small>{{result.description}}</small></span><DashboardIcon name="chevron"/>
      </button>
     </div>
     <div v-else class="empty-search"><p>Try “outfit”, “shortcut”, “volume” or “privacy”.</p><button @click="query='';search?.focus()">Clear search</button></div>
    </section>
    <section v-else :key="current.id" class="dashboard-section" :aria-labelledby="`heading-${current.id}`">
     <header class="section-title">
      <span class="section-icon"><DashboardIcon :name="current.id"/></span>
      <div><h1 :id="`heading-${current.id}`" tabindex="-1">{{current.title}}</h1><p>{{current.description}}</p></div>
     </header>
     <template v-if="current.id==='overview'">
      <WhatsNew v-if="whatsNewCard" acknowledge @done="whatsNewDone"/>
      <div class="overview-grid">
      <section class="companion-overview" aria-labelledby="overview-companion">
       <div class="overview-identity">
       <div :key="companionStatus" class="overview-art" :class="{ 'is-hidden': !snapshot.visible && !snapshot.peeked }" aria-hidden="true">
        <img :src="`/wardrobe-thumbnails/${currentOutfit?.id??'bare'}.png`" alt="" width="112" height="160">
       </div>
       <div class="overview-copy">
        <h2 id="overview-companion">Buzu</h2>
        <span class="overview-status" role="status"><span class="local-dot" :class="{quiet:!snapshot.visible||snapshot.peeked}"/>{{companionStatus}}</span>
       </div>
       </div>
       <div class="button-row overview-actions">
        <button class="primary" @click="command('desktop_visibility',{visible:true})">Show Buzu</button>
        <button @click="command('desktop_peek',{peeked:true})">Peek at edge</button>
        <button @click="command('desktop_visibility',{visible:false})">Hide to tray</button>
       </div>
      </section>
      <section class="overview-setup" aria-labelledby="overview-setup-heading">
       <h2 id="overview-setup-heading">Your setup</h2>
       <div class="overview-facts">
        <button @click="navigate('studio')"><DashboardIcon name="studio"/><span>Outfit</span><strong>{{currentOutfit?.label}}</strong><DashboardIcon name="chevron"/></button>
        <button @click="navigate('performance')"><DashboardIcon name="performance"/><span>Drawing limit</span><strong>{{desktopFrameRate(snapshot)==='unlimited'?'Unlimited':`${desktopFrameRate(snapshot)} FPS`}}</strong><DashboardIcon name="chevron"/></button>
        <button @click="navigate('layout')"><DashboardIcon name="layout"/><span>Island shortcut</span><kbd>{{settings.island.shortcut}}</kbd><DashboardIcon name="chevron"/></button>
       </div>
       <PreferenceControl label="Start Buzu with Windows" :help="startupHelp('Open Buzu when you sign in.')"
        :value="startWithWindows" :disabled="startupDisabled" @change="updateWindowsStartup($event === true)"/>
      </section>
      </div>
      <section class="overview-intelligence" aria-labelledby="overview-intelligence-heading">
       <h2 id="overview-intelligence-heading">Intelligence</h2>
       <div class="overview-links">
        <button @click="navigate('models')">
         <DashboardIcon name="models"/><span><strong>AI Models</strong><small>Choose what powers replies</small></span><DashboardIcon name="chevron"/>
        </button>
        <button @click="navigate('voice')">
         <DashboardIcon name="voice"/><span><strong>Voice &amp; Audio</strong><small>Set up your microphone and shortcut</small></span><DashboardIcon name="chevron"/>
        </button>
        <button @click="tourEvent({type:'open'})">
         <DashboardIcon name="overview"/><span><strong>Show the tour again</strong><small>A quick walk through what Buzu can do</small></span><DashboardIcon name="chevron"/>
        </button>
       </div>
      </section>
     </template>
     <template v-else-if="current.id==='studio'">
      <div class="studio-workbench">
       <aside class="studio-live-panel" aria-label="Live Buzu preview">
        <div class="studio-preview-heading"><strong>{{snapshot.paused||previewPaused?'Paused preview':'Live preview'}}</strong><span>Sound off</span></div>
        <StudioPreview v-if="!prefs.privacy" :outfit="settings.outfit" :accessory="settings.desktop.accessories[settings.outfit]" :color="prefs.colors[settings.outfit]" :view="previewView" :head-only="previewHeadOnly" :expression="previewExpression" :request="previewRequest" :fps="previewRate" :paused="snapshot.paused||snapshot.suspended||previewPaused" :idle-motion="prefs.idleMotion" :reduced-motion="prefs.reducedMotion"/>
        <div v-else class="studio-private-preview"><IslandIcon name="shield"/><p>Privacy Shield is on.</p></div>
        <div class="studio-preview-views" role="group" aria-label="Preview view"><button :aria-pressed="previewView===0" @click="previewView=0">Front</button><button :aria-pressed="previewView===180" @click="previewView=180">Back</button><button :aria-pressed="previewHeadOnly" @click="previewHeadOnly=!previewHeadOnly">Head only</button></div>
        <div class="studio-preview-actions"><button :disabled="snapshot.paused||prefs.privacy" :aria-pressed="previewPaused" @click="previewPaused=!previewPaused">{{previewPaused?'Resume preview':'Pause preview'}}</button><button :disabled="prefs.privacy" @click="previewReaction('neutral')">Reset pose</button></div>
        <p>The live preview is silent. Your island keeps its own synchronized voice.</p>
       </aside>
       <div class="studio-controls">
       <SettingsGroup title="Wardrobe" icon="studio"><p class="group-intro">Pick a look. Gallery images show the original colors; your saved color appears in the live preview.</p>
        <div class="outfit-gallery" role="group" aria-label="Choose Buzu's outfit"><button v-for="outfit in desktopOutfits" :key="outfit.id" :aria-pressed="settings.outfit===outfit.id" @click="edit('outfit',outfit.id)"><img :src="`/wardrobe-thumbnails/${outfit.id}.png`" alt="" width="112" height="160" loading="lazy"><span>{{outfit.label}}</span></button></div>
       <template v-if="settings.outfit!=='bare'"><PreferenceControl label="Fabric color" help="Gold, skin, eyes and signature accessories keep their original colors." kind="color" :value="prefs.colors[settings.outfit]??outfitBaseColors[settings.outfit]" @change="setColor($event as string)"/>
        <div class="palette-row"><button v-for="color in colors" :key="color.id" :title="color.label" :aria-label="color.label" :aria-pressed="prefs.colors[settings.outfit]===color.id" :style="{'--swatch':color.id}" @click="setColor(color.id)"><span/></button><button class="reset-color" @click="setColor(null)">Default color</button><small>{{prefs.colors[settings.outfit]?'Custom color saved for this outfit':'Original outfit colors'}}</small></div></template>

      <PreferenceControl label="Optional headwear" help="Use the original glasses or headphones with compatible outfits. Complete hats, masks and goggles keep their own outfit fit." kind="select" :disabled="!accessoryOutfits.includes(settings.outfit)" :value="settings.desktop.accessories[settings.outfit]??'default'" :options="[{id:'default',label:'Outfit default'},{id:'none',label:'No optional headwear'},{id:'headphones',label:'Headphones'},{id:'glasses',label:'Round glasses'}]" @change="edit('desktop.accessories',{...settings.desktop.accessories,[settings.outfit]:$event})"/>
       </SettingsGroup>
       <SettingsGroup title="A Buzu moment" icon="behavior"><p class="group-intro">Try a reaction right here.</p><div class="dashboard-expressions"><button v-for="entry in expressionCatalog" :key="entry.id" :aria-pressed="previewExpression===entry.id" :disabled="prefs.privacy||snapshot.suspended" @click="previewReaction(entry.id)">{{expressionNames[entry.id as FlameExpression]}}</button></div><div class="button-row"><button :disabled="prefs.privacy||!snapshot.visible||snapshot.peeked||snapshot.paused||snapshot.suspended" @click="command('desktop_audition',{id:previewExpression})">Play this reaction on the island</button></div></SettingsGroup>
       <SettingsGroup title="Companion display" icon="layout"><PreferenceControl label="Buzu size" help="Changes Buzu on the island. The preview above keeps its own viewing size." kind="select" :value="settings.width" :options="sizes" @change="edit('width',Number($event))"/><PreferenceControl label="Head only when floating" help="The docked island shows the head. A floating companion uses this choice; the Studio preview has its own viewing controls." :value="settings.headOnly" @change="edit('headOnly',$event)"/></SettingsGroup>

       </div>
      </div>
     </template>
     <template v-else-if="current.id==='layout'">
      <SettingsGroup title="Appearance" icon="layout">
       <SurfaceThemeChoices label="Island theme" :value="settings.island.theme" @select="edit('island.theme',$event)"/>
      </SettingsGroup>
      <PlacementControls :snapshot="snapshot" :native="native" section="layout" @edit="edit" @command="command"/>
      <SettingsGroup title="Opening the island" icon="layout"><PreferenceControl label="Open with" kind="select" :value="settings.island.activation" :options="activationModes" @change="edit('island.activation',$event)"/>
       <div class="preference-row"><div class="preference-copy"><span>Global shortcut</span><p>Available from any app. Set the recording shortcut in Voice &amp; Audio.</p></div><button class="shortcut-recorder" :class="{recording}" :aria-pressed="recording" @click="recording=!recording" @blur="recording=false">{{recording?'Press a shortcut…':settings.island.shortcut}}</button></div>
       <p v-if="recording||shortcutHint" class="inline-note">{{shortcutHint||'Use Ctrl, Alt or Win with a letter, number or F1–F12. Esc cancels.'}}</p><p v-if="native&&!snapshot.shortcutAvailable" class="inline-note warning">This shortcut is reserved. Choose another; the tray and click controls remain available.</p>
      </SettingsGroup>
      <SettingsGroup title="Shape & placement" icon="layout"><PreferenceControl label="Maximum compact width" help="The island stays small when idle and uses more room for media and reminders." kind="range" :value="settings.island.width" :min="224" :max="360" :step="4" @change="edit('island.width',$event)"/><PreferenceControl label="Corners" kind="select" :value="settings.island.shape" :options="[{id:'capsule',label:'Capsule'},{id:'rounded',label:'Soft corners'}]" @change="edit('island.shape',$event)"/>
       <PreferenceControl label="Selected screen" help="Buzu returns to this screen when it reconnects." kind="select" :value="settings.monitor" :options="islandDisplays" @change="chooseMonitor"/>
       <div class="preference-row"><div class="preference-copy"><span>Island position</span><p>Return to the top center of the selected work area.</p></div><button @click="session.update({'island.offsetX':0,'island.offsetY':12}).catch(()=>{})">Center island</button></div>
       <div class="position-controls"><label>Horizontal offset <input type="number" :value="settings.island.offsetX" min="-16000" max="16000" @change="edit('island.offsetX',Number(($event.target as HTMLInputElement).value))"></label><label>Distance from top <input type="number" :value="settings.island.offsetY" min="0" max="8000" @change="edit('island.offsetY',Number(($event.target as HTMLInputElement).value))"></label></div>
       <PreferenceControl label="Peek edge" help="Peek keeps a small return tab inside the screen's usable area. Your island position is preserved." kind="select" :value="prefs.peekEdge" :options="[{id:'left',label:'Left edge'},{id:'right',label:'Right edge'}]" @change="edit('companion.peekEdge',$event)"/><div class="button-row"><button @click="command('desktop_peek',{peeked:true})">Peek now</button><button @click="command('desktop_visibility',{visible:true})">Return to island</button></div>
      </SettingsGroup><p class="inline-note">One companion on your selected screen. Text chat and on-demand voice input are available. Nectar remains an optional future connection.</p>
     </template>
     <ActivityDashboard v-else-if="current.id==='activity'" :native="native" :privacy="prefs.privacy" @integrations="navigate('integrations')"/>
     <template v-else-if="current.id==='taskbar'">
      <section class="taskbar-power" aria-labelledby="taskbar-power-title" :data-active="taskbarEnabled">
       <span class="taskbar-power-icon" aria-hidden="true"><DashboardIcon name="taskbar"/></span>
       <div class="taskbar-power-copy">
        <h2 id="taskbar-power-title">Buzu taskbar</h2>
        <p id="taskbar-power-description">
         <template v-if="taskbarReplacement">Press <kbd>Ctrl + Alt + Shift + F11</kbd> to bring back the Windows taskbar.</template>
         <template v-else>{{taskbarAvailability || (taskbarEnabled ? 'Buzu will try to restore the saved taskbar when it starts.' : 'Replace the Windows taskbar and keep this choice after Buzu restarts.')}}</template>
        </p>
       </div>
       <div class="taskbar-power-control">
        <span role="status">{{taskbarStatus}}</span>
        <button class="switch" type="button" role="switch" aria-labelledby="taskbar-power-title"
         aria-describedby="taskbar-power-description" :aria-checked="taskbarEnabled"
         :disabled="taskbarDisabled" @click="switchTaskbar"><span/></button>
       </div>
      </section>
      <SettingsGroup title="Layout" icon="layout">
       <PreferenceControl label="Size" kind="range" :min="60" :max="120" :step="5" unit="%" :value="settings.taskbar.scale" @change="edit('taskbar.scale',$event)"/>
       <PreferenceControl label="Screen edge" kind="select" :value="settings.taskbar.edge" :options="[{id:'bottom',label:'Bottom'},{id:'left',label:'Left'},{id:'right',label:'Right'}]" :disabled="!native" @change="edit('taskbar.edge',$event)"/>
       <PreferenceControl label="Displays" kind="select" :value="settings.taskbar.display" :options="dockDisplays" :disabled="!native" @change="edit('taskbar.display',$event)"/>
       <PreferenceControl label="Window behavior" kind="select" :value="taskbarWindowBehavior" :options="taskbarWindowChoices"
        :help="taskbarWindowHelp[taskbarWindowBehavior]" :disabled="!native" @change="setTaskbarWindowBehavior"/>
      </SettingsGroup>
      <SettingsGroup title="Theme" icon="appearance">
       <SurfaceThemeChoices label="Taskbar theme" :value="dockPreferences.theme" @select="chooseDockTheme"/>
      </SettingsGroup>
      <details class="taskbar-more settings-group">
       <summary><DashboardIcon name="chevron"/>More options</summary>
       <div class="settings-group-body">
        <PreferenceControl label="Keep open apps in all modes" help="Show running apps alongside shortcuts for the current mode or working set." :value="dockPreferences.keepOpenAppsInModes" :disabled="!native" @change="toggleDockModeWindows"/>
        <PreferenceControl label="Genie animation" help="Fold a window into its icon when you minimize it." :value="settings.taskbar.genieMinimize" :disabled="!native" @change="edit('taskbar.genieMinimize',$event)"/>
        <PreferenceControl label="App suggestions" help="Suggest apps and shortcuts based on your active app." :value="dockPreferences.suggestions.enabled" :disabled="!native" @change="toggleDockSuggestions"/>
        <PreferenceControl label="Focus and playback controls" help="Show a shortcut for the running focus timer or current media." :value="dockPreferences.contextControls" :disabled="!native" @change="toggleDockContextControls"/>
       </div>
      </details>
     </template>
     <template v-else-if="current.id==='profiles'||current.id==='diagnostics'"><ReportProblem v-if="current.id==='diagnostics'" :snapshot="snapshot" :native="native"/><PlacementControls :snapshot="snapshot" :native="native" :section="current.id" @edit="edit" @command="command"/></template>
     <template v-else-if="current.id==='about'">
      <p v-if="prefs.privacy" class="inline-note">Turn Privacy Shield off to see or change what Buzu knows about you.</p>
      <AboutYou v-else-if="ready"/>
      <SettingsGroup title="Greeting" icon="about"><PreferenceControl label="Greet me when I sign in" help="When you start Buzu, sign in or unlock Windows, the island shows a short hello (Good morning, Good evening, Still up?) with your name, and Happy birthday once on your day. At most once every 30 minutes, without sound, and never during Privacy Shield, Peek or while Buzu is hidden or paused." :value="prefs.greet" @change="edit('companion.greet',$event)"/></SettingsGroup>
     </template>
     <template v-else-if="current.id==='behavior'">
      <SettingsGroup title="Startup" icon="updates">
       <PreferenceControl label="Start Buzu with Windows" :help="startupHelp('Open Buzu when you sign in to Windows.')"
        :value="startWithWindows" :disabled="startupDisabled" @change="updateWindowsStartup($event === true)"/>
      </SettingsGroup>
      <SettingsGroup title="His response to you" icon="behavior"><PreferenceControl label="Personality" help="Controls optional cursor-approach reactions and occasional conversation sounds. Quiet keeps conversation acknowledgments silent; direct clicks and dragging keep their behavior." kind="select" :value="prefs.personality" :options="[{id:'quiet',label:'Quiet'},{id:'balanced',label:'Balanced'},{id:'playful',label:'Playful'}]" @change="edit('companion.personality',$event)"/><PreferenceControl label="Mouse tracking" help="Follows your pointer outside the island too." kind="select" :value="settings.island.tracking" :options="tracking" @change="edit('island.tracking',$event)"/><PreferenceControl label="Natural standing motion" help="Controls gentle body breathing and head bob. It does not pause flame, blinking or expressions." :value="prefs.idleMotion" @change="edit('companion.idleMotion',$event)"/><PreferenceControl label="Mood follows time and battery" help="Sleepy late at night (11 PM–5 AM), bright in the morning (6–11 AM), calm in the evening, tired when the battery is at 20% or less, with one happy moment when you plug in. Uses existing expressions, stays silent except that charging moment (never in Quiet), and pauses with Privacy Shield, Peek and hiding. Clicks, dragging and conversations always take over." :value="prefs.mood" @change="edit('companion.mood',$event)"/></SettingsGroup><p class="future-note">Besides the optional mood above, no unsolicited autonomous reactions are added. Contextual reactions will use real events from future integrations.</p>
     </template>
     <template v-else-if="current.id==='assistant'"><VoiceAssistant :privacy="prefs.privacy" @speech="navigate('voice')"/></template>
     <template v-else-if="current.id==='speech-models'"><SpeechModels/></template>
     <template v-else-if="current.id==='voice'">
      <SettingsGroup title="Interface" icon="layout"><PreferenceControl label="Peek sounds" help="A soft sound when Buzu tucks into or returns from the edge. Respects mute, voice volume and Privacy Shield." :value="prefs.interfaceSounds" @change="edit('companion.interfaceSounds',$event)"/></SettingsGroup>
      <SettingsGroup title="Buzu Language" icon="voice"><PreferenceControl label="Mute Buzu" :value="settings.muted" @change="edit('muted',$event)"/><PreferenceControl label="Voice volume" help="Changes output volume only. Mouth synchronization and recordings stay unchanged." kind="range" :value="settings.island.volume" :min="0" :max="100" :step="5" @change="edit('island.volume',$event)"/><div class="button-row"><button :disabled="prefs.privacy||!snapshot.visible||snapshot.peeked||snapshot.paused" @click="command('desktop_audition',{id:'happy'})">Try a happy reaction</button></div></SettingsGroup><SpeechSettings @models="navigate('speech-models')"/>
     </template>
     <template v-else-if="current.id==='notifications'">
      <p v-if="prefs.privacy" class="group-intro">Turn Privacy Shield off to open the inbox and manage reminders.</p>
      <ContextNotifications v-else-if="ready"/>
      <PomodoroSettings v-if="ready&&!prefs.privacy"/>
      <CheckinSettings v-if="ready&&!prefs.privacy"/>
      <NotificationReactions v-if="ready"/>
      <WidgetSettings v-if="ready&&!prefs.privacy" :prefs="prefs" @edit="edit"/>
      <SettingsGroup title="Beside Buzu" icon="notifications"><PreferenceControl label="Compact card" help="One card at a time. Selecting a card never expands the island." kind="select" :value="prefs.card" :options="cards" @change="edit('companion.card',$event)"/></SettingsGroup>
      <SettingsGroup title="Media &amp; spectrum" icon="voice">
        <PreferenceControl label="Follow Windows playback" help="Show the current media session in the island and offer playback controls." :value="prefs.media.enabled" @change="edit('companion.media',{...prefs.media,enabled:$event})"/>
        <PreferenceControl label="Audio spectrum" help="Visualize Windows audio, including players without media controls." :disabled="!prefs.media.enabled" :value="prefs.media.spectrum" @change="edit('companion.media',{...prefs.media,spectrum:$event})"/>
        <PreferenceControl label="Spectrum style" kind="select" :disabled="!prefs.media.enabled||!prefs.media.spectrum" :value="prefs.media.style" :options="spectrumStyles" @change="edit('companion.media',{...prefs.media,style:$event})"/>
        <PreferenceControl label="Headphones while listening" help="Use Buzu’s headphones on compatible outfits with default headwear." :disabled="!prefs.media.enabled" :value="prefs.media.headphones" @change="edit('companion.media',{...prefs.media,headphones:$event})"/>
        <p v-if="mediaStatus?.unavailable||mediaStatus?.spectrum==='unavailable'" class="inline-note">Windows could not start {{mediaStatus.unavailable?'media controls':'the audio spectrum'}}.</p>
      </SettingsGroup>
     </template>
     <template v-else-if="current.id==='performance'">
      <SettingsGroup title="Drawing & energy" icon="performance"><PreferenceControl label="Drawing limit" help="The device and screen determine the maximum delivered rate." kind="select" :value="settings.fps" :options="rates" @change="edit('fps',$event==='unlimited'?'unlimited':Number($event))"/><PreferenceControl label="Eco Mode" help="Opt in to 15 FPS drawing and movement-driven tracking at up to 15 updates/sec. Artwork, resolution and voice synchronization stay intact." :value="prefs.eco" @change="edit('companion.eco',$event)"/><PreferenceControl label="Eco on battery" help="Activates Eco when Windows reports battery power. Your chosen drawing limit returns on AC power." :value="prefs.ecoOnBattery" @change="edit('companion.ecoOnBattery',$event)"/><p class="inline-note">{{ecoActive(snapshot)?'Eco is active.':'Eco is inactive.'}} Effective limit: {{desktopFrameRate(snapshot)}}{{desktopFrameRate(snapshot)==='unlimited'?'':' FPS'}}. {{snapshot.onBattery?'Windows reports battery power.':'No battery-power state is reported.'}}</p></SettingsGroup>
      <ChatPolicySettings mode="runtime"/>
      <SettingsGroup title="When Buzu is away" icon="performance"><p class="group-intro">Hidden, Peek and suspended states pause character work and desktop tracking. Closing the dashboard releases its preview.</p><p class="group-intro">Resource use varies by device and activity. The local model is not loaded during character-only idle.</p></SettingsGroup>
     </template>
     <template v-else-if="current.id==='privacy'">
      <SettingsGroup title="Privacy Shield" icon="privacy"><PreferenceControl label="Hide personal context" help="Hides contextual text, silences Buzu and stops active chat, voice and computer actions." :value="prefs.privacy" @change="edit('companion.privacy',$event)"/></SettingsGroup>
      <ChatPolicySettings mode="retention"/>
      <ContextMemory v-if="ready&&!prefs.privacy"/>
      <ClipboardSettings v-if="native"/>
      <SettingsBackup v-if="native" :settings="settings" :pending="pending" :privacy="prefs.privacy" :update="session.update"/>
      <SettingsGroup v-else title="Backup & restore" icon="privacy"><p class="group-intro">Browser preview: move appearance and behavior preferences only. The Windows app backs up everything to a file.</p><div class="button-row"><button @click="download">Export settings</button><button @click="fileInput?.click()">Import settings</button><input ref="fileInput" class="visually-hidden" type="file" accept="application/json,.json" aria-label="Choose settings file" @change="readBackup"></div>
       <p v-if="backupError" role="alert" class="inline-note warning">{{backupError}}</p>
       <div v-if="backup" class="import-preview"><h3>Review your changes</h3><p>{{changes.length?`${changes.length} preferences will change.`:'These preferences already match.'}} Your current screen and shortcut stay in place.</p><ul><li v-for="[key,value] in changes" :key="key"><span>{{backupPreferenceLabels[key]}}</span><code>{{describePreference(value)}}</code></li></ul><div class="button-row"><button class="primary" :disabled="importing||pending>0||!changes.length" @click="applyBackup">{{importing?'Restoring…':'Apply settings'}}</button><button :disabled="importing" @click="backup=null">Cancel</button></div></div>
      </SettingsGroup>
     </template>
     <template v-else-if="current.id==='appearance'">
      <SettingsGroup title="Dashboard theme" icon="appearance">
       <SurfaceThemeChoices label="Dashboard theme" :value="settings.dashboardTheme" @select="edit('dashboardTheme',$event)"/>
      </SettingsGroup>
     </template>
     <template v-else-if="current.id==='accessibility'">
      <SettingsGroup title="Motion & keyboard" icon="accessibility"><PreferenceControl label="Reduce motion" help="Use readable static character poses and instant island transitions. When off, the Windows reduced-motion preference still applies." :value="prefs.reducedMotion" @change="edit('companion.reducedMotion',$event)"/><div class="shortcut-list"><p><kbd>Ctrl K</kbd> Find a setting</p><p><kbd>Tab</kbd> Move between controls</p><p><kbd>Esc</kbd> Cancel shortcut recording, clear search or collapse the island</p><p><kbd>{{settings.island.shortcut}}</kbd> Open or return to the island</p></div></SettingsGroup><p class="future-note">English is the product's initial language. Arabic localization and RTL support follow later.</p>
     </template>
     <template v-else-if="current.id==='models'"><ModelSettings v-if="!prefs.privacy"/><p v-else>Turn Privacy Shield off to configure models.</p></template>
     <template v-else-if="current.id==='integrations'">
      <p v-if="prefs.privacy" class="group-intro">Turn Privacy Shield off to manage context sources.</p>
      <template v-else-if="ready"><McpServers v-if="native"/><ContextIntegrations/></template>
     </template>
     <template v-else-if="current.id==='actions'">
      <p v-if="prefs.privacy" class="group-intro">Turn Privacy Shield off to view recipes and activity.</p>
      <ActionCenter v-else-if="ready" :requested-run="requestedRun" @integrations="navigate('integrations')" @computer="navigate('computer-tools')"/>
     </template>
     <template v-else-if="current.id==='computer-tools'">
      <p v-if="prefs.privacy||snapshot.suspended" class="group-intro">Computer Tools is paused.</p>
      <ComputerTools v-else-if="ready" @review="id=>openRoute(`actions/${id}`)" @chat="id=>openRoute(`chat/${id}`)"/>
     </template>
     <template v-else-if="current.id==='updates'"><UpdateSettings :enabled="prefs.autoUpdate" @edit="edit"/><WhatsNew/></template>
    </section>
   </div>
  </main>
 </div>
 <div v-if="ready&&tour.phase==='paused'" class="tour-resume" role="region" aria-label="Paused tour">
  <button type="button" class="tour-resume-main" @click="resumeTour">Resume tour · step {{tour.step+1}} of {{tourSteps.length}}</button>
  <button type="button" class="tour-resume-close" aria-label="End tour" title="End tour" @click="finishTour">×</button>
 </div>
 <OnboardingTour v-if="ready&&tour.phase==='open'&&section!=='chat'" :start="tour.step" :prefs="prefs" :native="native" :paused="snapshot.paused||snapshot.suspended" :fps="previewRate"
  :outfit="settings.outfit" :accessory="settings.desktop.accessories[settings.outfit]" :island-shortcut="settings.island.shortcut"
  :taskbar="{enabled:taskbarEnabled,active:taskbarReplacement,disabled:taskbarDisabled,status:taskbarStatus,unavailable:taskbarAvailability}"
  :startup="{enabled:startWithWindows,disabled:startupDisabled}"
  @edit="edit" @navigate="tourNavigate" @taskbar="switchTaskbar" @startup="updateWindowsStartup" @finish="finishTour"/>
 <ChatPanel v-if="ready&&visitedChat&&!prefs.privacy" v-show="section==='chat'" workspace :active="section==='chat'" :inert="section!=='chat'"
  :requested-chat="requestedChat" :blocked-reason="chatBlocked" @models="navigate('models')" @settings="navigate('overview')"/>
 <main v-if="section==='chat'&&(!ready||prefs.privacy)" class="workspace-gate">
  <template v-if="prefs.privacy">
   <DashboardIcon name="privacy"/><h1>Privacy Shield is on</h1>
   <p>Turn it off in Privacy &amp; Data to see your conversations.</p>
   <button @click="navigate('privacy')">Open Privacy &amp; Data</button>
  </template>
  <template v-else><p role="status">{{error||'Connecting to Buzu…'}}</p><button v-if="error" @click="navigate('overview')">Open settings</button></template>
 </main>
</template>
