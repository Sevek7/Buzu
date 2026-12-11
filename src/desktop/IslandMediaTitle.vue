<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { textDirection } from './textDirection';

const props = defineProps<{ title: string; animated: boolean }>();
const viewport = ref<HTMLElement>();
const text = ref<HTMLElement>();
const duration = ref(0);
// The title starts, is cut off and scrolls from its own reading start, so an
// Arabic title never shows its last words first.
const dir = computed(() => textDirection(props.title));
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
let observer: ResizeObserver | undefined;

function measure() {
  const width = viewport.value?.clientWidth ?? 0;
  const textWidth = text.value?.scrollWidth ?? 0;
  duration.value = props.animated && !reducedMotion.matches && width > 0 && textWidth > width
    ? Math.max(8, textWidth / 24)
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
  <span ref="viewport" class="compact-caption compact-media-title" :dir="dir" :title="title">
    <span :key="title" class="compact-media-track" :dir="dir"
      :class="{ 'is-scrolling': duration > 0 }"
      :style="duration ? { animationDuration: `${duration}s` } : undefined">
      <span ref="text" class="compact-media-text" :dir="dir">{{ title }}</span>
      <span v-if="duration" class="compact-media-text" :dir="dir" aria-hidden="true">{{ title }}</span>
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
  animation: island-media-scroll 8s linear 1.2s infinite;
}
.is-scrolling[dir=rtl] { animation-name: island-media-scroll-rtl; }
/* Soft edges while scrolling, so letters fade in and out instead of being cut. */
.compact-media-title:has(.is-scrolling) {
  -webkit-mask-image: linear-gradient(90deg, transparent, #000 6px, #000 calc(100% - 6px), transparent);
  mask-image: linear-gradient(90deg, transparent, #000 6px, #000 calc(100% - 6px), transparent);
}
@keyframes island-media-scroll {
  to { transform: translateX(calc(-50% - var(--title-half-gap))); }
}
@keyframes island-media-scroll-rtl {
  to { transform: translateX(calc(50% + var(--title-half-gap))); }
}
@media (prefers-reduced-motion: reduce) {
  .is-scrolling { display: block; width: auto; animation: none; }
  .is-scrolling [aria-hidden=true] { display: none; }
}
</style>
