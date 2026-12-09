<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue';
import DockModeIcon from './DockModeIcon.vue';
import { dockModes, focusMinutes, maxModeApps, maxWorkingSetName, maxWorkingSets, workingSetName,
  windowsPinsSetName, type DockMode, type DockWorkingSet, type ModeApp } from './dockModes';
import { suggestionContexts, workContexts } from './dockSuggestions';
import type { ActivitySuggestion, ScheduledBlock } from './activity';

const props = defineProps<{
  active: DockMode;
  activeSet: string | null;
  sets: DockWorkingSet[];
  apps: ModeApp[];
  allowed: Set<string> | null;
  minutesLeft: number;
  hasCustomApps: boolean;
  loading: boolean;
  activitySuggestion: ActivitySuggestion | null;
  scheduledBlock: ScheduledBlock | null;
  automaticMode?: 'focus' | 'study';
  importingWindowsPins: boolean;
  windowsPinsNotice: string;
}>();
const emit = defineEmits<{
  select: [DockMode]; toggleApp: [string]; reset: []; timer: []; allApps: [];
  selectSet: [string]; saveSet: [DockWorkingSet]; removeSet: [string];
  activity: []; undoAutomatic: [];
  importWindowsPins: []; setupEveryday: [];
}>();
const choices = Object.keys(dockModes) as DockMode[];
const editing = ref(false);
const draft = ref<DockWorkingSet>();
const removing = ref(false);
const filter = ref('');
const search = ref<HTMLInputElement>();
const nameField = ref<HTMLInputElement>();
const selected = computed(() => draft.value ? new Set(draft.value.apps) : props.allowed);
const editingApps = computed(() => editing.value || Boolean(draft.value));
const windowsPinsSet = computed(() => props.sets.find(set => set.source === 'windows-taskbar'));
const cleanName = computed(() => workingSetName(draft.value?.name ?? ''));
const duplicateName = computed(() => props.sets.some(set =>
  set.id !== draft.value?.id && set.name.toLowerCase() === cleanName.value.toLowerCase()));
const filtered = computed(() => {
  const query = filter.value.trim().toLocaleLowerCase();
  return props.apps.filter(app => !query || app.name.toLocaleLowerCase().includes(query));
});

watch([() => props.active, () => props.activeSet], () => {
  editing.value = false;
  filter.value = '';
});

async function edit() {
  editing.value = !editing.value;
  if (editing.value) {
    await nextTick();
    search.value?.focus();
  }
}

async function editSet(set?: DockWorkingSet) {
  draft.value = set ? { ...set, apps: [...set.apps] }
    : { id: `set:${crypto.randomUUID()}`, name: '', apps: [], context: null };
  filter.value = '';
  removing.value = false;
  await nextTick();
  nameField.value?.focus();
}

function chooseApp(key: string) {
  if (!draft.value) {
    emit('toggleApp', key);
    return;
  }
  const apps = new Set(draft.value.apps);
  if (!apps.delete(key) && apps.size < maxModeApps) apps.add(key);
  draft.value.apps = [...apps];
}

async function saveSet() {
  if (!draft.value || !cleanName.value || duplicateName.value) return;
  const set = { ...draft.value, name: cleanName.value };
  emit('saveSet', set);
  await nextTick();
  const saved = props.sets.find(item => item.id === set.id);
  if (saved?.name === set.name && saved.context === set.context && saved.apps.join() === set.apps.join()) draft.value = undefined;
}

async function removeSet() {
  if (!draft.value) return;
  if (!removing.value) {
    removing.value = true;
    return;
  }
  const { id } = draft.value;
  emit('removeSet', id);
  await nextTick();
  if (!props.sets.some(set => set.id === id)) draft.value = undefined;
}
</script>

