<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue';

const props = defineProps<{ title: string; animated: boolean }>();
const viewport = ref<HTMLElement>();
const text = ref<HTMLElement>();
const duration = ref(0);
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
let observer: ResizeObserver | undefined;

function measure() {
  const width = viewport.value?.clientWidth ?? 0;
  const textWidth = text.value?.scrollWidth ?? 0;
  duration.value = props.animated && !reducedMotion.matches && width > 0 && textWidth > width
    ? Math.max(6, textWidth / 32)
    : 0;
}

watch(() => [props.title, props.animated], measure, { flush: 'post' });
onMounted(() => {
  if (viewport.value) {
    observer = new ResizeObserver(measure);
    observer.observe(viewport.value);
  }
  reducedMotion.addEventListener('change', measure);
  measure();
});
onBeforeUnmount(() => {
  observer?.disconnect();
  reducedMotion.removeEventListener('change', measure);
});
</script>

<template>
  <span ref="viewport" class="compact-caption compact-media-title">
    <span :key="title" class="compact-media-track"
      :class="{ 'is-scrolling': duration > 0 }"
      :style="duration ? { animationDuration: `${duration}s` } : undefined">
      <span ref="text" class="compact-media-text" dir="auto">{{ title }}</span>
      <span v-if="duration" class="compact-media-text" dir="auto" aria-hidden="true">{{ title }}</span>
    </span>
  </span>
</template>

<style scoped>
.compact-media-title { display: block; width: 100%; }
.compact-media-track, .compact-media-text { display: block; }
.compact-media-text { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.is-scrolling {
  --title-half-gap: 11px;
  display: flex;
  width: max-content;
  gap: calc(var(--title-half-gap) * 2);
  animation: island-media-scroll 6s linear .7s infinite;
}
@keyframes island-media-scroll {
  to { transform: translateX(calc(-50% - var(--title-half-gap))); }
}
@media (prefers-reduced-motion: reduce) {
  .is-scrolling { display: block; width: auto; animation: none; }
  .is-scrolling [aria-hidden=true] { display: none; }
}
</style>
