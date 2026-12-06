<script setup lang="ts">
defineProps<{ floating: boolean; fullBody: boolean; reducedMotion: boolean; eco: boolean }>();
</script>

<template>
  <span class="music-notes" :class="{ 'music-notes-floating': floating, 'music-notes-full': fullBody, 'music-notes-still': reducedMotion }" aria-hidden="true">
    <span class="music-note">♪</span>
    <span class="music-note">♫</span>
    <span v-if="!eco" class="music-note music-spark">✦</span>
  </span>
</template>

<style scoped>
.music-notes {
  --note-lift: -14px;
  --note-drift: 6px;
  position: absolute;
  inset: 0;
  pointer-events: none;
  font: 600 13px/1 'Segoe UI Symbol', 'Segoe UI', sans-serif;
}
.music-note {
  position: absolute;
  top: 57%;
  right: -3px;
  color: #ebc2ff;
  animation: buzu-music-rise 2.1s ease-out infinite;
}
.music-note:nth-child(2) {
  --note-drift: -5px;
  right: auto;
  left: -5px;
  top: 54%;
  color: #ffd48e;
  animation-delay: -.82s;
  animation-duration: 2.55s;
}
.music-spark {
  right: 2px;
  top: 46%;
  color: #fff2cf;
  font-size: .58em;
  animation-delay: -1.44s;
  animation-duration: 2.7s;
}
.music-notes-floating {
  --note-lift: -26px;
  --note-drift: 11px;
  font-size: clamp(13px, calc(var(--floating-width) * .14), 24px);
}
.music-notes-floating .music-note:nth-child(2) { --note-drift: -11px; left: 0; }
.music-notes-floating .music-note { top: 45%; right: 0; }
.music-notes-floating .music-spark { top: 30%; right: 7%; }
.music-notes-full .music-note { top: 26%; }
.music-notes-full .music-spark { top: 17%; }

@keyframes buzu-music-rise {
  0%, 100% { opacity: 0; }
  0% { transform: translate(0, 2px) rotate(-12deg) scale(.65); }
  18% { opacity: 1; }
  62% { opacity: .82; }
  100% { transform: translate(var(--note-drift), var(--note-lift)) rotate(11deg) scale(.94); }
}
.music-notes-still .music-note { animation: none; }
.music-notes-still .music-note ~ .music-note { display: none; }
@media (prefers-reduced-motion: reduce) {
  .music-note { animation: none; }
  .music-note ~ .music-note { display: none; }
}
</style>
