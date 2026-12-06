<script setup lang="ts">
import { computed, ref } from 'vue';
import DashboardIcon from '../desktop/DashboardIcon.vue';
import type { Summary } from './chatClient';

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
  for (const chat of props.history) {
    const title = chat.title.normalize().toLocaleLowerCase();
    if (!words.every(word => title.includes(word))) continue;
    const group = chat.updated >= +today ? 0 : chat.updated >= +yesterday ? 1 : chat.updated >= +lastWeek ? 2 : 3;
    groups[group].items.push(chat);
  }
  return groups.filter(group => group.items.length);
});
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
      <p v-else-if="!groups.length">{{query.trim() ? 'No matching chats.' : 'Your chats will appear here.'}}</p>
      <section v-for="group in groups" :key="group.label">
        <h2>{{group.label}}</h2>
        <button v-for="chat in group.items" :key="chat.id" :aria-current="chat.id===current?'true':undefined"
          :disabled="busy" :title="chat.title" @click="emit('open',chat.id)">
          <span dir="auto">{{chat.title}}</span>
          <time :datetime="new Date(chat.updated).toISOString()" :title="fullDate.format(chat.updated)">{{shortDate.format(chat.updated)}}</time>
        </button>
      </section>
    </nav>
    <footer class="conversation-rail-footer">
      <button :disabled="busy" @click="emit('ask')"><DashboardIcon name="chat"/> Ask Buzu</button>
      <button @click="emit('models')"><DashboardIcon name="models"/> AI Models</button>
      <button @click="emit('settings')"><DashboardIcon name="settings"/> Settings</button>
    </footer>
  </aside>
</template>
