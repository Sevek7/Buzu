<script setup lang="ts">
import {ref,watch} from 'vue';
const isDark=ref((()=>{try{const saved=localStorage.getItem('buzu-theme');if(saved==='dark'||saved==='light')return saved==='dark';}catch{}return window.matchMedia('(prefers-color-scheme: dark)').matches;})());
watch(isDark,value=>{const theme=value?'dark':'light';document.documentElement.dataset.theme=theme;try{localStorage.setItem('buzu-theme',theme);}catch{}},{immediate:true});
</script>
<template>
  <button class="controls-toggle theme-toggle" :aria-label="isDark?'Switch to light mode':'Switch to dark mode'" @click="isDark=!isDark">
    <svg viewBox="0 0 20 20" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><template v-if="isDark"><circle cx="10" cy="10" r="3.5"/><path d="M10 1v2M10 17v2M1 10h2M17 10h2M3.6 3.6 5 5M15 15l1.4 1.4M3.6 16.4 5 15M15 5l1.4-1.4"/></template><path v-else d="M16.8 12.3A7.1 7.1 0 0 1 7.7 3.2a7.1 7.1 0 1 0 9.1 9.1Z"/></svg>
    <span>{{isDark?'Light mode':'Dark mode'}}</span>
  </button>
</template>
