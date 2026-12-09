<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { invoke, isTauri } from '@tauri-apps/api/core';
import SettingsGroup from './SettingsGroup.vue';
import { addLike as withLike, copyProfile as copy, daysInMonth as days, emptyProfile as empty, profileMonths as months, withBirthdayMonth, type Profile } from './profileForm';

const native = isTauri();
const saved = ref<Profile>(empty()), draft = ref<Profile>(empty()), like = ref('');
const busy = ref(false), error = ref(''), status = ref(''), confirming = ref(false), loaded = ref(!native);
const month = computed({ get: () => draft.value.birthday?.month ?? 0, set: value => { draft.value.birthday = withBirthdayMonth(draft.value.birthday, value); } });
const day = computed({ get: () => draft.value.birthday?.day ?? 1, set: value => { if (draft.value.birthday) draft.value.birthday.day = value; } });
const changed = computed(() => JSON.stringify(saved.value) !== JSON.stringify(draft.value));
const hasProfile = computed(() => !!(saved.value.name || saved.value.likes.length || saved.value.birthday));

async function load() {
  if (!native) return;
  try {
    const result = await invoke<{ profile: Profile; error: string | null }>('profile_get');
    saved.value = copy(result.profile); draft.value = copy(result.profile); error.value = result.error ?? '';
  } catch (cause) { error.value = String(cause); }
  finally { loaded.value = true; }
}
function addLike() {
  draft.value.likes = withLike(draft.value.likes, like.value);
  like.value = '';
}
async function run(task: () => Promise<void>, done: string) {
  if (busy.value) return;
  busy.value = true; error.value = ''; status.value = '';
  try { await task(); status.value = done; } catch (cause) { error.value = String(cause); }
  finally { busy.value = false; }
}
const save = () => run(async () => {
  if (like.value.trim()) addLike();
  const result = native ? await invoke<Profile>('profile_save', { profile: draft.value }) : copy(draft.value);
  saved.value = copy(result); draft.value = copy(result);
}, 'Saved on this device.');
const forget = () => run(async () => {
  if (native) await invoke('profile_forget');
  saved.value = empty(); draft.value = empty(); confirming.value = false;
}, 'Buzu forgot everything you saved here.');
onMounted(load);
</script>

<template>
  <SettingsGroup title="What Buzu knows about you" icon="about">
    <p class="group-intro">Buzu remembers only what you type here. It stays in a file on this device and isn't included in settings backups.</p>
    <p v-if="error" class="dashboard-alert" role="alert">{{error}}</p>
    <form class="context-form" @submit.prevent="save">
      <label>What should Buzu call you?<input v-model="draft.name" dir="auto" maxlength="40" :disabled="busy||!loaded" placeholder="Your name or nickname" autocomplete="off"></label>
      <label>Things you like<input v-model="like" dir="auto" maxlength="32" :disabled="busy||!loaded||draft.likes.length>=12"
        :placeholder="draft.likes.length>=12?'You can keep up to 12':'e.g. coffee, football, anime — press Enter'" @keydown.enter.prevent="addLike" @keydown="$event.key===','&&($event.preventDefault(),addLike())"></label>
      <ul v-if="draft.likes.length" class="about-likes" aria-label="Things you like">
        <li v-for="(item,index) in draft.likes" :key="item"><span dir="auto">{{item}}</span><button type="button" :aria-label="`Remove ${item}`" :disabled="busy" @click="draft.likes.splice(index,1)">×</button></li>
      </ul>
      <div class="context-fields about-birthday">
        <label>Birthday month (optional)<select v-model.number="month" :disabled="busy||!loaded"><option :value="0">Not set</option><option v-for="(name,index) in months" :key="name" :value="index+1">{{name}}</option></select></label>
        <label>Day<select v-model.number="day" :disabled="busy||!loaded||!draft.birthday"><option v-for="d in days(month||1)" :key="d" :value="d">{{d}}</option></select></label>
      </div>
      <label class="context-check"><input v-model="draft.shareWithCloud" type="checkbox" :disabled="busy||!loaded"> Also tell cloud AI models (local models always know)</label>
      <div class="button-row"><button class="primary" :disabled="busy||!loaded||!changed">Save</button><button v-if="changed" type="button" :disabled="busy" @click="draft=copy(saved)">Undo changes</button></div>
    </form>
    <p v-if="status" class="inline-note" role="status">{{status}}</p>
    <div v-if="hasProfile||error" class="button-row">
      <template v-if="!confirming"><button type="button" :disabled="busy" @click="confirming=true">Forget me</button></template>
      <template v-else><p class="inline-note warning">Delete your name, likes and birthday from this device? This can't be undone.</p><button class="primary" type="button" :disabled="busy" @click="forget">Yes, forget me</button><button type="button" :disabled="busy" @click="confirming=false">Cancel</button></template>
    </div>
  </SettingsGroup>
</template>

<style scoped>
.about-likes{display:flex;flex-wrap:wrap;gap:6px;margin:0;padding:0;list-style:none}
.about-likes li{display:inline-flex;align-items:center;gap:4px;padding:3px 4px 3px 10px;border-radius:999px;background:color-mix(in srgb,currentColor 10%,transparent)}
.about-likes button{min-width:0;padding:0 6px;border:0;background:none;color:inherit;cursor:pointer;line-height:1.4}
.about-birthday{display:grid;grid-template-columns:2fr 1fr;gap:10px}
</style>
