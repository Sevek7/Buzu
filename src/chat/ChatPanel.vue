<script setup lang="ts">
import McpCard from './McpCard.vue';
import type { VoiceReply } from '../desktop/voiceReply';
import {renderMarkdown,handleMarkdownClick} from './markdown';
import './markdown.css';
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import DashboardIcon from '../desktop/DashboardIcon.vue';
import AskBuzu from './AskBuzu.vue';
import ConversationRail from './ConversationRail.vue';
import { ChatRequest, EXPLAIN_TEXT, VOICE_DAYS, explainCancelled, nativeChat, providerNames, splitHistory, type Conversation, type ModelChoice, type Models, type Summary } from './chatClient';
import ModelSettings from './ModelSettings.vue';
import localModels from './localModels.json';
import './chat.css';

const props = withDefaults(defineProps<{
  active?: boolean;
  workspace?: boolean;
  requestedChat?: { id: string };
  blockedReason?: string;
  prefill?: { id: string; text: string; send?: boolean; explain?: boolean } | null;
}>(), { active: true, prefill: null });
const emit = defineEmits<{ busy: [value: boolean]; prefillUsed: []; expand: [id?: string]; models: []; settings: []; voiceReply: [reply: VoiceReply] }>();
/** A voice request's answer is reported to the island, which decides where it shows. */
let voiceTurn: { conversationId: string; question: string } | null = null;

const draft = ref('');
const history = ref<Summary[]>([]);
const conversation = ref<Conversation>();
const models = ref<Models>();
const installed = ref<string[]>([]);
const modelKey = ref('');
const busy = ref(false);
const error = ref('');
const initialLoad = ref(true);
const opening = ref(false);
const showModels = ref(false);
const showAsk = ref(false);
const deletePending = ref(false);
const renaming = ref(false);
const editing = ref(false);
const newTitle = ref('');
const thread = ref<HTMLElement>();
const textInput = ref<HTMLTextAreaElement>();
const titleInput = ref<HTMLInputElement>();
const rail = ref<InstanceType<typeof ConversationRail>>();
const cleanups: UnlistenFn[] = [];
const drafts = new Map<string, string>();
let disposed = false;
let selection = 0;
let historyGeneration = 0;
let modelGeneration = 0;
let follow = true;
let scrollQueued = false;
let lastPreparation = -Infinity;

const defaultProfile = computed(() => models.value?.profiles.find(profile => profile.id === models.value?.selected));
const nextDefaultLabel = computed(() => defaultProfile.value?.model ? `Default · ${defaultProfile.value.model}` : 'Default model');
type ModelOption = { key: string; label: string; choice: ModelChoice };
const modelGroups = computed(() => {
  const local: ModelOption[] = localModels
    .filter(offer => installed.value.includes(offer.id))
    .map(offer => ({ key: 'local/' + offer.id, label: offer.label, choice: { provider: 'local', model: offer.id } }));
  const configuredLocal = models.value?.profiles.find(profile => profile.id === 'local' && profile.model.trim());
  if (configuredLocal && (!local.some(option => option.choice.model === configuredLocal.model)
    || configuredLocal.endpoint.replace(/\/$/, '') !== 'http://127.0.0.1:11435')) {
    local.unshift({ key: 'local', label: configuredLocal.model + ' (configured)', choice: { provider: 'local' } });
  }
  const cloud: ModelOption[] = (models.value?.profiles ?? [])
    .filter(profile => profile.id !== 'local' && profile.hasKey && profile.cloudConsent && profile.model.trim())
    .map(profile => ({ key: profile.id, label: `${providerNames[profile.id]} · ${profile.model}`, choice: { provider: profile.id } }));
  return [{ name: 'On this device', options: local }, { name: 'Cloud connections', options: cloud }];
});
const override = computed(() => modelGroups.value.flatMap(group => group.options).find(option => option.key === modelKey.value));
const nextProvider = computed(() => override.value?.choice.provider ?? defaultProfile.value?.id);
const nextModel = computed(() => override.value?.choice.model ?? models.value?.profiles.find(profile => profile.id === nextProvider.value)?.model);
const modelAvailable = computed(() => !props.workspace || (!modelKey.value || !!override.value));
const retained = computed(() => busy.value);
watch(retained, active => emit('busy', active), { flush:'sync' });

