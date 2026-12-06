<script setup lang="ts">
import type { DockMode } from './dockModes';

defineProps<{ mode: DockMode | 'set' }>();
</script>

<template>
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.55"
    stroke-linejoin="round" stroke-linecap="round" aria-hidden="true">
    <path v-if="mode === 'focus'" d="M8 4H5a1 1 0 0 0-1 1v3m12-4h3a1 1 0 0 1 1 1v3M4 16v3a1 1 0 0 0 1 1h3m12-4v3a1 1 0 0 1-1 1h-3M12 9v6m-3-3h6"/>
    <path v-else-if="mode === 'study'" d="M12 7c-2.7-2.4-5.8-2.8-9-1.6v12.7c3.2-1.2 6.3-.8 9 1.6 2.7-2.4 5.8-2.8 9-1.6V5.4c-3.2-1.2-6.3-.8-9 1.6v12.5"/>
    <path v-else-if="mode === 'gaming'" d="M8 7h8a4.3 4.3 0 0 1 4.1 3.2l1.2 4.7a2.1 2.1 0 0 1-3.6 1.8l-1.8-2H8.1l-1.8 2a2.1 2.1 0 0 1-3.6-1.8l1.2-4.7A4.3 4.3 0 0 1 8 7Zm0 2.5v4m-2-2h4m6.3-.7h.1m2 1.7h.1"/>
    <path v-else-if="mode === 'set'" d="M3.5 9V6.5a1 1 0 0 1 1-1h5l2 2H19a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 17V9Zm0 1h17"/>
    <path v-else d="M4 5h6v6H4zM14 5h6v6h-6zM4 15h6v4H4zM14 15h6v4h-6z"/>
  </svg>
</template>
