<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';

const emit = defineEmits<{ windowsPicker: []; soundSettings: [] }>();
interface AudioStatus { endpoint: string; name: string; volume: number; muted: boolean }
const props = defineProps<{ wheelVolume?: Omit<AudioStatus, 'name'> }>();
type AudioChange = { kind: 'volume'; value: number } | { kind: 'muted'; value: boolean };
type Detail = 'outputs' | 'mixer';
interface AudioOutput { id: string; name: string; selected: boolean }
interface AudioSession { id: string; name: string; volume: number; muted: boolean }
interface AudioMixer { endpoint: string; sessions: AudioSession[] }

const status = ref<AudioStatus>();
const outputs = ref<AudioOutput[]>();
const mixer = ref<AudioMixer>();
const detail = ref<Detail>();
const detailError = ref('');
const resizing = ref(false);
const sessionDraft = ref<{ id: string; level: number }>();
const level = ref(0);
const error = ref('');
const writing = ref(false);
let reading = false;
let editing = false;
let closed = false;
let revision = 0;
let timer: number | undefined;

function show(next: AudioStatus) {
  status.value = next;
  if (!editing) level.value = next.volume;
}

watch(() => props.wheelVolume, next => {
  const current = status.value;
  if (!next || !current || next.endpoint !== current.endpoint) return;
  revision++;
  show({ ...current, ...next });
});

async function loadDetails(view: Detail | undefined, observed: number) {
  if (!view) return;
  const current = () => !closed && !sessionDraft.value && detail.value === view && revision === observed;
  try {
    if (view === 'outputs') {
      const next = await invoke<AudioOutput[]>('dock_audio_outputs');
      if (current()) outputs.value = next;
    } else {
      const next = await invoke<AudioMixer>('dock_audio_mixer');
      if (current()) mixer.value = next;
    }
  } catch (cause) {
    if (current()) detailError.value ||= String(cause);
  }
}

async function refresh() {
  window.clearTimeout(timer);
  if (closed || document.hidden || editing || sessionDraft.value || writing.value || reading) return;
  reading = true;
  const observed = revision;
  try {
    const next = await invoke<AudioStatus>('dock_audio');
    if (!closed && !editing && observed === revision) {
      show(next);
      error.value = '';
    }
  } catch (cause) {
    if (!closed && !editing && observed === revision) error.value = String(cause);
  } finally {
    if (!closed && !document.hidden && observed === revision && !editing && !sessionDraft.value) {
      await loadDetails(detail.value, observed);
    }
    reading = false;
    if (!closed && !document.hidden) timer = window.setTimeout(refresh, 1200);
  }
}

async function toggleDetail(view: Detail) {
  if (resizing.value || writing.value) return;
  const next = detail.value === view ? undefined : view;
  const wasOpen = Boolean(detail.value);
  resizing.value = true;
  revision++;
  detailError.value = '';
  sessionDraft.value = undefined;
  try {
    if (wasOpen !== Boolean(next)) await invoke('dock_sound_details', { show: Boolean(next) });
    if (closed) return;
    detail.value = next;
    await loadDetails(next, revision);
  } catch (cause) {
    if (!closed) detailError.value = String(cause);
  } finally {
    resizing.value = false;
  }
}

async function updateDetails(work: () => Promise<void>) {
  if (writing.value || resizing.value) return;
  revision++;
  writing.value = true;
  detailError.value = '';
  try {
    await work();
  } catch (cause) {
    if (!closed) detailError.value = String(cause);
  } finally {
    writing.value = false;
    if (!closed) void refresh();
  }
}

async function chooseOutput(output: AudioOutput) {
  if (output.selected) return;
  await updateDetails(async () => {
    const next = await invoke<AudioOutput[]>('dock_audio_outputs', { select: output.id });
    if (!closed) outputs.value = next;
  });
}

async function changeSession(session: AudioSession, change: AudioChange) {
  const endpoint = mixer.value?.endpoint;
  if (!endpoint) return;
  await updateDetails(async () => {
    const next = await invoke<AudioMixer>('dock_audio_mixer', { update: { endpoint, session: session.id, change } });
    if (!closed) mixer.value = next;
  });
}

function sessionLevel(session: AudioSession) {
  return sessionDraft.value?.id === session.id ? sessionDraft.value.level : session.volume;
}

function previewSession(session: AudioSession, event: Event) {
  sessionDraft.value = { id: session.id, level: (event.target as HTMLInputElement).valueAsNumber };
}

function commitSession(session: AudioSession, event: Event) {
  const value = (event.target as HTMLInputElement).valueAsNumber;
  sessionDraft.value = undefined;
  if (value !== session.volume) void changeSession(session, { kind: 'volume', value });
  else void refresh();
}

function cancelSession() {
  if (!sessionDraft.value) return;
  sessionDraft.value = undefined;
  void refresh();
}

async function change(change: AudioChange) {
  const endpoint = status.value?.endpoint;
  if (!endpoint || writing.value) return;
  revision++;
  writing.value = true;
  error.value = '';
  try {
    const next = await invoke<AudioStatus>('dock_audio', { endpoint, change });
    if (!closed) show(next);
  } catch (cause) {
    if (closed) return;
    error.value = String(cause);
    level.value = status.value?.volume ?? 0;
  } finally {
    writing.value = false;
    if (!closed && !document.hidden) {
      window.clearTimeout(timer);
      timer = window.setTimeout(refresh, 1200);
    }
  }
}

function previewVolume(event: Event) {
  editing = true;
  level.value = (event.target as HTMLInputElement).valueAsNumber;
}

