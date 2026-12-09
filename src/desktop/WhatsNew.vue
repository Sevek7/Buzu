<script setup lang="ts">
import {computed,ref} from 'vue';
import {appVersion,releaseNotes} from 'virtual:buzu-release-notes';
import SettingsGroup from './SettingsGroup.vue';
import {noteSegments,noteSummary} from './whatsNew';

/** `acknowledge` shows a "Got it" button (the one-time card after an update). */
defineProps<{acknowledge?:boolean}>();
const emit=defineEmits<{done:[]}>();
const open=ref(new Set<number>());
const items=computed(()=>(releaseNotes?.bullets??[]).map((bullet:string,index:number)=>({index,segments:noteSegments(bullet),...noteSummary(bullet)})));
function toggle(index:number){const next=new Set(open.value);if(!next.delete(index))next.add(index);open.value=next;}
</script>

<template>
 <SettingsGroup :title="`What’s new in Buzu ${appVersion}`" icon="updates">
  <p v-if="!items.length" class="group-intro">There are no release notes for this version.</p>
  <ul v-else class="whats-new-list">
   <li v-for="item in items" :key="item.index" dir="auto">
    <template v-if="!item.long||open.has(item.index)"><template v-for="(part,i) in item.segments" :key="i"><strong v-if="part.strong">{{part.text}}</strong><template v-else>{{part.text}}</template></template></template>
    <template v-else>{{item.short}}</template>
    <button v-if="item.long" type="button" class="whats-new-more" :aria-expanded="open.has(item.index)" @click="toggle(item.index)">{{open.has(item.index)?'Less':'More'}}</button>
   </li>
  </ul>
  <div v-if="acknowledge" class="button-row"><button class="primary" type="button" @click="emit('done')">Got it</button></div>
 </SettingsGroup>
</template>

<style scoped>
.whats-new-list{margin:4px 0 8px;padding-left:18px;display:grid;gap:8px;font-size:12.5px;line-height:1.5;max-width:76ch}
.whats-new-more{margin-left:6px;padding:0 6px;min-height:0;font-size:11.5px;background:none;border:none;color:var(--accent,inherit);text-decoration:underline;cursor:pointer}
</style>