function prepareWhileTyping(event: Event) {
  if (!isTauri() || busy.value || props.blockedReason || nextProvider.value !== 'local' || models.value?.selected !== 'local'
    || !(event.target instanceof HTMLTextAreaElement) || !event.target.value.trim()) return;
  const now = performance.now();
  if (now - lastPreparation < 20_000) return;
  lastPreparation = now;
  void nativeChat.call('chat_prepare_local').catch(() => {});
}
function scroll() {
  if (scrollQueued || !props.active || !follow) return;
  scrollQueued = true;
  void nextTick(() => {
    scrollQueued = false;
    if (props.active && follow && thread.value) thread.value.scrollTop = thread.value.scrollHeight;
  });
}
watch(() => props.active, active => { if (active) scroll(); });
watch(showModels, showing => { if (!showing) scroll(); });
const request = new ChatRequest(nativeChat, text => {
  const last = conversation.value?.messages.at(-1);
  if (last) {
    last.content += text;
    scroll();
    if (voiceTurn) emit('voiceReply', { ...voiceTurn, answer: last.content, done: false, failed: false });
  }
});

function setError(cause: unknown) {
  if (!disposed) error.value = String(cause);
}
async function refreshHistory(sync = false) {
  const generation = ++historyGeneration;
  const list = await nativeChat.call<Summary[]>('chat_list');
  if (disposed || generation !== historyGeneration) return;
  history.value = list;
  const current = conversation.value;
  if (sync && current && !busy.value && !opening.value && !editing.value) {
    const entry = list.find(chat => chat.id === current.id);
    // An instant command is shown but never saved as a chat.
    if (!entry) { if (current.kind !== 'quick') fresh(false); }
    else if (entry.updated !== current.updated || entry.title !== current.title) await open(entry.id, false);
  }
}
async function refreshModels() {
  const generation = ++modelGeneration;
  const [state, library] = await Promise.all([
    nativeChat.call<Models>('chat_settings'),
    props.workspace ? nativeChat.call<{ installed: { id: string }[] }>('model_status') : null,
  ]);
  if (!disposed && modelGeneration === generation) {
    models.value = state;
    installed.value = library?.installed.map(item => item.id) ?? [];
  }
}
function rememberDraft() {
  const key = conversation.value?.id ?? '';
  if (draft.value) drafts.set(key, draft.value);
  else drafts.delete(key);
}
function selectConversation(value?: Conversation) {
  if (value?.id !== conversation.value?.id) {
    rememberDraft();
    draft.value = drafts.get(value?.id ?? '') ?? '';
  }
  conversation.value = value;
  follow = true;
  scroll();
}
function resetActions() {
  error.value = '';
  deletePending.value = false;
  renaming.value = false;
  showAsk.value = false;
}
async function open(id: string, focus = true) {
  if (busy.value || editing.value) return;
  const generation = ++selection;
  opening.value = true;
  resetActions();
  try {
    const value = await nativeChat.call<Conversation>('chat_read', { id });
    if (!disposed && generation === selection) selectConversation(value);
  } catch (cause) {
    if (generation === selection) setError(cause);
  } finally {
    if (!disposed && generation === selection) {
      opening.value = false;
      if (focus && props.workspace) await nextTick(() => textInput.value?.focus({ preventScroll: true }));
    }
  }
}
function fresh(focus = true) {
  if (busy.value || editing.value) return;
  selection++;
  opening.value = false;
  resetActions();
  selectConversation();
  if (focus) void nextTick(() => textInput.value?.focus({ preventScroll: true }));
}
function showAskBuzu() {
  if (retained.value || opening.value || editing.value || props.blockedReason) return;
  // A composed but unsent new message already owns the new-chat draft.
  if (conversation.value ? drafts.get('')?.trim() : draft.value.trim()) {
    setError('Send or clear your new-chat draft before using Ask Buzu.');
    return;
  }
  resetActions();
  showAsk.value=true;
}
function useExcerpt(text: string) {
  fresh(false);
  draft.value=text;
  void nextTick(()=>textInput.value?.focus({preventScroll:true}));
}
/** Copy buttons and links inside a formatted reply. */
function markdownClick(event: MouseEvent) {
  handleMarkdownClick(event, url => { void nativeChat.call('chat_open_link', {url}).catch(e => { error.value = String(e); }); });
}
const explaining = ref(false);
/** Explain this…: draw an area, then the typed question (or “Explain this”) goes with its picture. */
async function send(explain = false, voice = false) {
  const typed = draft.value.trim();
  const text = explain ? typed || EXPLAIN_TEXT : typed;
  if (!text || busy.value || opening.value || editing.value || props.blockedReason) return;
  if (new TextEncoder().encode(text).length > 8000) {
    error.value = 'This message is too long. Shorten it before sending.';
    return;
  }
  if (!modelAvailable.value) return;
  busy.value = true;
  explaining.value = explain;
  resetActions();
  stopping.value = false;
  follow = true;
  const original = conversation.value;
  const previousLength = original?.messages.length ?? 0;
  const id = original?.id ?? crypto.randomUUID();
  const choice = override.value?.choice;
  const provider = nextProvider.value ?? '';
  const model = nextModel.value ?? '';
  conversation.value ??= { id, title: [...text].slice(0, 52).join(''), updated: Date.now(), messages: [] };
  conversation.value.messages.push(
    { role: 'user', content: text, status: 'complete', provider, model },
    { role: 'assistant', content: '', status: 'streaming', provider, model },
  );
  drafts.delete(original?.id ?? '');
  draft.value = '';
  scroll();
  let failed = false;
  voiceTurn = voice && !explain ? { conversationId: id, question: text } : null;
  try {
    const saved = await request.start(id, text, choice, explain, voice);
    if (!disposed) conversation.value = saved;
  } catch (cause) {
    if (!(explain && explainCancelled(cause))) setError(cause);
    failed = true;
    if (!disposed) {
      const saved = await nativeChat.call<Conversation>('chat_read', { id }).catch(() => undefined);
      if (!disposed) {
        if (saved && saved.messages.length > previousLength) conversation.value = saved;
        else {
          original?.messages.splice(previousLength);
          conversation.value = original;
          draft.value = typed;
        }
      }
    }
  } finally {
    if (voiceTurn) {
      const answer = conversation.value?.id === id ? conversation.value.messages.at(-1)?.content ?? '' : '';
      const status = conversation.value?.messages.at(-1)?.status;
      // A reply the user stopped is not an error to show.
      const stopped = stopping.value || status === 'stopped';
      emit('voiceReply', { ...voiceTurn, answer, done: true, failed: !stopped && (failed || status === 'failed' || status === 'interrupted') });
      voiceTurn = null;
    }
    if (!disposed) {
      await refreshHistory().catch(setError);
      if (!disposed) {
        busy.value = false;
        explaining.value = false;
        stopping.value = false;
        scroll();
      }
    }
  }
}
const stopping = ref(false);
async function stop() {
  stopping.value = true;
  try { await request.cancel(); }
  catch (cause) { setError(cause); stopping.value = false; }
}
async function remove() {
  if (!conversation.value || busy.value || opening.value || editing.value) return;
  if (!deletePending.value) {
    deletePending.value = true;
    renaming.value = false;
    return;
  }
  const id = conversation.value.id;
  editing.value = true;
  try {
    await nativeChat.call('chat_delete', { id });
    if (!disposed) {
      conversation.value = undefined;
      drafts.delete(id);
      draft.value = drafts.get('') ?? '';
      resetActions();
      await refreshHistory();
    }
  } catch (cause) { setError(cause); }
  finally { editing.value = false; }
}
function beginRename() {
  if (!conversation.value) return;
  resetActions();
  newTitle.value = conversation.value.title;
  renaming.value = true;
  void nextTick(() => titleInput.value?.select());
}
async function rename() {
  if (!conversation.value || !newTitle.value.trim() || opening.value || busy.value || editing.value) return;
  editing.value = true;
  try {
    const value = await nativeChat.call<Conversation>('chat_rename', { id: conversation.value.id, title: newTitle.value });
    if (!disposed) {
      conversation.value = value;
      resetActions();
      await refreshHistory();
    }
  } catch (cause) { setError(cause); }
  finally { editing.value = false; }
}
function toggleModels() {
  showModels.value = !showModels.value;
  if (!showModels.value) void refreshModels().catch(setError);
}
function handleEnter(event: KeyboardEvent) {
  if (event.isComposing || event.shiftKey || event.ctrlKey || event.altKey || event.metaKey) return;
  event.preventDefault();
  void send();
}
function workspaceKeys(event: KeyboardEvent) {
  if (!props.workspace || !props.active || event.isComposing) return;
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
    event.preventDefault();
    rail.value?.focusSearch();
  }
}
watch([() => props.requestedChat, busy, editing, initialLoad], ([target, inFlight, updating, loading]) => {
  if (target && !inFlight && !updating && !loading && target !== handledTarget) {
    handledTarget = target;
    void open(target.id);
  }
});
let handledTarget: typeof props.requestedChat;
watch([() => props.prefill, retained, opening], ([value, inFlight, reading]) => {
  if (!value || inFlight || reading) return;
  selection++;
  if (value.send || value.explain) { fresh(false); showModels.value = false; }
  draft.value = value.text;
  emit('prefillUsed');
  if (value.explain) void send(true);
  else if (value.send) void send(false, true);
}, { immediate: true });
const lists = computed(() => splitHistory(history.value));
const keeping = ref(false);
/** Keeps a voice request: it moves to the ordinary chats. */
async function keep() {
  if (!conversation.value || conversation.value.kind !== 'voice' || busy.value || keeping.value) return;
  keeping.value = true;
  try {
    const value = await nativeChat.call<Conversation>('chat_keep', { id: conversation.value.id });
    if (!disposed) { conversation.value = value; await refreshHistory(); }
  } catch (cause) { setError(cause); }
  finally { keeping.value = false; }
}

