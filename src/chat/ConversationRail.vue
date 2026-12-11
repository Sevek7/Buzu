<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import DashboardIcon from '../desktop/DashboardIcon.vue';
import { VOICE_DAYS, nativeChat, splitHistory, type QuickEntry, type Summary } from './chatClient';

const props = defineProps<{ history: Summary[]; current?: string; loading: boolean; busy: boolean }>();
const emit = defineEmits<{ open: [id: string]; fresh: []; settings: []; models: []; ask: [] }>();
const search = ref<HTMLInputElement>();
const query = ref('');
const fullDate = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });
const shortDate = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric' });
const groups = computed(() => {
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  const yesterday = new Date(today);
  yesterday.setDate(yesterday.getDate() - 1);
  const lastWeek = new Date(today);
  lastWeek.setDate(lastWeek.getDate() - 6);
  const groups = [
    { label: 'Today', items: [] as Summary[] },
    { label: 'Yesterday', items: [] as Summary[] },
    { label: 'Previous 7 days', items: [] as Summary[] },
    { label: 'Older', items: [] as Summary[] },
  ];
  const words = query.value.trim().normalize().toLocaleLowerCase().split(/\s+/);
  for (const chat of splitHistory(props.history).chats) {
    const title = chat.title.normalize().toLocaleLowerCase();
    if (!words.every(word => title.includes(word))) continue;
    const group = chat.updated >= +today ? 0 : chat.updated >= +yesterday ? 1 : chat.updated >= +lastWeek ? 2 : 3;
    groups[group].items.push(chat);
  }
  return groups.filter(group => group.items.length);
});
const voice = computed(() => {
  const words = query.value.trim().normalize().toLocaleLowerCase().split(/\s+/);
  return splitHistory(props.history).voice.filter(chat => words.every(word => chat.title.normalize().toLocaleLowerCase().includes(word)));
});
// Instant commands are not chats: a small log of the last day.
const quick = ref<QuickEntry[]>([]);
const clearing = ref(false);
const time = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' });
async function loadQuick() { if (isTauri()) quick.value = await nativeChat.call<QuickEntry[]>('chat_quick_log').catch(() => []); }
async function clearQuick() {
  clearing.value = true;
  try { await nativeChat.call('chat_quick_clear'); quick.value = []; } catch { /* the list stays */ }
  finally { clearing.value = false; }
}
let off: UnlistenFn | undefined;
let gone = false;
onMounted(async () => {
  void loadQuick();
  if (!isTauri()) return;
  const stop = await listen('chat-quick-changed', () => void loadQuick());
  if (gone) stop(); else off = stop;
});
onBeforeUnmount(() => { gone = true; off?.(); });
defineExpose({ focusSearch: () => search.value?.focus() });
</script>

<template>
  <aside class="conversation-rail" aria-label="Chat history">
    <div class="conversation-brand"><span aria-hidden="true">✦</span><h1>Buzu Chat</h1></div>
    <button class="conversation-new" :disabled="busy" @click="emit('fresh')">
      <DashboardIcon name="plus"/> New chat
    </button>
    <label class="conversation-search">
      <DashboardIcon name="search"/>
      <input ref="search" v-model="query" type="search" aria-label="Search conversations" placeholder="Search chats" @keydown.esc="query=''">
      <kbd v-if="!query">Ctrl K</kbd>
    </label>
    <nav class="conversation-list" aria-label="Saved conversations">
      <p v-if="loading" role="status">Loading chats…</p>
      <p v-else-if="!groups.length&&!voice.length">{{query.trim() ? 'No matching chats.' : 'Your chats will appear here.'}}</p>
      <section v-for="group in groups" :key="group.label">
        <h2>{{group.label}}</h2>
        <button v-for="chat in group.items" :key="chat.id" :aria-current="chat.id===current?'true':undefined"
          :disabled="busy" :title="chat.title" @click="emit('open',chat.id)">
          <span dir="auto">{{chat.title}}</span>
          <time :datetime="new Date(chat.updated).toISOString()" :title="fullDate.format(chat.updated)">{{shortDate.format(chat.updated)}}</time>
        </button>
      </section>
      <details v-if="voice.length" class="conversation-voice" open>
        <summary><h2>Voice requests <span>{{voice.length}}</span></h2></summary>
        <p class="conversation-note">Cleared after {{VOICE_DAYS}} days. Open one and choose Keep chat to save it.</p>
        <button v-for="chat in voice" :key="chat.id" :aria-current="chat.id===current?'true':undefined"
          :disabled="busy" :title="chat.title" @click="emit('open',chat.id)">
          <span dir="auto">{{chat.title}}</span>
          <time :datetime="new Date(chat.updated).toISOString()" :title="fullDate.format(chat.updated)">{{shortDate.format(chat.updated)}}</time>
        </button>
      </details>
      <details v-if="quick.length" class="conversation-quick">
        <summary><h2>Quick commands <span>{{quick.length}}</span></h2></summary>
        <p class="conversation-note">Instant commands of the last 24 hours. They're not saved as chats.</p>
        <ul>
          <li v-for="entry in quick" :key="entry.at+entry.text" :class="{failed:!entry.ok}">
            <span dir="auto">{{entry.text}}</span>
            <small dir="auto">{{entry.reply||'No reply'}}</small>
            <time :datetime="new Date(entry.at).toISOString()">{{time.format(entry.at)}}</time>
          </li>
        </ul>
        <button class="conversation-quick-clear" :disabled="clearing" @click="clearQuick">Clear log</button>
      </details>
    </nav>
    <footer class="conversation-rail-footer">
      <button :disabled="busy" @click="emit('ask')"><DashboardIcon name="chat"/> Ask Buzu</button>
      <button @click="emit('models')"><DashboardIcon name="models"/> AI Models</button>
      <button @click="emit('settings')"><DashboardIcon name="settings"/> Settings</button>
    </footer>
  </aside>
</template>
