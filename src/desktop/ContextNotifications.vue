<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { contextDate, previewClock, updateContext, useContext, type ClockPreferences, type ContextPreferences, type ContextSettings, type Inbox } from './contextClient';
import SettingsGroup from './SettingsGroup.vue';

const available = isTauri();
const { data: inbox, error: inboxError, refresh: refreshInbox } = useContext<Inbox>('context_inbox', () => true);
const { data: settings, error: settingsError, refresh: refreshSettings } = useContext<ContextSettings>('context_settings', () => true);
const preferences = ref<ContextPreferences>();
const clock = ref<ClockPreferences>();
const title = ref('');
const minutes = ref(25);
const kind = ref<'focus' | 'reminder'>('reminder');
const onScreen = ref(false);
const busy = ref(false);
const error = ref('');
const unreadOnly = ref(false);
const notices = computed(() => inbox.value?.items.filter(notice => !unreadOnly.value || !notice.read) ?? []);
const reminders = computed(() => [...(settings.value?.reminders ?? [])].sort((a,b) => a.dueAt-b.dueAt));
watch(() => settings.value?.preferences, (value, previous) => {
  if (value && JSON.stringify(value) !== JSON.stringify(previous)) preferences.value = { ...value };
});
watch(() => settings.value?.clock, (value, previous) => {
  if (value && JSON.stringify(value) !== JSON.stringify(previous)) {
    clock.value = { ...value, quietHours: value.quietHours ? { ...value.quietHours } : null };
  }
});
const presets = [
  { label: '5 min break', title: 'Break time is over', minutes: 5, focus: false },
  { label: '25 min focus', title: 'Focus sprint complete', minutes: 25, focus: true },
  { label: '50 min deep focus', title: 'Deep focus session complete', minutes: 50, focus: true },
] as const;
type Change = Parameters<typeof updateContext>[0];
async function apply(change: Change) {
  if (busy.value) return;
  busy.value = true;
  error.value = '';
  try {
    await updateContext(change);
    if (change.action === 'schedule' && change.title === title.value) title.value = '';
    await Promise.all([refreshInbox(), refreshSettings()]);
  } catch (cause) { error.value = String(cause); }
  finally { busy.value = false; }
}
function toggleQuietHours(event: Event) {
  if (!clock.value) return;
  clock.value.quietHours = (event.target as HTMLInputElement).checked ? { start: 22, end: 8 } : null;
}
async function showClockPreview() {
  if (!clock.value || busy.value) return;
  busy.value = true;
  error.value = '';
  try { await previewClock(clock.value.face, clock.value.sound); }
  catch (cause) { error.value = String(cause); }
  finally { busy.value = false; }
}
</script>

