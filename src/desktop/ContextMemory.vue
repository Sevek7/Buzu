<script setup lang="ts">
import { ref } from 'vue';
import { updateContext, useContext, type ContextSettings } from './contextClient';
import SettingsGroup from './SettingsGroup.vue';
const { data, error: loadError, refresh } = useContext<ContextSettings>('context_settings', () => true);
const text = ref('');
const id = ref<number | null>(null);
const busy = ref(false);
const error = ref('');
function clear() { id.value = null; text.value = ''; }
async function apply(change: Parameters<typeof updateContext>[0]) {
  if (busy.value) return;
  busy.value = true;
  error.value = '';
  try {
    await updateContext(change);
    if (change.action==='saveNote' || (change.action==='deleteNote'&&change.id===id.value)) clear();
    await refresh();
  } catch (cause) { error.value = String(cause); }
  finally { busy.value = false; }
}
</script>

<template>
  <SettingsGroup title="Buzu Memory" icon="privacy">
    <p class="group-intro">Save preferences or project notes you want Buzu to use in local replies. Buzu uses up to six of your latest saved notes.</p>
    <label class="context-check"><input type="checkbox" :checked="data?.memoryEnabled" :disabled="busy||!data"
      @change="apply({action:'memoryEnabled',enabled:($event.target as HTMLInputElement).checked})"> Use my saved notes in local chats</label>
    <p v-if="error||loadError" class="dashboard-alert" role="alert">{{error||loadError}}</p>
    <form class="context-form" @submit.prevent="apply({action:'saveNote',id,text})">
      <label>{{id===null?'New memory note':'Edit memory note'}}<input v-model="text" dir="auto" required maxlength="200" :disabled="busy||!data" placeholder="e.g. Use Egyptian Arabic in our chats"></label>
      <div class="button-row"><button class="primary" :disabled="busy||!data||!text.trim()">Save note</button><button v-if="id!==null" type="button" @click="clear">Cancel</button></div>
    </form>
    <ul v-if="data?.notes.length" class="context-list">
      <li v-for="note in data.notes" :key="note.id">
        <p dir="auto">{{note.text}}</p>
        <div class="button-row"><button :disabled="busy" @click="id=note.id;text=note.text">Edit</button>
          <button :disabled="busy" @click="apply({action:'deleteNote',id:note.id})">Delete</button>
        </div>
      </li>
    </ul>
  </SettingsGroup>
</template>
