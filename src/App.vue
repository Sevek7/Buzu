<script setup lang="ts">
import {onBeforeUnmount,ref} from 'vue';
import BuzuPreview from './components/BuzuPreview.vue';
import SoundLab from './components/SoundLab.vue';
import FlameStudio from './flame/FlameStudio.vue';
const route=ref(location.hash);
const changeView=()=>{route.value=location.hash;};
window.addEventListener('hashchange',changeView);
onBeforeUnmount(()=>window.removeEventListener('hashchange',changeView));
</script>
<template><SoundLab v-if="route==='#sound-lab'"/><BuzuPreview v-else-if="route==='#classic'"/><FlameStudio v-else/></template>
