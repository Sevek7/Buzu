<script setup lang="ts">
defineProps<{region:'defs'|'shirt'|'glasses'|'book'|'waist'|'pants';side?:'Left'|'Right'}>();
</script>

<template>
 <template v-if="region==='defs'">
  <linearGradient id="f-scholar-cloth" x1=".1" y1="0" x2=".9" y2="1"><stop stop-color="#ac7bc5"/><stop offset=".28" stop-color="#775399"/><stop offset=".65" stop-color="#503064"/><stop offset="1" stop-color="#321d4b"/></linearGradient>
  <linearGradient id="f-scholar-fold" x1="0" y1="0" x2=".75" y2="1"><stop stop-color="#81549f"/><stop offset=".5" stop-color="#57316f"/><stop offset="1" stop-color="#35203f"/></linearGradient>
  <linearGradient id="f-scholar-shirt" x1=".15" y1="0" x2=".85" y2="1"><stop stop-color="#fffdf8"/><stop offset=".45" stop-color="#f3f0f5"/><stop offset="1" stop-color="#cdc6d7"/></linearGradient>
  <linearGradient id="f-scholar-gold" x1=".1" y1="0" x2=".8" y2="1"><stop stop-color="#fff0ae"/><stop offset=".4" stop-color="#e8bd67"/><stop offset="1" stop-color="#ac7038"/></linearGradient>
  <linearGradient id="f-scholar-frame" x1="0" y1="0" x2=".7" y2="1"><stop stop-color="#865e9a"/><stop offset=".4" stop-color="#604074"/><stop offset="1" stop-color="#452b5b"/></linearGradient>
  <linearGradient id="f-scholar-cover" x1=".1" y1="0" x2=".9" y2=".8"><stop stop-color="#9c70db"/><stop offset=".24" stop-color="#7751be"/><stop offset=".7" stop-color="#50318d"/><stop offset="1" stop-color="#382463"/></linearGradient>
  <linearGradient id="f-scholar-pages" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="#fffdf0"/><stop offset=".5" stop-color="#f2e3d5"/><stop offset="1" stop-color="#c9aebd"/></linearGradient>
  <linearGradient id="f-scholar-leather" x1=".1" y1="0" x2=".8" y2="1"><stop stop-color="#615461"/><stop offset=".4" stop-color="#3c3543"/><stop offset="1" stop-color="#24212b"/></linearGradient>
  <g id="f-scholar-rim">
   <circle r="82" fill="none" stroke="url(#f-scholar-frame)" stroke-width="10"/>
   <path d="M-64 -49 A81 81 0 0 1 20 -78" fill="none" stroke="#c6a3d3" stroke-width="2.4" stroke-linecap="round" opacity=".7"/>
   <path d="M52 63 A81 81 0 0 1 26 76" fill="none" stroke="#a783b8" stroke-width="1.7" stroke-linecap="round" opacity=".45"/>
  </g>
  <g id="f-scholar-book-outside-art">
   <!-- Camera-space reading angle, with the spine lower than the two outer tips. -->
   <path d="M-190 -163 L-34 -127 L108 -196 L51 -32 L-51 40 L-205 3Z" fill="#322047" stroke="#322047" stroke-width="4" stroke-linejoin="round"/>
   <path d="M-183 -172 C-151 -198 -64 -175 -35 -135 C-20 -190 48 -227 94 -216 L101 -199 C37 -184 -10 -157 -35 -127 Q-102 -163 -185 -157Z" fill="url(#f-scholar-pages)" stroke="#c9b5bb" stroke-width="2" stroke-linejoin="round"/>
   <path d="M-179 -178 C-139 -195 -64 -173 -37 -138 M-183 -170 C-136 -186 -63 -168 -36 -134 M-34 -136 C-13 -187 48 -216 94 -210 M-34 -131 C-9 -179 51 -208 98 -204" fill="none" stroke="#fff8e7" stroke-width="3" stroke-linecap="round"/>
   <path d="M-185 -162 L-35 -126 L-52 36 L-202 0Z" fill="url(#f-scholar-cover)" stroke="#ac8ec6" stroke-width="3" stroke-linejoin="round"/>
   <path d="M-35 -126 L108 -196 L51 -32 L-52 36Z" fill="url(#f-scholar-cover)" stroke="#ac8ec6" stroke-width="3" stroke-linejoin="round"/>
   <path d="M-41 -128 Q-35 -125 -29 -129 L-44 36 Q-51 42 -58 36Z" fill="#342047" stroke="#9876b2" stroke-width="2"/>
   <path d="M-40 -112 Q-35 -108 -30 -111 M-55 16 Q-49 21 -44 17" fill="none" stroke="url(#f-scholar-gold)" stroke-width="3" stroke-linecap="round"/>
   <path d="M-175 -149 L-49 -119 L-62 22 L-189 -9Z M-22 -119 L92 -175 L42 -42 L-40 15Z" fill="none" stroke="#d8bb7d" stroke-opacity=".8" stroke-width="2" stroke-linejoin="round"/>
   <path d="M-168 -144 L-169 -132 M-168 -144 L-156 -141 M-177 -18 L-166 -15 M82 -161 L70 -155 M82 -161 L78 -148 M38 -48 L28 -41" fill="none" stroke="#dfc78c" stroke-width="2.5" stroke-linecap="round"/>
   <g transform="translate(-122 -76) rotate(13) scale(.37 .42)"><use href="#f-star"/></g>
   <path d="M-145 -43 L-102 -33 M-138 -32 L-110 -25" fill="none" stroke="#d7bc7c" stroke-width="2.5" stroke-linecap="round"/>
   <path d="M-48 24 L-42 22 L-42 55 L-47 49 L-52 56Z" fill="#8e5578" stroke="#68435e" stroke-width="1.3"/>
  </g>
  <g id="f-scholar-book-pages-art">
   <path d="M-190 -163 L-34 -127 L108 -196 L51 -32 L-51 40 L-205 3Z" fill="url(#f-scholar-cover)" stroke="#ac8ec6" stroke-width="4" stroke-linejoin="round"/>
   <path d="M-181 -166 Q-109 -180 -35 -128 L-52 29 Q-112 -7 -196 -4Z M-35 -128 Q25 -200 102 -195 L46 -37 Q-12 -16 -52 29Z" fill="url(#f-scholar-pages)" stroke="#d4c2c4" stroke-width="2" stroke-linejoin="round"/>
   <path d="M-35 -128 Q-53 -51 -52 29" fill="none" stroke="#baa5b5" stroke-width="3.5" stroke-linecap="round"/>
   <path d="M-168 -139 Q-110 -146 -58 -113 M-170 -119 Q-111 -126 -60 -94 M-173 -99 Q-112 -106 -62 -74 M-176 -79 Q-113 -86 -64 -54 M-179 -59 Q-114 -66 -65 -34 M-182 -39 Q-115 -46 -66 -14" fill="none" stroke="#aa95a5" stroke-width="2.3" stroke-linecap="round" opacity=".7"/>
   <path d="M-17 -120 Q31 -167 81 -173 M-21 -99 Q26 -146 74 -152 M-26 -78 Q21 -125 67 -131 M-30 -57 Q15 -104 60 -110 M-35 -36 Q9 -83 53 -89 M-39 -15 Q3 -62 46 -68" fill="none" stroke="#aa95a5" stroke-width="2.3" stroke-linecap="round" opacity=".7"/>
   <path d="M-48 20 L-42 22 L-42 55 L-47 49 L-52 56Z" fill="#8e5578"/>
  </g>
 </template>
 <g v-else-if="region==='pants'" :data-flame-part="`scholarPants${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M278 837 Q332 827 384 851 L378 1120 Q319 1141 254 1119 C262 1023 265 920 278 837Z" fill="#24232c"/>
  <path d="M280 937 Q270 1017 268 1087" fill="none" stroke="#686371" stroke-opacity=".4" stroke-width="3.5" stroke-linecap="round"/>
  <path d="M345 951 Q351 1023 350 1094" fill="none" stroke="#17161e" stroke-opacity=".35" stroke-width="3" stroke-linecap="round"/>
  <path d="M257 1090 Q316 1111 379 1091 L378 1119 Q320 1141 254 1118Z" fill="#1d1c25" stroke="#4a4657" stroke-width="2"/>
  <path d="M258 1098 Q318 1119 378 1101" fill="none" stroke="#78717f" stroke-opacity=".4" stroke-width="2.5"/>
 </g>
 <g v-else-if="region==='waist'" data-flame-part="scholarWaist" opacity="0">
  <!-- A shared flat seat overlaps both moving legs without gradient seams. -->
  <path d="M263 797 Q400 813 537 797 L540 830 C543 873 519 900 474 907 Q400 917 326 907 C281 900 257 873 260 830Z" fill="#24232c"/>
  <path d="M263 793 Q400 810 537 793 L539 826 Q400 849 261 826Z" fill="url(#f-scholar-leather)" stroke="#54394b" stroke-width="2.5"/>
  <path d="M268 799 Q400 817 532 799 M268 821 Q400 842 532 821" fill="none" stroke="#c29a8d" stroke-opacity=".49" stroke-width="1.7"/>
  <g data-flame-part="scholarWaistFront">
   <path d="M282 851 L315 839 M518 851 L485 839 M400 843 V894 Q418 887 418 852" fill="none" stroke="#14131b" stroke-opacity=".65" stroke-width="3" stroke-linecap="round"/>
   <path d="M312 801 L311 838 M488 801 L489 838" stroke="#17161f" stroke-width="12" stroke-linecap="round"/>
   <path d="M312 803 L311 836 M488 803 L489 836" stroke="#68616e" stroke-width="3" stroke-linecap="round"/>
   <rect x="374" y="804" width="52" height="34" rx="8" fill="url(#f-scholar-gold)" stroke="#a37337" stroke-width="2"/>
   <rect x="385" y="812" width="30" height="18" rx="3.5" fill="#62454d"/>
   <path d="M405 812 V831 M380 810 H399" fill="none" stroke="#fff0b1" stroke-width="2.5" stroke-linecap="round"/>
   <path d="M434 809 L433 835" stroke="#3d2939" stroke-width="8" stroke-linecap="round"/>
   <path d="M434 810 L433 833" stroke="#b58d7d" stroke-width="2" stroke-linecap="round"/>
   <circle cx="458" cy="822" r="2" fill="#d5ae8c"/>
  </g>
  <g data-flame-part="scholarWaistBack" opacity="0">
   <path d="M400 842 V903 M289 850 L338 858 L335 883 Q311 890 292 875Z M511 850 L462 858 L465 883 Q489 890 508 875Z" fill="none" stroke="#111118" stroke-opacity=".64" stroke-width="3" stroke-linejoin="round"/>
   <path d="M397 805 L397 842" stroke="#17161f" stroke-width="12" stroke-linecap="round"/>
   <path d="M397 807 L397 840 M296 858 L329 863 M504 858 L471 863" fill="none" stroke="#68616e" stroke-opacity=".6" stroke-width="2.5" stroke-linecap="round"/>
  </g>
 </g>
 <g v-else-if="region==='shirt'" data-flame-part="scholarShirt" opacity="0">
  <path d="M345 548 Q400 565 455 548 C495 551 522 579 529 628 C537 685 536 747 541 810 Q400 837 259 810 C264 747 263 685 271 628 C278 579 305 551 345 548Z" fill="url(#f-scholar-shirt)" stroke="#bcb2cb" stroke-width="2.5"/>
  <g data-flame-part="scholarShirtFront">
   <path d="M393 581 L390 804 L410 804 L407 581" fill="#e6e0ec" stroke="#c6bdcf" stroke-width="1.5"/>
   <path d="M345 548 Q372 552 400 573 Q428 552 455 548 L449 597 L421 584 L400 614 L379 584 L351 597Z" fill="#ded5e6" stroke="#bfb2cc" stroke-width="2" stroke-linejoin="round"/>
   <path d="M346 550 L399 573 L376 617 L348 589Z M454 550 L401 573 L424 617 L452 589Z" fill="#fffdf8" stroke="#c2b7ce" stroke-width="2" stroke-linejoin="round"/>
   <path d="M389 580 Q400 575 411 580 L417 598 L406 613 L421 748 L400 771 L379 748 L394 613 L383 598Z" fill="url(#f-scholar-fold)" stroke="#4a305d" stroke-width="2.5" stroke-linejoin="round"/>
   <path d="M393 586 L405 601 L398 613 L405 743" fill="none" stroke="#b590c4" stroke-opacity=".5" stroke-width="3" stroke-linecap="round"/>
   <path d="M299 655 Q327 660 355 655 L353 700 Q327 712 301 699Z" fill="#eee9f2" stroke="#c0b5cd" stroke-width="2.5" stroke-linejoin="round"/>
   <path d="M309 642 L308 669 M316 642 L315 666" stroke="#685475" stroke-width="4" stroke-linecap="round"/><path d="M309 641 L316 641" stroke="#d7b16c" stroke-width="4" stroke-linecap="round"/>
   <g fill="#b7abbe"><circle cx="400" cy="782" r="3"/></g>
   <path d="M281 735 Q290 766 284 791 M519 735 Q510 766 516 791" fill="none" stroke="#bfb4cc" stroke-opacity=".55" stroke-width="3.5" stroke-linecap="round"/>
  </g>
  <g data-flame-part="scholarShirtBack" opacity="0">
   <path d="M349 548 Q400 562 451 548 L447 566 Q400 579 353 566Z" fill="#e8e1ed" stroke="#c3b7ce" stroke-width="2"/>
   <path d="M289 601 Q400 622 511 601 M397 616 V763 M404 616 V744" fill="none" stroke="#c0b4cb" stroke-width="2.5" stroke-linecap="round" opacity=".75"/>
   <path d="M287 744 Q297 768 290 793 M513 744 Q503 768 510 793" fill="none" stroke="#c0b4cb" stroke-width="3" stroke-linecap="round" opacity=".65"/>
  </g>
 </g>
 <g v-else-if="region==='glasses'" data-flame-part="scholarGlasses" opacity="0">
  <!-- The head clip stays in skull space; pitch moves the temple paint inside it. -->
  <g data-flame-part="scholarTemples" clip-path="url(#f-head-clip)">
   <g data-flame-part="scholarTempleSurface" fill="none" stroke="#5e3c75" stroke-width="8" stroke-linecap="round">
    <path data-flame-part="scholarTempleLeft" d="M193 395 Q202 380 217 378"/>
    <path data-flame-part="scholarTempleRight" d="M583 378 Q598 380 607 395"/>
   </g>
  </g>
  <g data-flame-part="scholarGlassesFace">
  <path data-flame-part="scholarBridge" d="M378 378 C388 367 412 367 422 378" fill="none" stroke="#604074" stroke-width="8.5" stroke-linecap="round"/>
  <g data-flame-part="scholarRimLeft" transform="translate(298 393)"><use href="#f-scholar-rim"/><path d="M-81 -19 L-81 -11" fill="none" stroke="#dab878" stroke-width="3" stroke-linecap="round"/></g>
  <g data-flame-part="scholarRimRight" transform="translate(502 393)"><use href="#f-scholar-rim"/><path d="M81 -19 L81 -11" fill="none" stroke="#dab878" stroke-width="3" stroke-linecap="round"/></g>
  </g>
 </g>
 <g v-else :data-flame-part="`scholarBook${side}`" opacity="0">
  <use :data-flame-part="`scholarBookOutside${side}`" href="#f-scholar-book-outside-art" transform="translate(0 4) scale(-.9 .9)"/>
  <use :data-flame-part="`scholarBookInside${side}`" href="#f-scholar-book-pages-art" transform="translate(0 4) scale(-.9 .9)" opacity="0"/>
 </g>
</template>
