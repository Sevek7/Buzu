<script setup lang="ts">
defineProps<{side:'Left'|'Right'}>();
</script>
<template>
  <g pointer-events="none" aria-hidden="true">
    <g :data-part="`eyeSpiral${side}`" opacity="0"><ellipse rx="39" ry="51" fill="#e8dbf6"/><path d="M0 0 C-3 -4 -8 -2 -8 3 C-8 11 5 14 12 8 C23 -2 15 -22 0 -22 C-20 -24 -35 -4 -25 18 C-14 42 25 42 36 18" fill="none" stroke="#754391" stroke-width="4.5" stroke-linecap="round"/></g>
    <g :data-part="`eyeHeart${side}`" opacity="0"><path d="M0 33 C-50 3 -38 -31 -17 -27 Q-4 -26 0 -12 Q6 -30 21 -27 C46 -21 45 6 0 33Z" fill="#ed85b9" stroke="#a55291" stroke-width="2"/><ellipse cx="-18" cy="-13" rx="5" ry="8" fill="#fff" opacity=".85" transform="rotate(25 -18 -13)"/></g>
    <g :data-part="`eyeStar${side}`" opacity="0"><path d="M0 -34 L9 -11 31 -8 14 9 18 33 0 21 -21 34 -16 9 -32 -8 -9 -11Z" fill="#ffe0a0" stroke="#b483b0" stroke-width="2" stroke-linejoin="round"/><path d="M-12 -14 L-4 -14 -8 -3" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round"/></g>
  </g>
</template>