<template>
  <p v-if="!available" class="preview-banner">Open Buzu for Windows to use the inbox and reminders.</p>
  <p v-if="error||inboxError||settingsError" role="alert" class="dashboard-alert">{{error||inboxError||settingsError}}</p>
  <SettingsGroup title="Hourly clock" icon="notifications">
    <form v-if="clock" class="context-form" @submit.prevent="apply({action:'clock',preferences:clock})">
      <label class="context-check"><input v-model="clock.enabled" type="checkbox"> Announce the hour on screen</label>
      <label class="context-check"><input v-model="clock.sound" type="checkbox"> Play a soft tick-tock</label>
      <label class="context-inline-field">Clock style
        <select v-model="clock.face">
          <option value="orbit">Orbit</option>
          <option value="flip">Flip</option>
          <option value="pulse">Pulse</option>
        </select>
      </label>
      <label class="context-check"><input type="checkbox" :checked="!!clock.quietHours" @change="toggleQuietHours"> Use quiet hours</label>
      <div v-if="clock.quietHours" class="context-row context-fields">
        <label>Start hour<input v-model.number="clock.quietHours.start" type="number" min="0" max="23" required></label>
        <label>End hour<input v-model.number="clock.quietHours.end" type="number" min="0" max="23" required></label>
      </div>
      <p class="group-intro">Announces only on the hour, such as 12:00 or 1:00. Focus timers and quiet mode pause announcements.</p>
      <div class="button-row">
        <button type="submit" class="primary" :disabled="busy">Save clock</button>
        <button type="button" :disabled="busy" @click="showClockPreview">Preview 12:00</button>
      </div>
    </form>
  </SettingsGroup>
  <SettingsGroup title="Inbox" icon="notifications">
    <div class="context-row context-inbox-tools">
      <label class="context-check"><input v-model="unreadOnly" type="checkbox"> Unread only</label>
      <button :disabled="!inbox?.unread||busy" @click="apply({action:'readAll'})">Mark all read</button>
    </div>
    <p v-if="!notices.length" class="group-intro">{{unreadOnly ? 'No unread notifications.' : 'No notifications yet.'}}</p>
    <ul v-else class="context-list">
      <li v-for="notice in notices" :key="notice.id" :class="{ 'context-unread': !notice.read }">
        <div class="context-row"><strong dir="auto">{{notice.title}}</strong><time>{{contextDate.format(notice.createdAt)}}</time></div>
        <p dir="auto">{{notice.detail}}</p>
        <div class="context-row context-notice-tools">
          <small dir="auto">{{notice.source}}</small>
          <button v-if="!notice.read" :disabled="busy" @click="apply({action:'read',id:notice.id})">Mark read</button>
          <button v-if="notice.reminder" :disabled="busy" @click="apply({action:'snooze',id:notice.id})">Snooze 10 min</button>
          <button :disabled="busy" @click="apply({action:'dismiss',id:notice.id})">Dismiss</button>
        </div>
      </li>
    </ul>
  </SettingsGroup>
  <SettingsGroup title="Reminders & focus" icon="performance">
    <div class="button-row">
      <button v-for="preset in presets" :key="preset.minutes" :disabled="!settings||busy"
        @click="apply({action:'schedule',title:preset.title,minutes:preset.minutes,focus:preset.focus,onScreen:true})">{{preset.label}}</button>
    </div>
    <form class="context-form" @submit.prevent="apply({action:'schedule',title,minutes,focus:kind==='focus',onScreen})">
      <label>Title<input v-model="title" maxlength="100" required dir="auto" placeholder="What should Buzu remind you about?"></label>
      <div class="context-row context-fields">
        <label>Type<select v-model="kind"><option value="reminder">Reminder</option><option value="focus">Focus timer</option></select></label>
        <label>Minutes<input v-model.number="minutes" type="number" min="1" max="10080" required></label>
        <button class="primary" :disabled="!settings||busy||!title.trim()">{{kind==='focus'?'Start focus timer':'Schedule reminder'}}</button>
      </div>
      <label class="context-check"><input v-model="onScreen" type="checkbox"> Show on screen when due</label>
    </form>
    <ul v-if="reminders.length" class="context-list context-scheduled">
      <li v-for="reminder in reminders" :key="reminder.id">
        <div class="context-row"><strong dir="auto">{{reminder.title}}</strong><button :disabled="busy" @click="apply({action:'cancelReminder',id:reminder.id})">Cancel</button></div>
        <small>{{reminder.focus?'Focus ends':'Due'}} {{contextDate.format(reminder.dueAt)}}{{reminder.onScreen?' · On screen':''}}</small>
      </li>
    </ul>
  </SettingsGroup>
  <SettingsGroup title="Heartbeat & quiet time" icon="behavior">
    <form v-if="preferences" class="context-form" @submit.prevent="apply({action:'preferences',preferences})">
      <label class="context-check"><input v-model="preferences.heartbeat" type="checkbox"> Check the connected resource automatically</label>
      <label class="context-inline-field">Check interval in minutes <input v-model.number="preferences.intervalMinutes" type="number" min="5" max="240" required :disabled="!preferences.heartbeat"></label>
      <label class="context-check"><input v-model="preferences.localSummary" type="checkbox"> Summarize changed context with local Qwen 0.8B, when installed</label>
      <label class="context-check"><input v-model="preferences.useSourceInLocalChat" type="checkbox"> Include the latest connected-resource update in local replies</label>
      <label class="context-check"><input v-model="preferences.quiet" type="checkbox"> Keep updates in the inbox without showing a badge on the island</label>
      <label class="context-check"><input v-model="preferences.respectWindows" type="checkbox"> Respect Windows presentation and availability signals</label>
      <p v-if="settings?.heartbeat.nextCheckAt" class="group-intro">Next check {{contextDate.format(settings.heartbeat.nextCheckAt)}}.</p>
      <p v-else-if="!settings?.source?.resource" class="group-intro">Automatic checks begin after you connect a resource in Integrations.</p>
      <button class="primary" :disabled="busy">Save preferences</button>
    </form>
  </SettingsGroup>
</template>
