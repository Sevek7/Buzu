<script setup lang="ts">
// "Hey Buzu" actions: the confirmation card for renames, moves, the Recycle
// Bin and anything over three items, plus a short result line with Undo.
// Native code owns the plan; this card only shows it and answers it.
import {onBeforeUnmount, onMounted, ref} from 'vue';
import {invoke} from '@tauri-apps/api/core';
import {listen, type UnlistenFn} from '@tauri-apps/api/event';
import {planHeading, type AssistantPlan, type AssistantResult} from './assistantActions';

const plan = ref<AssistantPlan | null>(null);
const result = ref<AssistantResult | null>(null);
const looked = ref('');
const working = ref(false);
const failure = ref('');
let stops: UnlistenFn[] = [], resultTimer = 0, lookTimer = 0, closed = false;

function showResult(value: AssistantResult | null) {
  window.clearTimeout(resultTimer);
  result.value = value;
  // Undo stays available for a while; plain results fade sooner.
  if (value) resultTimer = window.setTimeout(() => { result.value = null; }, value.undo ? 60_000 : 8_000);
}
async function answer(confirm: boolean) {
  const current = plan.value;
  if (!current || working.value) return;
  working.value = true; failure.value = '';
  try {
    if (confirm) await invoke<string>('assistant_confirm', {id: current.id});
    else { await invoke('assistant_cancel', {id: current.id}); plan.value = null; }
  } catch (error) { failure.value = String(error); }
  finally { working.value = false; }
}
async function undo() {
  if (working.value) return;
  working.value = true; failure.value = '';
  try { await invoke<string>('assistant_undo'); }
  catch (error) { failure.value = String(error); }
  finally { working.value = false; }
}
onMounted(async () => {
  const listeners = await Promise.allSettled([
    listen<AssistantPlan | null>('assistant-plan', e => { plan.value = e.payload; failure.value = ''; }),
    listen<AssistantResult | null>('assistant-result', e => showResult(e.payload)),
    listen<string>('assistant-context', e => {
      window.clearTimeout(lookTimer); looked.value = e.payload;
      lookTimer = window.setTimeout(() => { looked.value = ''; }, 20_000);
    }),
  ]);
  for (const item of listeners) if (item.status === 'fulfilled') { if (closed) item.value(); else stops.push(item.value); }
});
onBeforeUnmount(() => {
  closed = true; window.clearTimeout(resultTimer); window.clearTimeout(lookTimer);
  for (const stop of stops) stop();
  stops = [];
});
</script>

<template>
  <div v-if="plan || result || looked || failure" class="assistant-card" role="region" aria-label="Buzu actions">
    <p v-if="looked && !plan" class="assistant-looked">Buzu looked at: {{ looked }}</p>
    <section v-if="plan" class="assistant-plan" aria-live="polite">
      <h2 dir="auto">{{ planHeading(plan) }}</h2>
      <ul class="assistant-preview">
        <li v-for="line in plan.preview" :key="line" dir="auto">{{ line }}</li>
        <li v-if="plan.count > plan.preview.length" class="assistant-more">and {{ plan.count - plan.preview.length }} more</li>
      </ul>
      <p v-if="plan.recycle" class="assistant-note">Items go to the Recycle Bin, where you can restore them.</p>
      <div class="assistant-buttons">
        <button type="button" class="primary-button" :disabled="working" @click="answer(true)">{{ plan.recycle ? 'Move to Recycle Bin' : 'Confirm' }}</button>
        <button type="button" :disabled="working" @click="answer(false)">Cancel</button>
      </div>
    </section>
    <p v-else-if="result" class="assistant-result" :class="{'is-error': !result.ok}" aria-live="polite">
      <span dir="auto">{{ result.message }}</span>
      <button v-if="result.undo" type="button" :disabled="working" @click="undo">Undo</button>
    </p>
    <p v-if="failure" class="assistant-result is-error" role="alert">{{ failure }}</p>
  </div>
</template>

<style scoped>
.assistant-card { display: grid; gap: 6px; margin: 0 0 8px; font-size: 12px; }
.assistant-looked { margin: 0; opacity: .72; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.assistant-plan { display: grid; gap: 6px; padding: 10px 12px; border-radius: 14px; background: rgba(124, 92, 255, .16); border: 1px solid rgba(190, 170, 255, .35); }
.assistant-plan h2 { margin: 0; font-size: 13px; font-weight: 650; }
.assistant-preview { margin: 0; padding: 0 0 0 16px; max-height: 96px; overflow: auto; overflow-wrap: anywhere; }
.assistant-more, .assistant-note { opacity: .72; }
.assistant-note { margin: 0; }
.assistant-buttons { display: flex; gap: 8px; }
.assistant-buttons button, .assistant-result button { border-radius: 999px; padding: 4px 12px; font: inherit; }
.assistant-result { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin: 0; padding: 6px 10px; border-radius: 12px; background: rgba(255, 255, 255, .08); }
.assistant-result.is-error { background: rgba(255, 96, 96, .16); }
</style>
