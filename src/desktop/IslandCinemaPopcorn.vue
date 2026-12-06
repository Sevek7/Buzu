<script setup lang="ts">
defineProps<{floating:boolean;fullBody:boolean}>();
</script>

<template>
  <svg class="cinema-popcorn" :class="{'cinema-popcorn-floating':floating,'cinema-popcorn-full':fullBody}" viewBox="0 0 44 52" fill="none" aria-hidden="true">
    <ellipse cx="22" cy="49" rx="15" ry="2.4" fill="#472044" opacity=".5"/>
    <path d="M7 22c-5-2-4-10 2-11 0-5 7-7 10-3 2-6 10-6 13 0 6-1 9 4 7 8 5 4 2 9-4 10H9Z" fill="#ffe8aa" stroke="#b87b45" stroke-width="1.7" stroke-linejoin="round"/>
    <path d="M11 16c-1-4 4-6 6-3m3 4c1-6 7-6 9-3m3 3c2-2 5-1 6 1" stroke="#fff5d2" stroke-width="2.8" stroke-linecap="round"/>
    <path d="M5 21Q22 25 39 21l-5 24q-12 5-24 0Z" fill="#e04467" stroke="#7d2c4e" stroke-width="2" stroke-linejoin="round"/>
    <path d="M10 23l4 23 4 1-2-23Zm15 1-1 24 5-1 2-24Z" fill="#fff1d9"/>
    <path d="M5 21q17 4 34 0" stroke="#ffb2b2" stroke-width="2" stroke-linecap="round"/>
    <circle cx="22" cy="34" r="5" fill="#fff1d9" stroke="#a73b59" stroke-width="1"/>
    <path d="m22 31 .75 2.2L25 34l-2.25.8L22 37l-.75-2.2L19 34l2.25-.8Z" fill="#e24a68"/>
  </svg>
</template>

<style scoped>
.cinema-popcorn {
  position: absolute;
  width: 17px;
  height: auto;
  right: -13px;
  bottom: 3px;
  pointer-events: none;
  transform-origin: 50% 90%;
  animation: buzu-popcorn-in .46s .1s cubic-bezier(.18,.74,.24,1) both;
}
.cinema-popcorn-floating { width: clamp(26px, calc(var(--floating-width) * .27), 50px); right: -7%; bottom: 8%; }
.cinema-popcorn-full { right: auto; left: -10%; bottom: 8%; }
@keyframes buzu-popcorn-in {
  from { transform: translateY(7px) scale(.7) rotate(-12deg); opacity: 0; }
  76% { transform: translateY(-2px) scale(1.06) rotate(4deg); opacity: 1; }
  to { transform: none; opacity: 1; }
}
.reduce-motion .cinema-popcorn { animation: none; }
@media (prefers-reduced-motion: reduce) { .cinema-popcorn { animation: none; } }
</style>