// Buzu's memory (opt-in): "Remember this?" on your messages, confirmed first.
const memoryOn = ref(false), remembering = ref<number | null>(null), rememberText = ref(''), memoryNote = ref('');
async function refreshMemory() {
  try { memoryOn.value = (await nativeChat.call<{ enabled: boolean }>('memory_state')).enabled; } catch { memoryOn.value = false; }
}
function askRemember(index: number, text: string) {
  remembering.value = index; memoryNote.value = '';
  rememberText.value = text.replace(/\s+/g, ' ').trim().slice(0, 200);
}
async function saveMemory() {
  try {
    await nativeChat.call('memory_save', { id: null, text: rememberText.value });
    memoryNote.value = "Saved to Buzu's memory."; remembering.value = null;
  } catch (cause) { memoryNote.value = String(cause); }
}
onMounted(async () => {
  if (props.workspace) window.addEventListener('keydown', workspaceKeys);
  if (isTauri()) {
    void refreshMemory();
    const off = await listen('memory-changed', () => void refreshMemory());
    if (disposed) off(); else cleanups.push(off);
  }
  try {
    if (isTauri()) {
      const subscriptions = [
        ['chat-settings-changed', () => void refreshModels().catch(setError)],
        ['chat-history-changed', () => void refreshHistory(true).catch(setError)],
      ] as const;
      for (const [name, handler] of subscriptions) {
        const off = await listen(name, handler);
        if (disposed) { off(); return; }
        cleanups.push(off);
      }
    }
    await Promise.all([refreshHistory(), refreshModels()]);
    if (!disposed && !selection && !retained.value && !draft.value.trim() && !conversation.value && !props.requestedChat && history.value[0]) {
      await open(history.value[0].id, false);
    }
  } catch (cause) { setError(cause); }
  finally { if (!disposed) initialLoad.value = false; }
});
onBeforeUnmount(() => {
  disposed = true;
  selection++;
  window.removeEventListener('keydown', workspaceKeys);
  request.dispose();
  emit('busy', false);
  while (cleanups.length) cleanups.pop()?.();
});
</script>

