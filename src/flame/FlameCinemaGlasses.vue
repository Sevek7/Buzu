<template>
  <g data-flame-part="cinemaGlasses" display="none" pointer-events="none" aria-hidden="true">
    <g class="cinema-glasses-entry">
      <g data-flame-part="cinemaGlassesFace">
        <path data-flame-part="cinemaBridge" fill="none" stroke="#fff1d9" stroke-width="19" stroke-linecap="round"/>
        <g data-flame-part="cinemaLensLeft">
          <rect x="-79" y="-72" width="158" height="144" rx="23" fill="#f83060" fill-opacity=".79" stroke="#ffeddc" stroke-width="12"/>
          <path d="M-54 -33 Q-56 -52 -33 -52 H3" fill="none" stroke="#fff0f2" stroke-width="9" stroke-linecap="round" opacity=".82"/>
        </g>
        <g data-flame-part="cinemaLensRight">
          <rect x="-79" y="-72" width="158" height="144" rx="23" fill="#28c8ff" fill-opacity=".75" stroke="#ffeddc" stroke-width="12"/>
          <path d="M-54 -33 Q-56 -52 -33 -52 H3" fill="none" stroke="#e9fbff" stroke-width="9" stroke-linecap="round" opacity=".87"/>
        </g>
      </g>
    </g>
  </g>
</template>

<style scoped>
.cinema-glasses-entry { animation: buzu-cinema-glasses .43s cubic-bezier(.18,.75,.24,1) both; }
@keyframes buzu-cinema-glasses {
  from { transform: translateY(-52px); opacity: 0; }
  75% { transform: translateY(6px); opacity: 1; }
  to { transform: translateY(0); opacity: 1; }
}
.reduce-motion .cinema-glasses-entry { animation: none; }
@media (prefers-reduced-motion: reduce) { .cinema-glasses-entry { animation: none; } }
</style>