function commitVolume() {
  editing = false;
  if (status.value?.volume !== level.value) void change({ kind: 'volume', value: level.value });
  else if (!closed && !document.hidden) void refresh();
}

function cancelVolume() {
  if (!editing) return;
  editing = false;
  level.value = status.value?.volume ?? 0;
  void refresh();
}

onMounted(() => {
  document.addEventListener('visibilitychange', refresh);
  void refresh();
});

onBeforeUnmount(() => {
  closed = true;
  window.clearTimeout(timer);
  document.removeEventListener('visibilitychange', refresh);
});
</script>

<template>
  <div class="sound-volume" :data-muted="status?.muted || undefined">
    <button type="button" class="utility sound-mute" aria-label="Mute system output" :aria-pressed="status?.muted ?? false"
      :disabled="!status || writing" :title="status?.muted ? 'Unmute' : 'Mute'" @click="change({ kind: 'muted', value: !status?.muted })">
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3.5 9h4l5-4v14l-5-4h-4z"/>
        <path v-if="status?.muted" d="m16.5 9 5 6m0-6-5 6"/><path v-else d="M16 9a4 4 0 0 1 0 6m2.8-8.8a8 8 0 0 1 0 11.6"/>
      </svg>
    </button>
    <input type="range" min="0" max="100" step="1" aria-label="System volume" :aria-valuetext="`${level}%`"
      :disabled="!status || writing" :value="level" :style="{ '--volume-fill': `${level}%` }"
      @input="previewVolume" @change="commitVolume" @pointercancel="cancelVolume" @blur="cancelVolume">
    <span class="sound-level" aria-hidden="true">{{ status ? `${level}%` : '—' }}</span>
  </div>
  <p v-if="error" class="error sound-error" role="status">{{ error }}</p>
  <div class="sound-actions">
    <button type="button" class="sound-output" :aria-expanded="detail === 'outputs'" aria-controls="dock-sound-outputs"
      :disabled="resizing || writing" @click="toggleDetail('outputs')">
      <span class="sound-device"><small>Change output</small><span class="truncate" dir="auto" :title="status?.name">{{ status?.name || 'Windows sound output' }}</span></span>
      <svg viewBox="0 0 24 24" fill="none" aria-hidden="true"><path d="m10 6 6 6-6 6" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/></svg>
    </button>
    <button type="button" class="sound-mixer" :aria-expanded="detail === 'mixer'" aria-controls="dock-sound-mixer"
      :disabled="resizing || writing" @click="toggleDetail('mixer')">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
        <path d="M5 6v3m0 4v5m7-12v7m0 4v1m7-12v3m0 4v5M3 9h4m3 8h4m3-8h4"/>
      </svg>
      Mixer
    </button>
  </div>
  <section v-if="detail" class="sound-details" :id="detail === 'outputs' ? 'dock-sound-outputs' : 'dock-sound-mixer'"
    :aria-label="detail === 'outputs' ? 'Output devices' : 'App volumes'">
    <div v-if="detail === 'outputs'" class="sound-list" role="group" aria-label="Available outputs">
      <p v-if="!outputs?.length" class="sound-empty">{{ detailError ? 'Outputs are unavailable.' : outputs ? 'No audio outputs connected.' : 'Loading outputs…' }}</p>
      <button v-for="output in outputs" :key="output.id" class="sound-choice" type="button"
        :aria-pressed="output.selected" :disabled="writing" @click="chooseOutput(output)">
        <span class="truncate" dir="auto" :title="output.name">{{ output.name }}</span>
        <svg v-if="output.selected" viewBox="0 0 20 20" fill="none" aria-hidden="true">
          <path d="m4 10 4 4 8-8" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/>
        </svg>
      </button>
    </div>
    <div v-else class="sound-list" role="group" aria-label="App volume controls">
      <p v-if="!mixer?.sessions.length" class="sound-empty">{{ detailError ? 'App volumes are unavailable.' : mixer ? 'Play audio in an app to show it here.' : 'Loading app volumes…' }}</p>
      <div v-for="session in mixer?.sessions" :key="session.id" class="sound-app">
        <span class="truncate sound-app-name" dir="auto" :title="session.name">{{ session.name }}</span>
        <div class="sound-volume" :data-muted="session.muted || undefined">
          <button type="button" class="utility sound-mute" :aria-label="`Mute ${session.name}`" :aria-pressed="session.muted"
            :disabled="writing" :title="session.muted ? 'Unmute' : 'Mute'" @click="changeSession(session, { kind: 'muted', value: !session.muted })">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3.5 9h4l5-4v14l-5-4h-4z"/>
              <path v-if="session.muted" d="m16.5 9 5 6m0-6-5 6"/><path v-else d="M16 9a4 4 0 0 1 0 6m2.8-8.8a8 8 0 0 1 0 11.6"/>
            </svg>
          </button>
          <input type="range" min="0" max="100" step="1" :aria-label="`${session.name} volume`" :aria-valuetext="`${sessionLevel(session)}%`"
            :disabled="writing" :value="sessionLevel(session)" :style="{ '--volume-fill': `${sessionLevel(session)}%` }"
            @input="previewSession(session, $event)" @change="commitSession(session, $event)" @pointercancel="cancelSession" @blur="cancelSession">
          <span class="sound-level" aria-hidden="true">{{ sessionLevel(session) }}%</span>
        </div>
      </div>
    </div>
    <footer class="sound-links">
      <button v-if="detail === 'outputs'" type="button" @click="emit('windowsPicker')">Windows picker</button>
      <button type="button" @click="emit('soundSettings')">More sound settings</button>
    </footer>
  </section>
  <p v-if="detailError" class="error sound-error" role="status">{{ detailError }}</p>
</template>