<template>
  <section class="buzu-chat" :class="{ 'chat-workspace': workspace }" aria-label="Chat with Buzu">
    <ConversationRail v-if="workspace" ref="rail" :history="history" :current="conversation?.id" :loading="initialLoad"
      :busy="retained||editing||initialLoad" @open="open" @fresh="fresh()" @models="emit('models')" @settings="emit('settings')" @ask="showAskBuzu"/>
    <div class="chat-main">
      <header v-if="workspace" class="workspace-header">
        <div class="workspace-thread-title"><DashboardIcon name="chat"/><h2 dir="auto">{{conversation?.title||'New chat'}}</h2></div>
        <div v-if="conversation&&conversation.kind!=='quick'" class="workspace-thread-actions">
          <button v-if="conversation.kind==='voice'" class="workspace-keep" :disabled="busy||opening||editing||keeping" :title="`Voice requests are cleared after ${VOICE_DAYS} days. Keep this one with your chats.`" @click="keep">Keep chat</button>
          <button :disabled="busy||opening||editing" title="Rename chat" aria-label="Rename chat" @click="beginRename"><DashboardIcon name="rename"/></button>
          <button :disabled="busy||opening||editing" title="Delete chat" aria-label="Delete chat" @click="remove"><DashboardIcon name="delete"/></button>
        </div>
      </header>
      <header v-else class="chat-tools">
        <select aria-label="Conversation" :value="conversation?.id??''" :disabled="busy||editing" @change="($event.target as HTMLSelectElement).value ? open(($event.target as HTMLSelectElement).value) : fresh()">
          <option value="">New conversation</option>
          <option v-if="conversation?.kind==='quick'" :value="conversation.id">Quick command (not saved)</option>
          <optgroup v-if="lists.chats.length" label="Chats"><option v-for="chat in lists.chats" :key="chat.id" :value="chat.id">{{chat.title}}</option></optgroup>
          <optgroup v-if="lists.voice.length" :label="`Voice requests · cleared after ${VOICE_DAYS} days`"><option v-for="chat in lists.voice" :key="chat.id" :value="chat.id">{{chat.title}}</option></optgroup>
        </select>
        <button :disabled="busy" title="New conversation" @click="fresh()">New</button>
        <button :disabled="busy" :aria-expanded="showModels" @click="toggleModels">{{showModels?'Back':'Models'}}</button>
        <button v-if="conversation&&!showModels" :disabled="busy||opening||editing" @click="remove">{{deletePending?'Confirm delete':'Delete'}}</button>
        <button class="chat-expand" type="button" title="Open full chat" aria-label="Open full chat" @click="emit('expand', opening ? undefined : conversation?.id)"><DashboardIcon name="expand"/></button>
      </header>
      <form v-if="workspace&&renaming" class="workspace-inline-action" @submit.prevent="rename">
        <label for="conversation-title">Chat title</label>
        <input id="conversation-title" ref="titleInput" v-model="newTitle" dir="auto" maxlength="100" :disabled="editing" @keydown.esc="renaming=false">
        <button type="button" :disabled="editing" @click="renaming=false">Cancel</button>
        <button class="workspace-accent" :disabled="editing||!newTitle.trim()">Save title</button>
      </form>
      <div v-if="workspace&&deletePending" class="workspace-inline-action">
        <span>Delete this chat permanently?</span>
        <button :disabled="editing" @click="deletePending=false">Cancel</button>
        <button class="workspace-danger" :disabled="editing" @click="remove">Delete chat</button>
      </div>
      <ModelSettings v-if="showModels"/>
      <AskBuzu v-else-if="showAsk" @cancel="showAsk=false" @review="useExcerpt"/>
      <template v-else>
        <div ref="thread" class="chat-thread" role="log" aria-label="Conversation messages" aria-live="off" :aria-busy="opening"
          @scroll="follow=!!thread&&thread.scrollHeight-thread.scrollTop-thread.clientHeight<35">
          <div v-if="!conversation?.messages.length" class="chat-empty">
            <img v-if="workspace" src="/wardrobe-thumbnails/bare.png" width="112" height="112" alt="" draggable="false">
            <h2>What's on your mind?</h2><p>Plan your next step, work through an idea, or ask a question.</p>
            <small v-if="!workspace">{{providerNames[models?.selected??'local']}} · {{nextModel||'Choose a model in Models'}}</small>
          </div>
          <p v-if="conversation?.kind==='quick'&&!busy" class="chat-kind-note">Quick command · not saved as a chat (see Quick commands in the chat history)</p>
          <p v-else-if="conversation?.kind==='voice'&&!busy" class="chat-kind-note">Done. Say “Hey Buzu” to ask something else, or type below. · Voice requests are cleared after {{VOICE_DAYS}} days unless you keep them or keep chatting
            <button v-if="!workspace" type="button" :disabled="keeping" @click="keep">Keep</button></p>
          <article v-for="(message,index) in conversation?.messages" :key="index" class="chat-message" :class="message.role">
            <header><strong>{{message.role==='user'?'You':'Buzu'}}</strong>
              <span v-if="workspace&&message.role==='assistant'&&message.model" class="reply-model" :title="providerNames[message.provider]">{{message.model}}</span>
            </header>
            <div v-if="message.role==='assistant'&&message.content" dir="auto" class="md-body" v-html="renderMarkdown(message.content)" @click="markdownClick"/>
            <div v-else dir="auto">{{message.content||(busy&&index===conversation!.messages.length-1?'Thinking…':'No reply')}}</div>
            <small v-if="message.role==='assistant'&&message.memories" class="chat-memory-hint" title="Notes you asked Buzu to remember were given to this reply. Manage them in Settings → Privacy &amp; Data → Buzu's memory.">Used {{message.memories}} of your memories</small>
            <template v-if="message.role==='user'&&memoryOn&&!busy&&message.content">
              <form v-if="remembering===index" class="chat-remember" @submit.prevent="saveMemory">
                <label>Remember this?<input v-model="rememberText" dir="auto" maxlength="200" required aria-label="What Buzu should remember"></label>
                <button class="primary" :disabled="!rememberText.trim()">Remember</button><button type="button" @click="remembering=null">Cancel</button>
              </form>
              <button v-else type="button" class="chat-remember-ask" @click="askRemember(index,message.content)">Remember this</button>
            </template>
            <small v-if="message.role==='assistant'&&['stopped','failed','interrupted'].includes(message.status)">
              {{message.status==='stopped'?'Stopped':'Incomplete reply'}} · partial replies are not reused as context
            </small>
          </article>
        </div>
        <div class="chat-compose-area">
          <McpCard/>
          <p v-if="memoryNote" class="chat-kind-note" role="status">{{memoryNote}}</p>
          <p v-if="error||blockedReason||!modelAvailable" class="chat-error" role="alert">{{error||blockedReason||'That model is unavailable. Choose another model.'}}</p>
          <form class="chat-composer" @submit.prevent="send()">
            <textarea ref="textInput" v-model="draft" aria-label="Message Buzu" dir="auto" :disabled="busy||opening||!!blockedReason" rows="2"
              maxlength="8000" placeholder="Message Buzu…" @input="prepareWhileTyping" @keydown.enter="handleEnter"/>
            <div class="chat-composer-controls">
              <label v-if="workspace" class="workspace-model-picker">
                <DashboardIcon name="models"/>
                <select v-model="modelKey" aria-label="Model for next reply" :disabled="busy||!models">
                  <option value="">{{nextDefaultLabel}}</option>
                  <option v-if="!modelAvailable" :value="modelKey" disabled>Unavailable model</option>
                  <optgroup v-for="group in modelGroups.filter(group=>group.options.length)" :key="group.name" :label="group.name">
                    <option v-for="option in group.options" :key="option.key" :value="option.key">{{option.label}}</option>
                  </optgroup>
                </select>
              </label>
              <button v-if="!busy" class="chat-explain" type="button" :disabled="opening||editing||!!blockedReason||!modelAvailable"
                title="Explain something on screen · Ctrl+Alt+X. Draw over any part of any monitor; your message, if any, is the question."
                aria-label="Explain something on screen: draw an area" @click="send(true)"><DashboardIcon name="scan"/></button>
              <button v-if="busy" type="button" :disabled="stopping" @click="stop">{{stopping?'Stopping…':'Stop'}}</button>
              <button v-else class="chat-primary" type="submit" :disabled="!draft.trim()||opening||editing||!!blockedReason||!modelAvailable" aria-label="Send message" title="Send message">
                <DashboardIcon v-if="workspace" name="send"/><span v-else>Send</span>
              </button>
            </div>
          </form>
          <span class="chat-status" role="status" dir="auto">{{explaining&&busy?'Draw over the part to explain · Esc cancels · the picture is never saved':busy?'Buzu is replying…':nextProvider==='local'?'Local reply on this device':nextProvider?`Cloud reply via ${providerNames[nextProvider]}`:'Choose a model in AI Models'}}</span>
        </div>
      </template>
    </div>
  </section>
</template>
