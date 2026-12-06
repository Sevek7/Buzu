<script setup lang="ts">
import type {DesktopSettings} from './desktopState';
import {dockThemes} from './dockPreferences';
defineProps<{settings:DesktopSettings;floatingSize:number;headOnly:boolean;ecoActive:boolean}>();
const emit=defineEmits<{edit:[key:string,value:unknown];resize:[width:number];display:[headOnly:boolean]}>();
const rates=[15,30,60,90,120,160,'unlimited'] as const;
</script>
<template>
 <div class="island-quick-settings">
  <div class="quick-pair">
   <label class="quick-choice"><span>Island theme</span><select :value="settings.island.theme" @change="emit('edit','island.theme',($event.target as HTMLSelectElement).value)"><option v-for="theme in dockThemes" :key="theme.id" :value="theme.id">{{theme.label}}</option></select></label>
   <label class="quick-body" title="Applies when Buzu is floating"><span>Full body<small>When floating</small></span><input class="island-switch" type="checkbox" role="switch" aria-label="Show full body when floating" :checked="!headOnly" @change="emit('display',!headOnly)"></label>
  </div>
  <div class="quick-position">
   <label class="quick-size" for="quick-size"><span>Floating size <span class="quick-size-value" aria-hidden="true">{{floatingSize}} px</span></span><input id="quick-size" type="range" min="80" max="280" step="10" :aria-valuetext="`${floatingSize} pixels`" :value="floatingSize" @change="emit('resize',Number(($event.target as HTMLInputElement).value))"></label>
  </div>
  <div class="quick-pair">
   <label class="quick-choice"><span>Mouse tracking</span><select :value="settings.island.tracking" @change="emit('edit','island.tracking',($event.target as HTMLSelectElement).value)"><option value="off">Off</option><option value="eyes">Eyes only</option><option value="head">Eyes &amp; head</option></select></label>
   <label class="quick-choice"><span>Drawing FPS</span><select :value="settings.fps" :aria-describedby="ecoActive?'quick-eco-limit':undefined" @change="emit('edit','fps',($event.target as HTMLSelectElement).value==='unlimited'?'unlimited':Number(($event.target as HTMLSelectElement).value))"><option v-for="fps in rates" :key="fps" :value="fps">{{fps==='unlimited'?'Unlimited':fps}}</option></select></label>
  </div>
 </div>
</template>
<style scoped>
.island-quick-settings { display: grid; gap: 7px; font-size: 12px; }
.quick-pair { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
.quick-pair > label, .quick-position { min-width: 0; padding: 6px 9px; border: 1px solid var(--panel-line); border-radius: 10px; background: var(--island-control-surface); }
.quick-size { display: grid; gap: 2px; min-width: 0; }
.quick-size > span { display: flex; justify-content: space-between; gap: 6px; font-weight: 600; }
.quick-size-value { color: var(--panel-muted); font-variant-numeric: tabular-nums; }
.quick-size input { width: 100%; max-width: none; margin: 0; height: 17px; accent-color: var(--panel-gold); }
.quick-body { display: flex; align-items: center; justify-content: space-between; gap: 8px; cursor: pointer; }
.quick-body small { display: block; margin-top: 3px; font-size: 10px; color: var(--panel-muted); }
.quick-choice { display: grid; gap: 5px; }
.quick-choice > span, .quick-body > span { font-weight: 600; }
.quick-choice select { min-width: 0; max-width: none; width: 100%; padding: 4px 5px; border-radius: 6px; font: inherit; }
</style>
