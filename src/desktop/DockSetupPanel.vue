<script setup lang="ts">
defineProps<{ busy: '' | 'windows' | 'fresh'; notice: string; again: boolean }>();
const emit = defineEmits<{ choose: ['windows' | 'fresh']; later: [] }>();
</script>

<template>
  <div class="dock-setup">
    <p class="dock-setup-lead">{{ again
      ? 'Choose what Everyday pins. This replaces its current pins; working sets and Legacy Lane stay as they are.'
      : 'How should Buzu’s taskbar start? Open apps always appear. You can change this later in Taskbar modes.' }}</p>
    <div class="dock-setup-choices" role="group" aria-label="Taskbar start">
      <button type="button" class="dock-setup-choice" :disabled="Boolean(busy)" @click="emit('choose', 'windows')">
        <span class="dock-setup-art" aria-hidden="true">
          <i v-for="n in 5" :key="n" :class="{ open: n === 2 }" />
        </span>
        <strong>{{ busy === 'windows' ? 'Reading Windows pins…' : 'Copy my Windows taskbar' }}</strong>
        <small>Everyday gets the apps pinned on your Windows taskbar, in the same order. Edit them any time.</small>
      </button>
      <button type="button" class="dock-setup-choice" :disabled="Boolean(busy)" @click="emit('choose', 'fresh')">
        <span class="dock-setup-art fresh" aria-hidden="true">
          <i class="open" /><i class="open" />
        </span>
        <strong>Start fresh</strong>
        <small>An empty Everyday bar with only the apps you have open. Pin what you like as you go.</small>
      </button>
    </div>
    <p v-if="notice" class="status" role="status">{{ notice }}</p>
    <button type="button" class="action dock-setup-later" :disabled="Boolean(busy)" @click="emit('later')">{{ again ? 'Cancel' : 'Ask me later' }}</button>
  </div>
</template>
