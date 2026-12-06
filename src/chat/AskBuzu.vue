<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
const emit = defineEmits<{ review: [draft: string]; cancel: [] }>();
const excerpt = ref('');
const question = ref('Summarize this text.');
const input = ref<HTMLTextAreaElement>();
const draft = computed(() => `${question.value.trim()}\n\nSelected text:\n${excerpt.value.trim()}`);
const oversized = computed(() => new TextEncoder().encode(draft.value).length > 8000);
onMounted(()=>input.value?.focus());
function review() {
  if (!oversized.value && excerpt.value.trim() && question.value.trim()) emit('review',draft.value);
}
</script>

<template>
  <form class="ask-buzu" aria-label="Ask Buzu about text" @submit.prevent="review" @keydown.esc="emit('cancel')">
    <h2>Ask Buzu about text</h2>
    <label>Paste the text<textarea ref="input" v-model="excerpt" dir="auto" rows="7" maxlength="8000" placeholder="Paste a selection from another app"></textarea></label>
    <label>What should Buzu do?<input v-model="question" dir="auto" maxlength="400" required></label>
    <p v-if="oversized" role="alert">Shorten the text before continuing.</p>
    <div class="ask-buzu-buttons">
      <button type="button" @click="emit('cancel')">Cancel</button>
      <button class="chat-primary" :disabled="oversized||!excerpt.trim()||!question.trim()">Review in new chat</button>
    </div>
  </form>
</template>
