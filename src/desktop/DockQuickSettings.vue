<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import SurfaceThemeChoices from './SurfaceThemeChoices.vue';
import type { DockQuickChange, TaskbarBehavior, TaskbarEdge } from './desktopState';
import { dockThemes, type DockTheme } from './dockPreferences';

const props = defineProps<{
  theme: DockTheme;
  scale: number;
  edge: TaskbarEdge;
  behavior: TaskbarBehavior;
  genieMinimize: boolean;
  keepOpenApps: boolean;
  magnifyIcons: boolean;
  replacing: boolean;
  saving: boolean;
}>();
const emit = defineEmits<{
  change: [DockQuickChange]; theme: [DockTheme]; keepOpenApps: [boolean]; magnifyIcons: [boolean]; settings: []; restore: [];
}>();

const size = ref(props.scale);
watch(() => [props.scale, props.saving] as const, ([scale, saving]) => {
  if (!saving) size.value = scale;
});
const themeLabel = computed(() => dockThemes.find(theme => theme.id === props.theme)?.label);
const positions = [
  { id: 'left', label: 'Left', path: 'M6 7v10' },
  { id: 'bottom', label: 'Bottom', path: 'M6 17h12' },
  { id: 'right', label: 'Right', path: 'M18 7v10' },
] as const;
const behaviors = [
  { id: 'float', label: 'Float', description: 'Float over windows' },
  { id: 'reserve', label: 'Reserve', description: 'Reserve screen space' },
  { id: 'hide', label: 'Auto-hide', description: 'Hide for full screen' },
] as const;

function saveSize(event: Event) {
  const value = (event.target as HTMLInputElement).valueAsNumber;
  if (value !== props.scale) emit('change', { kind: 'scale', value });
}
</script>

<template>
  <div class="dock-quick-body">
    <div class="dock-quick-theme">
      <div class="dock-quick-label"><span>Theme</span><span class="dock-quick-value">{{ themeLabel }}</span></div>
      <SurfaceThemeChoices label="Taskbar theme" :value="theme" compact @select="emit('theme', $event)" />
    </div>

    <div class="dock-quick-row">
      <label for="dock-quick-size">Size</label>
      <div class="dock-quick-range">
        <input id="dock-quick-size" type="range" min="60" max="120" step="5" :value="size"
          :aria-valuetext="`${size}%`" :disabled="saving"
          @input="size = ($event.target as HTMLInputElement).valueAsNumber" @change="saveSize" />
        <output for="dock-quick-size">{{ size }}%</output>
      </div>
    </div>

    <div class="dock-quick-row">
      <span>Position</span>
      <div class="dock-quick-segments" role="group" aria-label="Screen edge">
        <button v-for="position in positions" :key="position.id" type="button" :aria-pressed="edge === position.id"
          :disabled="saving" @click="emit('change', { kind: 'edge', value: position.id })">
          <svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="3"/><path :d="position.path"/></svg>
          {{ position.label }}
        </button>
      </div>
    </div>

    <div class="dock-quick-row">
      <span>Behavior</span>
      <div class="dock-quick-segments" role="group" aria-label="Window behavior">
        <button v-for="choice in behaviors" :key="choice.id" type="button" :aria-pressed="behavior === choice.id"
          :disabled="saving" :title="choice.description" @click="emit('change', { kind: 'behavior', value: choice.id })">
          {{ choice.label }}
        </button>
      </div>
    </div>

    <div class="dock-quick-toggles">
      <button type="button" role="switch" :aria-checked="keepOpenApps" title="Show running apps in every taskbar mode"
        @click="emit('keepOpenApps', !keepOpenApps)">
        <svg viewBox="0 0 24 24" aria-hidden="true"><rect x="4" y="8" width="13" height="12" rx="2"/><path d="M8 4h10a2 2 0 0 1 2 2v10"/></svg>
        <span>Keep open apps</span><span class="dock-quick-switch" aria-hidden="true" />
      </button>
      <button type="button" role="switch" :aria-checked="genieMinimize" :disabled="saving" title="Fold windows into their icons when minimizing"
        @click="emit('change', { kind: 'genieMinimize', value: !genieMinimize })">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5h16c-1 6-7 6-7 11h-2c0-5-6-5-7-11Zm4 15h8"/></svg>
        <span>Genie animation</span><span class="dock-quick-switch" aria-hidden="true" />
      </button>
      <button type="button" role="switch" :aria-checked="magnifyIcons" title="Enlarge app icons under the pointer"
        @click="emit('magnifyIcons', !magnifyIcons)">
        <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="10" cy="10" r="5.5"/><path d="m14 14 5 5M8 10h4m-2-2v4"/></svg>
        <span>Magnify icons</span><span class="dock-quick-switch" aria-hidden="true" />
      </button>
    </div>
  </div>
  <footer class="dock-quick-footer">
    <button class="action" type="button" @click="emit('settings')">
      All settings
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 18 18 6M9 6h9v9"/></svg>
    </button>
    <button v-if="replacing" class="action dock-quick-restore" type="button" @click="emit('restore')">Restore Windows taskbar</button>
  </footer>
</template>
