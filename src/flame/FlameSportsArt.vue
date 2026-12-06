<script setup lang="ts">
defineProps<{region:'defs'|'torso'|'shorts'|'ball';side?:'Left'|'Right'}>();
</script>
<template>
 <template v-if="region==='defs'">
  <linearGradient id="f-sports-jersey" x1=".15" y1="0" x2=".85" y2="1"><stop stop-color="#ff78b3"/><stop offset=".28" stop-color="#ed429b"/><stop offset=".65" stop-color="#cd2787"/><stop offset="1" stop-color="#9c256f"/></linearGradient>
  <linearGradient id="f-sports-trim" x1="0" y1="0" x2=".6" y2="1"><stop stop-color="#683590"/><stop offset=".55" stop-color="#4d267b"/><stop offset="1" stop-color="#321c57"/></linearGradient>
  <radialGradient id="f-sports-ball" cx="33%" cy="25%" r="80%"><stop stop-color="#fffefb"/><stop offset=".55" stop-color="#f2edf5"/><stop offset=".84" stop-color="#d1bfdc"/><stop offset="1" stop-color="#a78dbf"/></radialGradient>
  <linearGradient id="f-sports-panel" x1=".1" y1="0" x2=".7" y2="1"><stop stop-color="#4c3b60"/><stop offset="1" stop-color="#20182d"/></linearGradient>
  <radialGradient id="f-sports-ball-shadow"><stop stop-color="#0f071b" stop-opacity=".5"/><stop offset="1" stop-color="#1c092e" stop-opacity="0"/></radialGradient>
  <clipPath id="f-sports-ball-clip"><circle r="91"/></clipPath>
  <g id="f-sports-number" fill="#fff1b8" stroke="#ffd267" stroke-width="1.5" stroke-linejoin="round">
   <path d="M-66 -42 L-39 -57 L-24 -57 L-24 55 L-46 55 L-46 -29 L-66 -20Z"/>
   <path fill-rule="evenodd" d="M22 -59 C-21 -59 -21 58 22 58 C65 58 65 -59 22 -59Z M22 -37 C40 -37 40 36 22 36 C4 36 4 -37 22 -37Z"/>
  </g>
  <g id="f-sports-sleeve-art">
   <path d="M-31 -15 C-42 9 -43 48 -37 88 Q0 103 37 88 C43 53 42 16 31 -15 Q0 -28 -31 -15Z" fill="url(#f-sports-jersey)"/>
   <path d="M-40 21 Q-42 53 -37 88 M40 21 Q42 53 37 88" fill="none" stroke="#b93386" stroke-width="2" stroke-linecap="round"/>
   <path d="M-38 74 Q0 90 38 74 L37 90 Q0 106 -37 90Z" fill="url(#f-sports-trim)" stroke="#52247d" stroke-width="2"/>
   <path d="M-38 77 Q0 93 38 77 M-37 88 Q0 103 37 88" fill="none" stroke="#f8d889" stroke-width="2.5"/>
   <path d="M-24 2 Q-31 29 -28 56" fill="none" stroke="#ffb5d6" stroke-width="4" stroke-linecap="round" opacity=".45"/>
  </g>
 </template>
 <g v-else-if="region==='shorts'" :data-flame-part="`sportsShorts${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M286 859 Q328 848 378 868 L382 994 Q331 1017 262 991 L275 910Z" fill="#68399b" stroke="#492374" stroke-width="3" stroke-linejoin="round"/>
  <path d="M283 890 L270 981 M298 893 L285 985" fill="none" stroke="#ffe2a1" stroke-width="4" stroke-linecap="round"/>
  <path d="M264 979 Q324 1003 382 982 L382 998 Q326 1020 261 995Z" fill="url(#f-sports-trim)"/>
  <path d="M264 991 Q324 1014 380 993" fill="none" stroke="#f6cc78" stroke-width="2.5"/>
  <path d="M353 914 Q362 943 361 970" fill="none" stroke="#b281e4" stroke-width="3" opacity=".32" stroke-linecap="round"/>
 </g>
 <g v-else-if="region==='torso'" data-flame-part="sportsTorso" opacity="0">
  <!-- The hip bridge overlaps both leg-mounted shorts; the jersey covers it. -->
  <path d="M280 821 Q400 807 520 821 L530 921 Q468 933 400 922 Q332 933 270 921Z" fill="#68399b"/>
  <path d="M282 838 Q400 854 518 838" fill="none" stroke="#b58be2" stroke-width="3" opacity=".38"/>
  <path d="M400 878 L400 919" fill="none" stroke="#3c1c65" stroke-width="3" stroke-linecap="round"/>
  <path d="M344 548 Q400 581 456 548 C497 555 522 584 528 626 C536 692 536 752 538 813 Q541 838 521 851 Q400 877 279 851 Q259 838 262 813 C264 752 264 692 272 626 C278 584 303 555 344 548Z" fill="url(#f-sports-jersey)" stroke="#a52d7b" stroke-width="3"/>
  <path d="M308 575 Q286 597 284 629 L278 781 M492 575 Q514 597 516 629 L522 781" fill="none" stroke="#ffc778" stroke-width="5" stroke-linecap="round" opacity=".85"/>
  <path d="M295 661 Q284 729 285 790" fill="none" stroke="#ffafd6" stroke-width="5" stroke-linecap="round" opacity=".28"/>
  <path d="M505 662 Q516 744 515 808" fill="none" stroke="#7e246e" stroke-width="5" stroke-linecap="round" opacity=".22"/>
  <g data-flame-part="sportsFrontDetails">
   <path d="M346 549 Q351 591 400 597 Q449 591 454 549 L441 551 Q433 578 400 582 Q367 578 359 551Z" fill="url(#f-sports-trim)" stroke="#573080" stroke-width="2"/>
   <path d="M352 551 Q357 585 400 590 Q443 585 448 551" fill="none" stroke="#f6ce82" stroke-width="2" opacity=".85"/>
   <use href="#f-sports-number" transform="translate(402 714) scale(1.14)"/>
  </g>
  <g data-flame-part="sportsBackDetails" opacity="0">
   <path d="M346 549 Q400 571 454 549 L448 568 Q400 588 352 568Z" fill="url(#f-sports-trim)" stroke="#573080" stroke-width="2"/>
   <path d="M352 552 Q400 574 448 552" fill="none" stroke="#f6ce82" stroke-width="2" opacity=".85"/>
   <text x="400" y="641" text-anchor="middle" font-family="Trebuchet MS, sans-serif" font-weight="700" font-size="25" letter-spacing="5" fill="#ffeab7">BUZU</text>
   <use href="#f-sports-number" transform="translate(402 734) scale(1.1)"/>
  </g>
  <path d="M263 821 Q400 851 537 821 L534 841 Q400 872 266 841Z" fill="#ad2d7c" opacity=".55"/>
  <path d="M271 841 Q400 868 529 841" fill="none" stroke="#ff91c3" stroke-width="2.5" opacity=".7"/>
 </g>
 <g v-else data-flame-part="sportsBall" opacity="0" transform="translate(645 1111)" pointer-events="none">
  <ellipse cx="0" cy="91" rx="99" ry="17" fill="url(#f-sports-ball-shadow)"/>
  <circle r="91" fill="url(#f-sports-ball)" stroke="#d5c3e1" stroke-width="2"/>
  <g clip-path="url(#f-sports-ball-clip)">
   <g fill="none" stroke="#a69bb4" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
    <path d="M0 -36 L0 -58 M34 -11 L56 -18 M21 29 L38 42 M-21 29 L-38 42 M-34 -11 L-56 -18"/>
    <path d="M28 -72 Q50 -67 62 -46 M75 -3 Q79 18 65 37 M29 66 Q0 79 -29 66 M-65 37 Q-79 18 -75 -3 M-62 -46 Q-50 -67 -28 -72"/>
    <path d="M0 -58 L28 -72 M0 -58 L-28 -72 M56 -18 L62 -46 M56 -18 L75 -3 M38 42 L65 37 M38 42 L29 66 M-38 42 L-29 66 M-38 42 L-65 37 M-56 -18 L-75 -3 M-56 -18 L-62 -46"/>
   </g>
   <g fill="url(#f-sports-panel)" stroke="#493950" stroke-width="1.2" stroke-linejoin="round">
    <path d="M0 -36 L34 -11 L21 29 L-21 29 L-34 -11Z"/>
    <path d="M-18 -96 L18 -96 L28 -72 L0 -58 L-28 -72Z M82 -50 L101 -19 L75 -3 L56 -18 L62 -46Z M72 56 L42 89 L29 66 L38 42 L65 37Z M-72 56 L-42 89 L-29 66 L-38 42 L-65 37Z M-82 -50 L-101 -19 L-75 -3 L-56 -18 L-62 -46Z"/>
   </g>
   <ellipse cx="-28" cy="-49" rx="23" ry="10" transform="rotate(-30 -28 -49)" fill="#fff" opacity=".44"/>
  </g>
 </g>
</template>
