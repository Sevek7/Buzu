<script setup lang="ts">
defineProps<{region:'defs'|'torso'|'pants'|'boot'|'scarf'|'headBack'|'hat';side?:'Left'|'Right'}>();
</script>

<template>
 <template v-if="region==='defs'">
  <linearGradient id="f-winter-coat" x1=".1" y1="0" x2=".9" y2="1"><stop stop-color="#cb90ed"/><stop offset=".32" stop-color="#a567d8"/><stop offset=".7" stop-color="#8749ba"/><stop offset="1" stop-color="#612d92"/></linearGradient>
  <linearGradient id="f-winter-knit" x1=".1" y1="0" x2=".8" y2="1"><stop stop-color="#ffe4f7"/><stop offset=".4" stop-color="#f0c8ed"/><stop offset=".75" stop-color="#d8a4df"/><stop offset="1" stop-color="#ba80cd"/></linearGradient>
  <linearGradient id="f-winter-cream" x1=".15" y1="0" x2=".8" y2="1"><stop stop-color="#fff9f9"/><stop offset=".55" stop-color="#fae8f5"/><stop offset="1" stop-color="#dfbbdf"/></linearGradient>
  <linearGradient id="f-winter-violet" x1="0" y1="0" x2=".9" y2="1"><stop stop-color="#c77eea"/><stop offset=".4" stop-color="#9b4dd3"/><stop offset="1" stop-color="#632995"/></linearGradient>
  <linearGradient id="f-winter-gold" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="#fff0b1"/><stop offset=".45" stop-color="#f5ce72"/><stop offset="1" stop-color="#c99742"/></linearGradient>
  <clipPath id="f-winter-head-cut"><path d="M-500 262 H1300 V850 H-500Z"/></clipPath>
  <g id="f-winter-pom">
   <path d="M400 27 C410 19 421 27 425 34 C439 29 449 39 449 48 C463 49 468 61 461 72 C474 82 466 98 454 99 C451 115 438 119 427 112 C419 128 403 128 395 117 C381 126 367 118 367 106 C350 110 340 97 347 84 C332 77 336 61 350 56 C344 42 358 31 370 36 C377 22 390 21 400 27Z" fill="url(#f-winter-cream)" stroke="#e6bfe9" stroke-width="2.5"/>
   <path d="M365 56 Q372 41 389 44 M409 43 Q426 40 435 55 M357 79 Q350 92 365 98" fill="none" stroke="#fffdfc" stroke-width="7" opacity=".65" stroke-linecap="round"/>
   <path d="M380 105 Q398 116 414 108 M435 87 Q443 96 451 88" fill="none" stroke="#d8acdf" stroke-opacity=".58" stroke-width="3" stroke-linecap="round"/>
  </g>
 </template>
 <g v-else-if="region==='pants'" :data-flame-part="`winterPants${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M277 836 Q331 825 384 852 L378 1124 Q316 1142 251 1120 C262 1019 263 920 277 836Z" fill="#9261b7"/>
  <path d="M282 953 Q273 1010 273 1068 M347 951 Q353 1012 351 1072" fill="none" stroke="#c794dc" stroke-opacity=".5" stroke-width="4" stroke-linecap="round"/>
  <path d="M258 1075 Q315 1091 379 1076 L378 1109 Q316 1128 254 1108Z" fill="url(#f-winter-knit)" stroke="#ad75c3" stroke-width="2.5"/>
  <path d="M266 1084 L264 1105 M279 1087 L277 1109 M292 1090 L291 1113 M306 1091 L306 1114 M321 1091 L322 1115 M336 1090 L338 1113 M351 1087 L353 1110 M365 1083 L366 1105" fill="none" stroke="#fff0f8" stroke-opacity=".45" stroke-width="2.5" stroke-linecap="round"/>
 </g>
 <g v-else-if="region==='boot'" :data-flame-part="`winterBoot${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M266 1098 Q309 1080 357 1097 C382 1120 393 1160 375 1182 C346 1201 254 1199 236 1176 C231 1153 244 1115 266 1098Z" fill="url(#f-winter-violet)" stroke="#aa6ccd" stroke-width="3"/>
  <path d="M252 1117 Q311 1135 371 1117 L374 1134 Q312 1150 246 1133Z" fill="url(#f-winter-knit)" stroke="#d9b0e0" stroke-width="2"/>
  <path d="M236 1165 Q303 1183 379 1166 L375 1184 Q312 1207 238 1183Z" fill="url(#f-winter-cream)" stroke="#b986cb" stroke-width="2.5"/>
  <path d="M252 1178 Q309 1191 368 1179" fill="none" stroke="#c99dd6" stroke-width="3" stroke-linecap="round"/>
  <path d="M260 1147 Q279 1139 300 1142" fill="none" stroke="#eed0f5" stroke-width="4" stroke-linecap="round" opacity=".6"/>
 </g>
 <g v-else-if="region==='torso'" data-flame-part="winterTorso" opacity="0">
  <path d="M341 548 Q400 567 459 548 C503 551 531 583 537 630 C546 711 546 786 552 855 Q558 899 526 916 Q400 946 274 916 Q242 899 248 855 C254 786 254 711 263 630 C269 583 297 551 341 548Z" fill="url(#f-winter-coat)" stroke="#8142a8" stroke-width="3"/>
  <path d="M264 693 Q400 718 536 693 M257 774 Q400 803 543 774 M253 850 Q400 880 547 850" fill="none" stroke="#69348e" stroke-width="4" stroke-opacity=".48"/>
  <path d="M271 688 Q400 711 529 688 M264 767 Q400 793 536 767 M260 843 Q400 870 540 843" fill="none" stroke="#e0b0f2" stroke-width="3" stroke-opacity=".32" stroke-linecap="round"/>
  <path d="M251 881 Q400 910 549 881 L546 916 Q400 947 254 916Z" fill="url(#f-winter-knit)" stroke="#b27ec6" stroke-width="3"/>
  <path d="M260 896 Q400 924 540 896" fill="none" stroke="#fff1fa" stroke-opacity=".57" stroke-width="4" stroke-linecap="round"/>
  <g data-flame-part="winterFrontDetails">
   <path d="M391 597 L390 913 L410 913 L409 597Z" fill="#6a3595"/>
   <path d="M400 602 V917" fill="none" stroke="url(#f-winter-gold)" stroke-width="4" stroke-linecap="round"/>
   <path d="M396 618 H404 M396 632 H404 M396 646 H404 M396 660 H404 M396 674 H404 M396 688 H404 M396 702 H404 M396 716 H404 M396 730 H404 M396 744 H404 M396 758 H404 M396 772 H404 M396 786 H404 M396 800 H404 M396 814 H404 M396 828 H404 M396 842 H404 M396 856 H404 M396 870 H404" fill="none" stroke="#f3d489" stroke-width="2.5"/>
   <rect x="393" y="728" width="14" height="31" rx="5" fill="url(#f-winter-gold)" stroke="#ad7b38" stroke-width="1.5"/><rect x="397" y="737" width="6" height="12" rx="2" fill="#9755bf"/>
   <path d="M281 775 L333 797 L321 845 L270 822Z M519 775 L467 797 L479 845 L530 822Z" fill="#9f62c8" stroke="#8042a4" stroke-width="2.5" stroke-linejoin="round"/>
   <path d="M280 779 L328 799 M520 779 L472 799" stroke="#eac6f4" stroke-width="3" stroke-opacity=".7" stroke-linecap="round"/>
   <path d="M319 651 L319 684 M310 653 Q330 646 333 658 Q336 668 319 667 Q340 671 331 681 Q325 688 310 683" fill="none" stroke="url(#f-winter-gold)" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>
  </g>
  <g data-flame-part="winterBackDetails" opacity="0"><path d="M400 609 V875" stroke="#74399a" stroke-width="3" stroke-opacity=".6"/><path d="M335 614 Q400 640 465 614" fill="none" stroke="#d4a0e8" stroke-opacity=".5" stroke-width="4" stroke-linecap="round"/></g>
 </g>
 <g v-else-if="region==='scarf'" data-flame-part="winterScarf" opacity="0">
  <g data-flame-part="winterScarfFront">
   <g data-flame-part="winterScarfTail">
    <path d="M455 575 L506 581 L511 787 Q485 806 456 791Z" fill="url(#f-winter-knit)" stroke="#bd84ce" stroke-width="2.5" stroke-linejoin="round"/>
    <path d="M456 625 L507 633 L508 662 L456 653Z M456 701 L509 708 L510 736 L456 729Z M457 769 L511 775 L511 791 Q485 807 457 794Z" fill="url(#f-winter-cream)"/>
    <path d="M462 793 L461 817 M472 797 L472 822 M483 798 V824 M494 797 L495 821 M504 794 L506 816" stroke="#e6bfe9" stroke-width="6" stroke-linecap="round"/>
    <path d="M465 590 Q478 679 469 763" fill="none" stroke="#fff3fa" stroke-opacity=".38" stroke-width="4" stroke-linecap="round"/>
   </g>
  </g>
  <path d="M299 536 C345 521 455 521 501 536 Q519 550 513 578 Q507 596 487 599 Q400 618 313 599 Q293 596 287 578 Q281 550 299 536Z" fill="url(#f-winter-knit)" stroke="#b67acb" stroke-width="3"/>
  <path d="M317 538 Q310 563 318 595 M361 532 Q353 566 361 604 M406 531 Q399 567 406 606 M451 532 Q445 567 452 602 M490 540 Q486 563 491 590" fill="none" stroke="#fff2f9" stroke-width="14" stroke-opacity=".76" stroke-linecap="round"/>
  <path d="M301 543 Q400 527 498 543" fill="none" stroke="#fff5fb" stroke-width="4" stroke-opacity=".57" stroke-linecap="round"/>
 </g>
 <g v-else-if="region==='headBack'" data-flame-part="winterEarWarmers" opacity="0"><ellipse cx="199" cy="350" rx="30" ry="65" fill="url(#f-winter-cream)" stroke="#e3c1e5" stroke-width="3"/><ellipse cx="601" cy="350" rx="30" ry="65" fill="url(#f-winter-cream)" stroke="#e3c1e5" stroke-width="3"/></g>
 <g v-else data-flame-part="winterHat" opacity="0" transform="translate(400 -2) scale(1.065 1.1) translate(-400 0)">
  <path d="M199 243 C191 159 254 91 386 91 C516 83 593 151 602 243 Q402 283 199 243Z" fill="url(#f-winter-violet)" stroke="#ba7bd9" stroke-width="3"/>
  <path d="M225 191 C247 135 298 108 351 105 M405 102 Q491 108 535 162" fill="none" stroke="#e5acfa" stroke-opacity=".45" stroke-width="5" stroke-linecap="round"/>
  <path d="M290 133 Q281 168 285 207 M508 138 Q519 170 516 209" fill="none" stroke="#7634a3" stroke-opacity=".34" stroke-width="3" stroke-linecap="round"/>
  <use href="#f-winter-pom"/>
  <path d="M184 229 Q400 195 616 229 Q625 257 624 292 Q400 263 176 292 Q175 255 184 229Z" fill="url(#f-winter-knit)" stroke="#b781ce" stroke-width="3" stroke-linejoin="round"/>
  <path d="M187 238 Q400 207 613 238 M179 282 Q400 252 622 282" fill="none" stroke="#fff1fa" stroke-width="3.5" stroke-opacity=".7"/>
  <path d="M202 236 L199 281 M226 232 L224 278 M251 228 L250 274 M277 224 L277 271 M304 221 L305 268 M332 218 L334 266 M361 216 L363 264 M390 215 L392 263 M419 215 L421 263 M448 216 L450 264 M477 218 L479 266 M506 221 L508 268 M535 224 L537 271 M563 228 L565 274 M590 232 L592 278" fill="none" stroke="#c38cd4" stroke-width="5" stroke-linecap="round" opacity=".7"/>
  <g data-flame-part="winterHatLabel" transform="translate(411 245)"><rect x="-17" y="-20" width="34" height="39" rx="6" fill="#f9e8f5" stroke="#daa9dd" stroke-width="2"/><path d="M-6 -11 V10 M-6 -11 Q12 -14 8 -3 Q6 1 -6 0 Q14 -2 9 8 Q5 14 -6 10" fill="none" stroke="#ce8bc0" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/></g>
  <g data-flame-part="winterHatBack" opacity="0"><path d="M400 218 V265 M390 231 H410 M390 243 H410 M390 255 H410" stroke="#b47ac6" stroke-width="2.5" stroke-linecap="round"/></g>
 </g>
</template>
