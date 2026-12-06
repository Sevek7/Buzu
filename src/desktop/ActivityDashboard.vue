<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { activityCategories, activityCategory, activityDate, activityTime, estimatedActivityCategory, formatActivityTime, summarizeActivity,
  type ActivityCategory, type ActivityEdit, type ActivityPeriod, type ActivityReport } from './activity';
import { activityModeHold, dockModes } from './dockModes';
import { readDockPreferences, updateDockPreferences } from './dockPreferences';

const props = defineProps<{ native: boolean; privacy: boolean }>();
const emit = defineEmits<{ integrations: [] }>();
const report = ref<ActivityReport>();
const period = ref<ActivityPeriod>('today');
const asOf = ref(Date.now());
const busy = ref(false);
const refreshingSchedule = ref(false);
const scheduleError = ref('');
const appliedBlock = ref<number>();
const error = ref('');
const notice = ref('');
const confirmation = ref<{ edit: ActivityEdit; text: string }>();
const confirmDialog = ref<HTMLDialogElement>();
const settingsOpen = ref(false);
const catalog = ref<{ key: string; name: string }[]>();
const findApp = ref('');
const readingApps = ref(false);
const applied = ref(0);
const prefs = computed(() => report.value?.preferences);
const summary = computed(() => report.value && summarizeActivity(report.value, period.value, asOf.value));
const selectedPiece = ref<{ name: string; start: number; end: number }>();
const usageStatus = computed(() => {
  if (!prefs.value?.enabled) return 'Recording paused';
  if (!report.value?.collecting) return 'Recording suspended';
  return report.value.idle ? 'Idle' : 'Recording active';
});
const found = computed(() => {
  const query = findApp.value.trim().toLocaleLowerCase();
  if (!query) return [];
  return (catalog.value ?? []).filter(app => !prefs.value?.excluded[app.key]
    && app.name.toLocaleLowerCase().includes(query)).slice(0, 8);
});
let listener: UnlistenFn | undefined;
let revision = 0;
let disposed = false;

async function load() {
  const request = ++revision;
  if (!props.native || props.privacy || document.hidden) return;
  try {
    const next = await invoke<ActivityReport>('activity_report');
    if (disposed || request !== revision) return;
    report.value = next;
    asOf.value = Date.now();
    error.value = '';
  } catch (cause) {
    if (!disposed && request === revision) error.value = String(cause);
  }
}

async function edit(change: ActivityEdit) {
  if (busy.value || props.privacy || !props.native) return;
  busy.value = true;
  error.value = '';
  notice.value = '';
  try {
    await invoke('activity_edit', { edit: change });
    if (disposed) return;
    confirmation.value = undefined;
    selectedPiece.value = undefined;
    if (change.kind === 'clearHistory') notice.value = 'Activity history deleted.';
    await load();
  } catch (cause) {
    if (!disposed) error.value = String(cause);
  } finally { busy.value = false; }
}

function retention(days: number) {
  if (!prefs.value || days === prefs.value.retentionDays) return;
  const change = { kind: 'retention', days } as const;
  if (days < prefs.value.retentionDays) {
    confirmation.value = { edit: change, text: `Delete activity older than ${days} days and keep this limit?` };
  } else void edit(change);
}

function exclude(key: string, name: string) {
  confirmation.value = { edit: { kind: 'exclusion', key, excluded: true },
    text: `Stop recording ${name} and delete its saved activity? This clears past mode suggestions too.` };
}

async function loadApps() {
  if (catalog.value || readingApps.value || !props.native || props.privacy) return;
  readingApps.value = true;
  try {
    const next = await invoke<{ key: string; name: string }[]>('activity_apps');
    if (!disposed && !props.privacy) catalog.value = next;
  } catch (cause) {
    if (!disposed && !props.privacy) error.value = String(cause);
  } finally { readingApps.value = false; }
}

function useMode(mode: 'focus' | 'study') {
  if (props.privacy) return false;
  try {
    const modes = readDockPreferences().modes;
    updateDockPreferences({ modes: { ...modes, active: mode, activeSet: null, focusUntil: modes.active === mode && !modes.activeSet ? modes.focusUntil : null,
      activity: { manualUntil: Date.now() + activityModeHold } } });
    notice.value = `${dockModes[mode].label} mode selected.`;
    return true;
  } catch (cause) { error.value = String(cause); return false; }
}

