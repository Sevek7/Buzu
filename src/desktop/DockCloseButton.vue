<script setup lang="ts">
defineProps<{ label: string; all?: boolean; busy?: boolean }>();
defineEmits<{ close: [] }>();
</script>

<template>
  <button type="button" class="dock-window-close" :aria-label="label" :title="label"
    :disabled="busy" @click="$emit('close')">
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5"
      stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path v-if="all" d="M7 4h7.5A1.5 1.5 0 0 1 16 5.5V13M4 8.5A1.5 1.5 0 0 1 5.5 7h6A1.5 1.5 0 0 1 13 8.5v6a1.5 1.5 0 0 1-1.5 1.5h-6A1.5 1.5 0 0 1 4 14.5ZM7 10l3 3m0-3-3 3" />
      <path v-else d="m6 6 8 8m0-8-8 8" />
    </svg>
  </button>
</template>
