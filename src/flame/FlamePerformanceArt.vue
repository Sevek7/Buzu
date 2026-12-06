<script setup lang="ts">
defineProps<{region:'head'|'body'}>();
</script>
<template>
 <g v-if="region==='head'" data-flame-part="performanceHead" fill="none" stroke-linecap="round" stroke-linejoin="round" pointer-events="none">
  <g data-flame-part="actDizzy" opacity="0">
   <ellipse cx="400" cy="151" rx="157" ry="36" stroke="#c5a2ff" stroke-width="4" stroke-dasharray="8 12" opacity=".6"/>
   <g v-for="i in 3" :key="i" :data-flame-part="`dizzySatellite${i-1}`"><use href="#f-star" transform="scale(.29)"/></g>
  </g>
  <g data-flame-part="actSneeze" opacity="0">
   <g data-flame-part="sneezePuff" stroke="#d6f5ff" stroke-width="5"><path d="M0 0 Q30 -25 59 -10 M2 14 Q42 9 77 23 M-4 29 Q22 43 48 45"/><circle cx="62" cy="-19" r="6"/><circle cx="87" cy="35" r="4"/></g>
  </g>
  <g data-flame-part="actKiss" opacity="0"><g data-flame-part="kissHeart"><path d="M0 35 C-60 -5 -36 -42 -11 -21 Q0 -12 0 -5 Q18 -40 38 -22 C62 3 18 32 0 35Z" fill="url(#f-heart)" stroke="#ffd1e9" stroke-width="2"/><path d="M-26 -13 L-16 -16" stroke="#fff5fc" stroke-width="5"/></g><path data-flame-part="kissTrail" d="M475 447 Q590 453 635 375" stroke="#ffb0d9" stroke-width="3" stroke-dasharray="3 13"/></g>
  <g data-flame-part="actBashful" opacity="0" stroke="#ed83b5" stroke-width="4"><path d="M220 440 L233 464 M240 438 L253 462 M548 440 L561 464 M568 438 L581 462"/>
   <ellipse v-for="i in 4" :key="i" :data-flame-part="`bashfulPetal${i-1}`" rx="8" ry="16" fill="#ffb4d8" stroke="#ffe5f2" stroke-width="1.5"/>
  </g>
  <g data-flame-part="actFrightened" opacity="0" stroke="#a8d9ff" stroke-width="4"><path data-flame-part="shiverLines" d="M176 325 Q162 354 175 386 M150 335 Q137 354 149 375 M626 325 Q640 354 627 386 M652 335 Q665 354 653 375"/><g data-flame-part="coldDrop"><path d="M0 -20 C-25 8 -17 28 0 28 C17 28 25 8 0 -20Z" fill="#95e3ff" stroke="#ecfbff" stroke-width="2"/></g></g>
  <g data-flame-part="actHeartbroken" opacity="0">
   <g transform="translate(310 80) scale(.8)">
   <path d="M293 131 C264 131 260 100 280 85 C280 57 319 47 336 65 C357 34 400 46 405 68 C431 55 462 75 456 96 C485 101 481 133 456 133Z" fill="#8473b9" stroke="#baade1" stroke-width="3"/>
   <path v-for="i in 7" :key="i" :data-flame-part="`rain${i-1}`" d="M0 -7 L-4 8" stroke="#a4ddff" stroke-width="4"/>
   </g>
   <g data-flame-part="brokenHeart" stroke="#ffd2e7" stroke-width="2"><path d="M-4 32 C-65 -4 -36 -42 -10 -20 L1 -5 -12 7 0 17Z" fill="#e96b9e"/><path d="M9 32 L12 17 1 7 14 -5 5 -19 C35 -43 65 -6 9 32Z" fill="#fa94bc"/></g>
  </g>
  <g data-flame-part="actBored" opacity="0"><circle v-for="i in 3" :key="i" :data-flame-part="`boredDot${i-1}`" :cx="605+(i-1)*26" cy="245" r="6" fill="#c6b0dc"/><path data-flame-part="sighPuff" d="M0 0 Q20 -17 33 -6 Q43 9 23 15 Q11 18 14 8 Q19 2 25 6 M35 5 Q55 -3 62 8" stroke="#d7c6e6" stroke-width="4"/></g>
  <g data-flame-part="actTriumphant" opacity="0" stroke="#ffd65c" stroke-width="5"><path d="M181 277 Q137 202 211 132 M619 277 Q663 202 589 132"/><path d="M178 251 Q144 244 151 220 Q176 223 178 251Z M176 218 Q149 199 162 180 Q187 192 176 218Z M185 184 Q166 160 186 147 Q207 165 185 184Z M622 251 Q656 244 649 220 Q624 223 622 251Z M624 218 Q651 199 638 180 Q613 192 624 218Z M615 184 Q634 160 614 147 Q593 165 615 184Z" fill="#ffc83d" stroke-width="2"/><g data-flame-part="victoryStar"><use href="#f-star" transform="translate(400 77) scale(.5)"/></g></g>
  <g data-flame-part="actInspired" opacity="0"><g data-flame-part="ideaBulb"><circle cy="-5" r="42" fill="#ffd45b" opacity=".22" filter="url(#f-soft)"/><path d="M-16 22 C-18 7 -33 4 -32 -17 C-31 -57 32 -57 33 -17 C34 4 18 8 17 22Z" fill="#ffe9a1" stroke="#ffcb47" stroke-width="3"/><path d="M-10 22 L-15 -12 0 0 15 -12 10 22 M-17 28 L17 28 M-14 36 L14 36 M-7 43 L7 43" stroke="#d6a33b" stroke-width="4"/><path d="M-52 -23 L-66 -23 M52 -23 L66 -23 M0 -68 L0 -81 M-38 -57 L-49 -69 M38 -57 L49 -69" stroke="#ffe18b" stroke-width="5"/></g></g>
  <g data-flame-part="actFocused" opacity="0" stroke="#e4c7ff" stroke-width="4"><path d="M217 314 L217 292 241 292 M565 292 L589 292 589 314 M217 447 L217 468 241 468 M565 468 L589 468 589 447"/><path data-flame-part="focusScan" d="M240 0 L566 0" stroke="#ffdb79" stroke-width="2" opacity=".5"/></g>
  <g data-flame-part="actWhistle" opacity="0" fill="#f4d384" stroke="#fff2d1" stroke-width="2"><path v-for="i in 3" :key="i" :data-flame-part="`whistleNote${i-1}`" d="M0 0 L0 -39 Q13 -37 24 -26 L24 -14 Q12 -24 5 -25 L5 2 C5 16 -16 20 -19 10 C-21 1 -9 -5 0 -3Z"/></g>
  <g data-flame-part="actParty" opacity="0" fill="#edb4ff" stroke="#f5d4ff" stroke-width="2"><path v-for="i in 3" :key="i" :data-flame-part="`musicNote${i-1}`" d="M0 0 L0 -39 24 -45 24 -8 C24 3 7 7 7 -2 C7 -9 14 -12 23 -12 M0 -35 L0 1 C0 12 -17 16 -17 7 C-17 0 -10 -3 0 -3Z"/></g>
 </g>
 <g v-else data-flame-part="performanceBody" pointer-events="none">
  <g data-flame-part="actEnchanted" opacity="0"><g data-flame-part="magicOrb"><circle r="56" fill="#ffc559" opacity=".23" filter="url(#f-flame-aura)"/><circle r="37" fill="url(#f-gold)" stroke="#fff6d4" stroke-width="3"/><path d="M-18 -14 Q-8 -29 9 -25" fill="none" stroke="#fffef2" stroke-width="6" stroke-linecap="round"/></g><g v-for="i in 4" :key="i" :data-flame-part="`orbStar${i-1}`"><use href="#f-star" transform="scale(.18)"/></g></g>
  <g data-flame-part="actFocusEnergy" opacity="0" fill="none" stroke="#d7b5ff"><circle data-flame-part="focusRing" cx="400" cy="742" r="43" stroke-width="3" stroke-dasharray="12 10"/><circle cx="400" cy="742" r="13" fill="#fff0ba" stroke="#ffda6b" stroke-width="2"/></g>
  <g data-flame-part="actConfetti" opacity="0"><g v-for="i in 24" :key="i" :data-flame-part="`confetti${i-1}`" :fill="['#ffc83d','#fa95c4','#ab8aff','#9ae4e9','#fff4da'][i%5]"><rect x="-4" y="-7" width="8" height="14" rx="2"/></g></g>
 </g>
</template>
