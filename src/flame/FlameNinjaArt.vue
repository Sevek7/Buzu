<script setup lang="ts">
defineProps<{region:'defs'|'scarf'|'torso'|'pants'|'boot'|'collar'|'headBack'|'headFront';side?:'Left'|'Right'}>();
</script>

<template>
 <template v-if="region==='defs'">
  <linearGradient id="f-ninja-cloth" x1=".1" y1="0" x2=".85" y2="1"><stop stop-color="#76508e"/><stop offset=".3" stop-color="#4a305f"/><stop offset=".7" stop-color="#34223f"/><stop offset="1" stop-color="#24182f"/></linearGradient>
  <linearGradient id="f-ninja-violet" x1=".15" y1="0" x2=".8" y2="1"><stop stop-color="#c77be6"/><stop offset=".32" stop-color="#9849bc"/><stop offset=".7" stop-color="#71329a"/><stop offset="1" stop-color="#4d246d"/></linearGradient>
  <linearGradient id="f-ninja-gold" x1=".1" y1="0" x2=".8" y2="1"><stop stop-color="#fff2af"/><stop offset=".37" stop-color="#ffd166"/><stop offset=".76" stop-color="#e5a02e"/><stop offset="1" stop-color="#ad6627"/></linearGradient>
  <linearGradient id="f-ninja-plate" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="#fff5df"/><stop offset=".35" stop-color="#e9dbe5"/><stop offset=".67" stop-color="#b9a5be"/><stop offset="1" stop-color="#f2dfe8"/></linearGradient>
  <g id="f-ninja-shoulder-art"><path d="M-31 -17 C-45 8 -45 63 -35 89 Q0 105 35 89 C45 63 45 8 31 -17 Q0 -29 -31 -17Z" fill="url(#f-ninja-cloth)" stroke="#78528b" stroke-width="2.5"/><path d="M-39 24 Q0 13 39 24 M-38 67 Q0 56 38 67" fill="none" stroke="#c8a3d2" stroke-opacity=".66" stroke-width="3" stroke-linecap="round"/></g>
  <g id="f-ninja-knot-art">
   <path d="M-3 -5 C-35 -46 -86 -58 -101 -43 C-105 -25 -82 -5 -54 6 C-81 11 -112 41 -99 55 C-79 66 -44 45 -14 17Z" fill="url(#f-ninja-violet)" stroke="#9c59bc" stroke-width="3" stroke-linejoin="round"/>
   <path d="M-11 -5 Q-24 -21 -43 -29 M-17 12 Q-40 28 -61 34" fill="none" stroke="#dc9eed" stroke-opacity=".34" stroke-width="4" stroke-linecap="round"/>
   <ellipse rx="18" ry="23" fill="url(#f-ninja-violet)" stroke="#713a94" stroke-width="3"/>
  </g>
 </template>
 <g v-else-if="region==='scarf'" data-flame-part="ninjaScarf" opacity="0">
  <path d="M367 551 C300 575 253 550 210 560 C174 570 150 599 125 596 C140 623 183 640 222 623 C261 600 312 623 376 594Z" fill="url(#f-ninja-violet)" stroke="#9f61bd" stroke-width="3" stroke-linejoin="round"/>
  <path d="M374 570 C309 598 279 639 225 643 C180 640 142 651 108 683 Q145 668 165 691 C198 733 244 722 277 682 Q317 644 387 607Z" fill="url(#f-ninja-violet)" stroke="#9f61bd" stroke-width="3" stroke-linejoin="round"/>
  <path d="M127 595 Q172 629 213 612 M111 683 Q145 662 169 685 C206 723 239 711 273 678" fill="none" stroke="url(#f-ninja-gold)" stroke-width="6" stroke-linecap="round"/>
  <path d="M340 581 Q260 586 208 596 M350 607 Q273 644 223 679" fill="none" stroke="#d998ed" stroke-width="5" stroke-linecap="round" opacity=".29"/>
 </g>
 <g v-else-if="region==='pants'" :data-flame-part="`ninjaPants${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M277 832 Q330 824 385 850 L380 1126 Q315 1145 251 1120 C261 1024 262 921 277 832Z" fill="#34243f"/>
  <path d="M280 941 Q271 1007 272 1064 M347 946 Q352 1014 352 1068" fill="none" stroke="#8f639f" stroke-opacity=".32" stroke-width="4" stroke-linecap="round"/>
  <path d="M260 1066 Q315 1086 381 1068 L380 1091 Q317 1112 257 1089Z" fill="url(#f-ninja-gold)" stroke="#c48934" stroke-width="2"/>
  <path d="M264 1071 Q315 1091 376 1074" fill="none" stroke="#fff0a0" stroke-width="3" stroke-opacity=".7"/>
 </g>
 <g v-else-if="region==='boot'" :data-flame-part="`ninjaBoot${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M269 1094 Q311 1081 358 1098 C380 1120 390 1161 373 1181 C344 1202 257 1197 240 1175 C234 1151 248 1113 269 1094Z" fill="url(#f-ninja-cloth)" stroke="#805292" stroke-width="3"/>
  <path d="M240 1168 Q302 1184 377 1170 L373 1184 Q310 1202 242 1184Z" fill="#281b35" stroke="#90639e" stroke-width="2"/>
  <path d="M260 1126 Q282 1111 310 1114 M267 1136 Q286 1127 305 1129" fill="none" stroke="#b687ca" stroke-width="3" stroke-linecap="round" opacity=".4"/>
 </g>
 <g v-else-if="region==='torso'" data-flame-part="ninjaTorso" opacity="0">
  <path d="M345 548 Q400 566 455 548 C495 552 523 580 529 629 C537 700 538 768 541 825 C547 873 519 900 475 907 Q400 918 325 907 C281 900 253 873 259 825 C262 768 263 700 271 629 C277 580 305 552 345 548Z" fill="#34243f"/>
  <path d="M345 548 Q400 566 455 548 C495 552 523 580 529 629 L535 790 Q400 815 265 790 L271 629 C277 580 305 552 345 548Z" fill="url(#f-ninja-cloth)"/>
  <g data-flame-part="ninjaFrontDetails">
   <path d="M347 562 L454 643 L407 784 L347 796 L398 668 L319 603Z" fill="#261b34" stroke="#5d3c74" stroke-width="2.5" stroke-linejoin="round"/>
   <path d="M453 568 L399 668 L349 780 M398 668 L443 681" fill="none" stroke="url(#f-ninja-gold)" stroke-width="3.5" stroke-linecap="round"/>
   <path d="M285 732 L317 700 L342 712 M515 732 L483 700 L458 712" fill="none" stroke="#9a72aa" stroke-opacity=".47" stroke-width="3" stroke-linecap="round"/>
   <path d="M464 652 Q460 668 449 673 Q465 676 480 666 L475 650 M461 676 L468 683" fill="none" stroke="url(#f-ninja-gold)" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>
   <path d="M283 856 Q310 868 330 846 M517 856 Q490 868 470 846" fill="none" stroke="#d6af5a" stroke-width="3" stroke-linecap="round"/>
   <path d="M401 844 V899" stroke="#21192b" stroke-width="3"/>
  </g>
  <g data-flame-part="ninjaBackDetails" opacity="0">
   <path d="M400 600 V784 M286 710 Q313 721 336 718 M514 710 Q487 721 464 718" fill="none" stroke="#1e1828" stroke-width="4" stroke-linecap="round"/>
   <path d="M300 849 L342 853 L338 878 L303 874Z M500 849 L458 853 L462 878 L497 874Z" fill="none" stroke="#79538c" stroke-width="2.5" stroke-linejoin="round"/>
  </g>
  <path d="M263 788 Q400 809 537 788 L540 827 Q400 850 260 827Z" fill="url(#f-ninja-violet)" stroke="#46275b" stroke-width="3"/>
  <path d="M269 798 Q400 817 531 798 M267 819 Q400 841 533 819" fill="none" stroke="#b276ca" stroke-opacity=".56" stroke-width="2.5"/>
  <g data-flame-part="ninjaBeltFront">
   <rect x="372" y="802" width="56" height="34" rx="7" fill="url(#f-ninja-gold)" stroke="#ae7832" stroke-width="2"/><rect x="385" y="811" width="30" height="16" rx="3" fill="#59316d"/><path d="M405 811 V830" stroke="#fff0ad" stroke-width="3" stroke-linecap="round"/>
   <path d="M444 805 L443 834 M310 803 L309 836 M491 803 L492 835" stroke="#3e244f" stroke-width="8" stroke-linecap="round"/>
  </g>
  <g data-flame-part="ninjaBeltBack" opacity="0"><path d="M394 807 V841 M315 804 L314 837 M485 804 L486 837" stroke="#3e244f" stroke-width="9" stroke-linecap="round"/></g>
 </g>
 <g v-else-if="region==='collar'" data-flame-part="ninjaCollar" opacity="0">
  <path d="M309 538 Q400 560 491 538 Q511 552 502 577 Q450 606 400 642 Q350 606 298 577 Q289 552 309 538Z" fill="url(#f-ninja-violet)" stroke="#693482" stroke-width="3" stroke-linejoin="round"/>
  <path d="M308 546 Q400 581 493 545 M306 569 Q351 583 397 615 Q450 584 495 567" fill="none" stroke="#d28ce7" stroke-opacity=".37" stroke-width="3.5" stroke-linecap="round"/>
  <g data-flame-part="ninjaChestClasp" transform="translate(400 612) scale(.44)"><use href="#f-star"/></g>
 </g>
 <g v-else-if="region==='headBack'" data-flame-part="ninjaHeadTies" opacity="0"><use href="#f-ninja-knot-art"/></g>
 <g v-else data-flame-part="ninjaHeadwear" opacity="0">
  <g clip-path="url(#f-head-clip)">
   <path d="M130 262 Q400 224 670 262 L675 327 Q400 298 125 327Z" fill="url(#f-ninja-cloth)" stroke="#8c589f" stroke-width="3"/>
   <path d="M140 267 Q400 233 660 267 M140 320 Q400 293 660 320" fill="none" stroke="#b083c3" stroke-opacity=".44" stroke-width="3"/>
   <g data-flame-part="ninjaMaskSurface">
    <path data-flame-part="ninjaMaskShape" d="M100 452 Q255 484 342 467 C365 466 381 443 393 438 Q400 435 407 438 C419 443 435 466 458 467 Q545 484 700 452 V660 H100Z" fill="url(#f-ninja-violet)" stroke="#71328b" stroke-width="2"/>
    <g data-flame-part="ninjaMaskFolds"><path data-flame-part="ninjaMaskTop" d="M100 452 Q255 484 342 467 C365 466 381 443 393 438 Q400 435 407 438 C419 443 435 466 458 467 Q545 484 700 452" transform="translate(0 4)" fill="none" stroke="#dda4ee" stroke-opacity=".46" stroke-width="3" stroke-linecap="round"/><path data-flame-part="ninjaMaskCreases" d="M220 493 Q330 521 390 491 Q400 487 410 491 Q470 521 620 493 M250 524 Q340 542 400 529 Q460 542 590 524" fill="none" stroke="#582976" stroke-opacity=".34" stroke-width="3.5" stroke-linecap="round"/></g>
   </g>
  </g>
  <g data-flame-part="ninjaHeadPlate" transform="translate(400 276)">
   <path d="M-58 -25 Q0 -32 58 -25 Q68 -23 68 -14 L65 16 Q64 25 53 26 Q0 31 -53 26 Q-64 25 -65 16 L-68 -14 Q-68 -23 -58 -25Z" fill="url(#f-ninja-plate)" stroke="#8e719c" stroke-width="3"/>
   <path d="M-54 -19 Q0 -25 54 -19" fill="none" stroke="#fff7f0" stroke-width="3" stroke-linecap="round" opacity=".75"/>
   <g fill="#89708e"><circle cx="-53" r="3"/><circle cx="53" r="3"/></g>
   <path d="M0 -19 Q6 -7 19 0 Q6 7 0 19 Q-6 7 -19 0 Q-6 -7 0 -19Z" fill="url(#f-ninja-gold)" stroke="#b47b38" stroke-width="2"/>
   <path d="M0 -12 L2 -2 L12 0 L2 2 L0 12 L-2 2 L-12 0 L-2 -2Z" fill="#fff6b6"/>
  </g>
  <g data-flame-part="ninjaKnotRear" opacity="0" transform="translate(400 290)"><use href="#f-ninja-knot-art" transform="rotate(-80) scale(.85)"/></g>
 </g>
</template>