function useSuggestion() {
  const suggestion = report.value?.current;
  if (suggestion && useMode(suggestion.mode)) applied.value = suggestion.id;
}

async function refreshSchedule() {
  if (props.privacy || refreshingSchedule.value) return;
  refreshingSchedule.value = true;
  scheduleError.value = '';
  try { await invoke('activity_refresh_schedule'); }
  catch (cause) { if (!disposed && !props.privacy) scheduleError.value = String(cause); }
  finally {
    refreshingSchedule.value = false;
    await load();
  }
}

async function connectSchedule(enabled: boolean) {
  scheduleError.value = '';
  await edit({kind: 'schedule', enabled});
  if (enabled && report.value?.schedule.connected) await refreshSchedule();
}

watch(period, () => { selectedPiece.value = undefined; });
watch(confirmation, async entry => {
  if (!entry) return;
  await nextTick();
  if (confirmation.value === entry && !confirmDialog.value?.open) confirmDialog.value?.showModal();
});
watch(() => props.privacy, privateMode => {
  revision++;
  if (privateMode) {
    report.value = undefined;
    catalog.value = undefined;
    confirmation.value = undefined;
    selectedPiece.value = undefined;
    notice.value = '';
    error.value = '';
    scheduleError.value = '';
  } else void load();
});
onMounted(async () => {
  document.addEventListener('visibilitychange', load);
  if (!props.native) return;
  try {
    const stop = await listen('activity-updated', load);
    if (disposed) { stop(); return; }
    listener = stop;
    await load();
  } catch (cause) { if (!disposed) error.value = String(cause); }
});
onBeforeUnmount(() => {
  disposed = true;
  listener?.();
  document.removeEventListener('visibilitychange', load);
});
</script>