<template>
  <div class="mode-panel-content">
    <div v-if="!editingApps" class="mode-picker-scroll">
      <div v-if="automaticMode || ((scheduledBlock || activitySuggestion) && active === 'everyday' && !activeSet)" class="working-set-heading">
        <span v-if="automaticMode">{{ dockModes[automaticMode].label }} selected automatically</span>
        <span v-else-if="scheduledBlock">{{ dockModes[scheduledBlock.mode].label }} is on your schedule now</span>
        <span v-else>{{ activitySuggestion?.reason }}</span>
        <button v-if="automaticMode" class="action" type="button" @click="emit('undoAutomatic')">Undo</button>
        <button v-else-if="scheduledBlock" class="action" type="button" @click="emit('select', scheduledBlock.mode)">
          Use {{ dockModes[scheduledBlock.mode].label }}
        </button>
        <button v-else-if="activitySuggestion" class="action" type="button" @click="emit('select', activitySuggestion.mode)">
          Use {{ dockModes[activitySuggestion.mode].label }}
        </button>
      </div>
      <div class="mode-grid" role="group" aria-label="Taskbar modes">
        <button v-for="mode in choices" :key="mode" class="mode-choice" type="button" :aria-pressed="!activeSet && active === mode"
          @click="emit('select', mode)">
          <DockModeIcon :mode="mode" />
          <span><strong>{{ dockModes[mode].label }}</strong><small>{{ dockModes[mode].description }}</small></span>
          <svg v-if="!activeSet && active === mode" class="mode-check" viewBox="0 0 20 20" fill="none" stroke="currentColor"
            stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m4 10 4 4 8-8"/></svg>
        </button>
      </div>
      <div class="working-set-heading">
        <strong>Working sets</strong>
        <button type="button" class="action" :disabled="sets.length >= maxWorkingSets" @click="editSet()">New set</button>
      </div>
      <div v-if="sets.length" class="working-set-list" role="group" aria-label="Saved working sets">
        <div v-for="set in sets" :key="set.id" class="working-set-row" :data-active="set.id === activeSet || undefined">
          <button type="button" class="working-set-select" :aria-pressed="set.id === activeSet" @click="emit('selectSet', set.id)">
            <DockModeIcon mode="set" />
            <span class="truncate" dir="auto" :title="set.name">{{ set.name }}</span>
            <small>{{ set.apps.length }} {{ set.apps.length === 1 ? 'app' : 'apps' }}</small>
          </button>
          <button type="button" class="utility working-set-edit" :aria-label="`Edit ${set.name}`" title="Edit set" @click="editSet(set)">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m14.5 5.5 4 4M5 19l4.7-1 9.6-9.6a2.8 2.8 0 0 0-4-4L5.7 14z"/></svg>
          </button>
        </div>
      </div>
      <div class="working-set-heading">
        <button type="button" class="action" :disabled="importingWindowsPins || (!windowsPinsSet && sets.length >= maxWorkingSets)"
          @click="emit('importWindowsPins')">
          {{ importingWindowsPins ? 'Reading Windows pins…' : windowsPinsSet ? `Refresh ${windowsPinsSet.name}` : `Import Windows pins · ${windowsPinsSetName}` }}
        </button>
      </div>
      <p v-if="windowsPinsNotice" class="status" role="status">{{ windowsPinsNotice }}</p>
      <div class="working-set-heading">
        <span class="status-inline">Everyday: copy your Windows pins or start empty</span>
        <button type="button" class="action" @click="emit('setupEveryday')">Set up Everyday…</button>
      </div>
    </div>
    <template v-else>
      <div v-if="draft" class="working-set-fields">
        <input ref="nameField" v-model="draft.name" class="search" type="text"
          :maxlength="maxWorkingSetName" placeholder="Set name" aria-label="Working set name" :aria-invalid="duplicateName || undefined">
        <select v-model="draft.context" class="search" aria-label="Suggestion category">
          <option :value="null">No suggestions</option>
          <option v-for="context in suggestionContexts" :key="context" :value="context">{{ workContexts[context] }}</option>
        </select>
      </div>
      <p v-if="duplicateName" class="status working-set-error" role="status">That name is already in use.</p>
      <div class="mode-editor-top">
        <button v-if="!draft" type="button" class="action" @click="edit">Back</button>
        <input ref="search" v-model="filter" class="search" type="search" aria-label="Find apps" placeholder="Find an app">
      </div>
      <div class="mode-app-list" :aria-label="`${draft?.name || dockModes[active].label} apps`" role="group">
        <label v-for="app in filtered" :key="app.key" class="mode-app-choice">
          <span class="truncate" dir="auto" :title="app.name">{{ app.name }}</span>
          <input type="checkbox" :checked="selected?.has(app.key) ?? false"
            :disabled="(selected?.size ?? 0) >= maxModeApps && !selected?.has(app.key)" @change="chooseApp(app.key)">
        </label>
        <p v-if="!filtered.length" class="status">{{ loading ? 'Reading installed apps…' : 'No matching apps.' }}</p>
      </div>
    </template>
    <footer class="mode-footer">
      <template v-if="draft">
        <button type="button" class="action" @click="draft = undefined">Cancel</button>
        <button v-if="sets.some(set => set.id === draft?.id)" type="button" class="action" @click="removeSet">
          {{ removing ? 'Confirm removal' : 'Remove set' }}
        </button>
        <button type="button" class="action mode-all" :disabled="!cleanName || duplicateName" @click="saveSet">
          Save set · {{ draft.apps.length }}
        </button>
      </template>
      <button v-if="!activeSet && active !== 'everyday' && !editingApps" type="button" class="action" @click="edit">
        Choose apps<span v-if="allowed?.size"> · {{ allowed.size }}</span>
      </button>
      <button v-if="editing && !draft && hasCustomApps" type="button" class="action" @click="emit('reset')">Use defaults</button>
      <button v-if="!activeSet && active === 'focus' && !editingApps" type="button" class="action mode-timer" @click="emit('timer')">
        {{ minutesLeft ? `End timer · ${minutesLeft} min left` : `Start ${focusMinutes} min timer` }}
      </button>
      <button v-if="!editingApps" type="button" class="action mode-all" @click="emit('allApps')">All apps</button>
      <button v-if="!editingApps" type="button" class="action" @click="emit('activity')">Activity</button>
    </footer>
  </div>
</template>
