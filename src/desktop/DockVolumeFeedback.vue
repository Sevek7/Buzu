<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, shallowRef } from 'vue';

type Feedback = { volume: number; muted: boolean; increasing: boolean; theme: string };
const nativeWindow = window as Window & { buzuVolume?: Feedback };
const feedback = shallowRef<Feedback>();
const visible = ref(false);
const directionBeat = ref(0);
let fade: number | undefined;

function update() {
  const next = nativeWindow.buzuVolume;
  if (!next) return;
  feedback.value = next;
  visible.value = true;
  directionBeat.value++;
  window.clearTimeout(fade);
  fade = window.setTimeout(() => { visible.value = false; }, 1810);
}

onMounted(() => {
  window.addEventListener('buzu-volume', update);
  update();
});
onBeforeUnmount(() => {
  window.removeEventListener('buzu-volume', update);
  window.clearTimeout(fade);
});
</script>

<template>
  <div class="dock-layout volume-stage" :data-theme="feedback?.theme">
    <Transition name="volume-reveal">
      <div v-if="visible && feedback" class="volume-card" :data-muted="feedback.muted || undefined">
        <div class="volume-symbol">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"
            stroke-linejoin="round" stroke-linecap="round" aria-hidden="true">
            <path d="M3.5 9h4l5-4v14l-5-4h-4z" />
            <path v-if="feedback.muted || !feedback.volume" d="m16 9 5 6m0-6-5 6" />
            <path v-else d="M16 9a4 4 0 0 1 0 6m2.8-8.8a8 8 0 0 1 0 11.6" />
          </svg>
        </div>
        <div class="volume-reading">
          <div class="volume-value">{{ feedback.volume }}<span>%</span></div>
          <svg :key="directionBeat" class="volume-direction" :data-up="feedback.increasing"
            viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path :d="feedback.increasing ? 'M6 14l6-6 6 6' : 'M6 10l6 6 6-6'" />
          </svg>
          <div class="volume-meter">
            <span :style="{ transform: `scaleX(${feedback.volume / 100})` }"></span>
          </div>
        </div>
      </div>
    </Transition>
  </div>
</template>

<style scoped>
.volume-stage {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  place-items: center;
  padding: 9px;
  pointer-events: none;
}
.volume-card {
  display: grid;
  grid-template-columns: 46px minmax(0, 1fr);
  align-items: center;
  gap: 13px;
  width: min(212px, 100%);
  min-height: 78px;
  padding: 11px 14px;
  border: 1px solid var(--rail-edge);
  border-top-color: var(--rail-highlight);
  border-radius: 22px;
  background: linear-gradient(165deg, var(--panel-top), var(--panel) 76%);
  color: var(--surface-text);
  box-shadow: inset 0 1px 0 #ffffff17, 0 5px 13px #050b164a;
}
.volume-symbol {
  display: grid;
  place-items: center;
  width: 46px;
  height: 46px;
  border-radius: 14px;
  color: var(--gold);
  background: color-mix(in srgb, var(--gold) 13%, var(--panel));
}
.volume-symbol svg { width: 27px; height: 27px; }
.volume-reading {
  display: grid;
  grid-template-columns: 1fr auto;
  align-items: center;
  row-gap: 8px;
}
.volume-value {
  font: 670 32px/.95 'Segoe UI Variable Display', 'Segoe UI', sans-serif;
  font-variant-numeric: tabular-nums;
  letter-spacing: -.05em;
}
.volume-value span { margin-left: 3px; font-size: 15px; letter-spacing: 0; color: var(--muted); }
.volume-direction {
  width: 21px;
  height: 21px;
  color: var(--gold);
  --direction: 5px;
  animation: volume-direction 230ms cubic-bezier(.16, 1, .3, 1);
}
.volume-direction[data-up="false"] { --direction: -5px; }
.volume-meter {
  grid-column: 1 / -1;
  height: 7px;
  overflow: hidden;
  border-radius: 9px;
  background: var(--line);
}
.volume-meter span {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: linear-gradient(90deg, var(--lilac), var(--gold));
  transform-origin: left center;
  transition: transform 230ms cubic-bezier(.19, .9, .3, 1);
}
.volume-card[data-muted] .volume-meter span { opacity: .46; }
.volume-reveal-enter-active { transition: opacity 170ms ease-out, transform 260ms cubic-bezier(.16, 1, .3, 1); }
.volume-reveal-leave-active { transition: opacity 165ms ease-in, transform 165ms ease-in; }
.volume-reveal-enter-from, .volume-reveal-leave-to { opacity: 0; transform: translateY(8px) scale(.93); }
.volume-reveal-enter-from .volume-meter span { transform: scaleX(0) !important; }
@keyframes volume-direction {
  from { transform: translateY(var(--direction)); opacity: .3; }
}
@media (prefers-reduced-motion: reduce) {
  .volume-reveal-enter-active, .volume-reveal-leave-active, .volume-meter span { transition: none; }
  .volume-direction { animation: none; }
}
</style>