<template>
  <div class="activity-page">
    <p v-if="!native" class="activity-message">Activity is available in the Buzu Windows app.</p>
    <p v-else-if="privacy" class="activity-message">Privacy Shield is on. Activity recording is paused and the report is hidden.</p>
    <template v-else>
      <p v-if="error" class="activity-message" role="alert">{{ error }}</p>
      <p v-if="notice" class="activity-notice" role="status">{{ notice }}</p>
      <div v-if="report && prefs && summary" class="activity-content">
        <div class="activity-toolbar">
          <div class="activity-period" role="group" aria-label="Report period">
            <button type="button" :aria-pressed="period === 'today'" @click="period = 'today'">Today</button>
            <button type="button" :aria-pressed="period === 'week'" @click="period = 'week'">This week</button>
          </div>
          <span class="activity-recording" role="status" :data-active="report.collecting && !report.idle">{{ usageStatus }}</span>
          <button type="button" :class="{ primary: !prefs.enabled }" :disabled="busy" @click="edit({kind: 'enabled', value: !prefs.enabled})">
            {{ prefs.enabled ? 'Pause recording' : 'Start recording' }}
          </button>
        </div>

        <section class="activity-timeline" aria-labelledby="activity-timeline-heading">
          <header class="activity-timeline-heading">
            <div><h2 id="activity-timeline-heading">Active time</h2><strong>{{ formatActivityTime(summary.total) }}</strong></div>
            <p v-if="summary.total">Time is estimated from your active app. Gaps show unrecorded time.</p>
            <p v-else>{{ prefs.enabled ? 'Usage appears here as you use your apps.' : 'Start recording to see how you spend time across apps.' }}</p>
          </header>
          <div v-for="day in summary.timeline" :key="day.start" class="activity-day">
            <span>{{ day.label }}</span>
            <div class="activity-track" :aria-label="`${day.label} timeline`">
              <button v-for="piece in day.pieces" :key="piece.start" type="button" class="activity-piece"
                :data-category="piece.category" :style="{left: `${piece.left}%`, width: `${piece.width}%`}"
                :title="`${piece.app.name}, ${activityTime.format(piece.start)}–${activityTime.format(piece.end)}`"
                :aria-label="`${piece.app.name}, ${activityTime.format(piece.start)} to ${activityTime.format(piece.end)}`"
                @click="selectedPiece = {name: piece.app.name, start: piece.start, end: piece.end}" />
            </div>
          </div>
          <div class="activity-hours" aria-hidden="true"><span>12 AM</span><span>6 AM</span><span>12 PM</span><span>6 PM</span><span>12 AM</span></div>
          <p v-if="selectedPiece" class="activity-selection" role="status">
            <b dir="auto">{{ selectedPiece.name }}</b> {{ activityTime.format(selectedPiece.start) }}–{{ activityTime.format(selectedPiece.end) }}
            <span>{{ formatActivityTime(selectedPiece.end - selectedPiece.start) }}</span>
          </p>
          <ul v-if="summary.total" class="activity-legend" aria-label="Estimated activity categories">
            <li v-for="(label, category) in activityCategories" v-show="summary.categories[category]" :key="category" :data-category="category">
              {{ label }} <b>{{ formatActivityTime(summary.categories[category]) }}</b>
            </li>
          </ul>
        </section>

        <section class="activity-section activity-schedule" aria-labelledby="activity-schedule-heading">
          <header>
            <div>
              <h2 id="activity-schedule-heading">Schedule</h2>
              <p v-if="report.schedule.connected">{{ report.schedule.availableSource }}</p>
              <p v-else>Use a selected calendar resource for Study and Focus suggestions.</p>
            </div>
            <div class="activity-schedule-actions">
              <template v-if="report.schedule.connected">
                <button type="button" :disabled="refreshingSchedule || busy" @click="refreshSchedule">{{ refreshingSchedule ? 'Refreshing…' : 'Refresh schedule' }}</button>
                <button type="button" :disabled="busy" @click="connectSchedule(false)">Disconnect</button>
              </template>
              <button v-else-if="report.schedule.availableSource" type="button" :disabled="busy || refreshingSchedule"
                @click="connectSchedule(true)">Use selected resource</button>
              <button v-else type="button" @click="emit('integrations')">Open Integrations</button>
            </div>
          </header>
          <p v-if="scheduleError || report.schedule.error" role="status">{{ scheduleError || report.schedule.error }}</p>
          <p v-else-if="!report.schedule.connected && report.schedule.availableSource">Selected in Integrations · {{ report.schedule.availableSource }}</p>
          <p v-else-if="report.schedule.connected && !report.schedule.upcoming.length">No current or upcoming blocks. Refresh to check the source.</p>
          <ul v-if="report.schedule.upcoming.length" class="activity-event-list">
            <li v-for="block in report.schedule.upcoming" :key="`${block.mode}/${block.startAt}/${block.endAt}`">
              <div><b>{{ dockModes[block.mode].label }}</b>
                <small class="activity-schedule-time">{{ activityDate.format(block.startAt) }} {{ activityTime.format(block.startAt) }}–{{ activityTime.format(block.endAt) }}</small>
              </div>
              <button v-if="report.schedule.current?.startAt === block.startAt && report.schedule.current?.mode === block.mode && appliedBlock !== block.startAt"
                type="button" @click="useMode(block.mode) && (appliedBlock = block.startAt)">Use {{ dockModes[block.mode].label }}</button>
            </li>
          </ul>
        </section>

        <section v-if="summary.apps.length" class="activity-section" aria-labelledby="activity-apps-heading">
          <h2 id="activity-apps-heading">Apps</h2>
          <div v-for="{app, elapsed} in summary.apps" :key="app.key" class="activity-app">
            <div class="activity-app-name"><b dir="auto">{{ app.name }}</b>
              <span class="activity-app-meter"><span :data-category="activityCategory(app, prefs)" :style="{width: `${100 * elapsed / summary.total}%`}" /></span>
            </div>
            <span class="activity-duration">{{ formatActivityTime(elapsed) }}</span>
            <select :value="prefs.categories[app.key] ?? ''" :aria-label="`Category for ${app.name}`" :disabled="busy"
              @change="edit({kind: 'category', key: app.key, category: (($event.target as HTMLSelectElement).value || null) as ActivityCategory | null})">
              <option value="">{{ activityCategories[estimatedActivityCategory(app)] }} (estimated)</option>
              <option v-for="(label, value) in activityCategories" :key="value" :value="value">{{ label }}</option>
            </select>
            <button type="button" :aria-label="`Exclude ${app.name}`" :disabled="busy" @click="exclude(app.key, app.name)">Exclude</button>
          </div>
        </section>

        <div class="activity-details">
          <section class="activity-section" aria-labelledby="activity-focus-heading">
            <h2 id="activity-focus-heading">Focus sessions <small v-if="summary.focusTime">{{ formatActivityTime(summary.focusTime) }}</small></h2>
            <p v-if="!summary.focus.length">Start a Focus timer from Taskbar modes to record your first session.</p>
            <ul v-else class="activity-event-list">
              <li v-for="session in summary.focus" :key="session.start">
                <time :datetime="new Date(session.start).toISOString()">{{ activityDate.format(session.start) }} {{ activityTime.format(session.start) }}</time>
                <b>{{ formatActivityTime(session.end - session.start) }}</b>
              </li>
            </ul>
          </section>
          <section class="activity-section" aria-labelledby="activity-suggestions-heading">
            <h2 id="activity-suggestions-heading">Mode suggestions</h2>
            <p v-if="!summary.suggestions.length">Suggestions appear when a sustained pattern matches Study or Focus.</p>
            <ol v-else class="activity-event-list">
              <li v-for="suggestion in summary.suggestions" :key="suggestion.id" class="activity-suggestion">
                <div><b>{{ dockModes[suggestion.mode].label }}</b>
                  <small>{{ activityDate.format(suggestion.id) }} {{ activityTime.format(suggestion.id) }}</small>
                  <p>{{ suggestion.reason }}</p>
                  <small v-if="suggestion.applied">Applied automatically</small>
                </div>
                <button v-if="report.current?.id === suggestion.id && !suggestion.applied && applied !== suggestion.id"
                  type="button" @click="useSuggestion">Use mode</button>
              </li>
            </ol>
          </section>
        </div>

        <details class="activity-settings" :open="settingsOpen" @toggle="settingsOpen = ($event.target as HTMLDetailsElement).open">
          <summary>Recording settings</summary>
          <p>Data stays on this device. Buzu records app names and time ranges.</p>
          <label><span>Automatically switch modes <small>Can switch from Everyday to a suggested mode. Your manual choice takes priority.</small></span>
            <input type="checkbox" :checked="prefs.automatic" :disabled="busy" @change="edit({kind: 'automatic', value: ($event.target as HTMLInputElement).checked})">
          </label>
          <label><span>Count as idle after</span>
            <select :value="prefs.idleMinutes" :disabled="busy" @change="edit({kind: 'idle', minutes: Number(($event.target as HTMLSelectElement).value)})">
              <option v-for="minutes in [1, 2, 5, 10, 15]" :key="minutes" :value="minutes">{{ minutes }} min</option>
            </select>
          </label>
          <label><span>Keep history for</span>
            <select :value="prefs.retentionDays" :disabled="busy" @change="retention(Number(($event.target as HTMLSelectElement).value)); ($event.target as HTMLSelectElement).value = String(prefs.retentionDays)">
              <option v-for="days in [7, 30, 90]" :key="days" :value="days">{{ days }} days</option>
            </select>
          </label>
          <div class="activity-exclusions">
            <h3>App exclusions</h3>
            <input v-model="findApp" type="search" aria-label="Find an app to exclude" placeholder="Find an installed app" @focus="loadApps">
            <p v-if="readingApps">Reading installed apps…</p>
            <p v-else-if="catalog && findApp.trim() && !found.length">No matching apps.</p>
            <ul v-if="found.length" class="activity-event-list">
              <li v-for="app in found" :key="app.key"><span dir="auto">{{ app.name }}</span><button type="button" :disabled="busy" @click="exclude(app.key, app.name)">Exclude</button></li>
            </ul>
            <ul v-if="Object.keys(prefs.excluded).length" class="activity-event-list">
              <li v-for="(name, key) in prefs.excluded" :key="key"><span dir="auto">{{ name }}</span>
                <button type="button" :disabled="busy" @click="edit({kind: 'exclusion', key, excluded: false})">Resume recording</button>
              </li>
            </ul>
          </div>
          <button type="button" :disabled="busy" @click="confirmation = { edit: {kind: 'clearHistory'}, text: 'Delete all saved activity, focus sessions, and mode suggestions?' }">Delete activity history</button>
        </details>

        <Teleport to="body">
            <dialog v-if="confirmation" ref="confirmDialog" class="activity-confirm" aria-labelledby="activity-confirm-heading"
              @cancel.prevent="confirmation = undefined">
              <h2 id="activity-confirm-heading">{{ confirmation.text }}</h2>
              <p v-if="error" role="alert">{{ error }}</p>
              <div><button type="button" autofocus :disabled="busy" @click="confirmation = undefined">Cancel</button>
                <button type="button" class="primary" :disabled="busy" @click="edit(confirmation.edit)">Confirm</button></div>
            </dialog>
        </Teleport>
      </div>
      <p v-else-if="!error" class="activity-message" role="status">Reading activity…</p>
    </template>
  </div>
</template>

<style src="./activity.css"></style>
