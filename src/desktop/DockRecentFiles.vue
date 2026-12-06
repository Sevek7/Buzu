<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';

const props = defineProps<{ target: { kind: 'app'; id: number } | { kind: 'window'; id: string } }>();
const emit = defineEmits<{ opened: [] }>();
const files = ref<{ id: string; name: string }[]>([]);
const error = ref('');
const busy = ref(false);
let closed = false;

async function openFile(id: string) {
  if (closed || busy.value) return;
  busy.value = true;
  error.value = '';
  try {
    await invoke('dock_recent_files', { target: props.target, select: id });
    if (!closed) emit('opened');
  } catch (cause) {
    if (!closed) error.value = String(cause);
  } finally { busy.value = false; }
}

onMounted(async () => {
  try {
    const result = await invoke<typeof files.value>('dock_recent_files', { target: props.target });
    if (!closed) files.value = result;
  } catch {
    // App menus still work when Windows has no recent list for the target.
  }
});
onBeforeUnmount(() => { closed = true; });
</script>

<template>
  <section v-if="files.length" class="dock-recent" aria-label="Recent files">
    <h2 class="dock-panel-caption">Recent files</h2>
    <div class="dock-recent-files">
      <button v-for="file in files" :key="file.id" type="button" class="result" :disabled="busy" :title="file.name" @click="openFile(file.id)">
        <svg class="dock-app-row-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M6 3.75h7.5L18 8.25v12H6zM13.5 3.75v4.5H18M9 12h6m-6 4h6"/></svg>
        <span class="truncate" dir="auto">{{ file.name }}</span>
      </button>
    </div>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
  </section>
</template>
