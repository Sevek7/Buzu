<script setup lang="ts">
defineProps<{ source?: string | null }>();
</script>

<template>
  <img v-if="source" :src="source" alt="" draggable="false">
  <svg v-else class="app-glyph" viewBox="0 0 32 32" fill="none" aria-hidden="true">
    <rect x="4" y="5" width="24" height="22" rx="6" fill="currentColor" fill-opacity=".15" stroke="currentColor" stroke-width="1.5"/>
    <path d="M4 12h24M9 8.5h.1m3.4 0h.1M11 19.5h10" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>
  </svg>
</template>
