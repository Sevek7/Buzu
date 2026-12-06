<script setup lang="ts">
import { computed } from 'vue';

const props = defineProps<{ name: string; index: number; count: number; vertical: boolean }>();
const emit = defineEmits<{ move: [by: -1 | 1] }>();
const directions = computed(() => [
  { by: -1 as const, label: props.vertical ? 'up' : 'left' },
  { by: 1 as const, label: props.vertical ? 'down' : 'right' },
]);
</script>

<template>
  <template v-if="count > 1 && index >= 0">
    <button v-for="direction in directions" :key="direction.by" type="button" class="app-option dock-reorder"
      :aria-label="`Move ${name} ${direction.label}`" :title="`Move ${direction.label}`"
      :disabled="index + direction.by < 0 || index + direction.by >= count" @click="emit('move', direction.by)">
      <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path v-if="vertical" :d="direction.by < 0 ? 'M10 15V5m-4 4 4-4 4 4' : 'M10 5v10m-4-4 4 4 4-4'"/>
        <path v-else :d="direction.by < 0 ? 'M15 10H5m4-4-4 4 4 4' : 'M5 10h10m-4-4 4 4-4 4'"/>
      </svg>
    </button>
  </template>
</template>
