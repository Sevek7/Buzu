<script setup lang="ts">
import {dockThemes,type DockTheme} from './dockPreferences';

defineProps<{label:string; value:DockTheme; compact?:boolean}>();
const emit=defineEmits<{select:[theme:DockTheme]}>();
</script>

<template>
 <div class="dock-theme-grid" role="group" :aria-label="label" :data-compact="compact || undefined">
  <button v-for="theme in dockThemes" :key="theme.id" type="button"
   :aria-pressed="value===theme.id" :aria-label="compact ? theme.label : undefined" :title="compact ? theme.label : undefined" @click="emit('select',theme.id)">
   <span class="dock-theme-swatch" aria-hidden="true"
    :style="{'--sample-top':theme.swatches[0],'--sample-bottom':theme.swatches[1],'--sample-accent':theme.swatches[2]}"><i/><i/><i/></span>
   <strong v-if="!compact">{{theme.label}}</strong>
  </button>
 </div>
</template>
