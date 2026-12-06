<script setup lang="ts">
defineProps<{region:'defs'|'torso'|'headBack'|'headFront'}>();
</script>
<template>
 <template v-if="region==='defs'">
  <linearGradient id="f-hoodie" x1="0" y1="0" x2="1" y2=".75"><stop stop-color="#75429b"/><stop offset=".32" stop-color="#51306e"/><stop offset=".7" stop-color="#3c2057"/><stop offset="1" stop-color="#29163f"/></linearGradient>
  <linearGradient id="f-hood-fold" x1="0" y1="0" x2=".4" y2="1"><stop stop-color="#8551ad"/><stop offset=".5" stop-color="#5b327d"/><stop offset="1" stop-color="#321b4b"/></linearGradient>
  <linearGradient id="f-knit" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#55316f"/><stop offset="1" stop-color="#2b193e"/></linearGradient>
  <linearGradient id="f-headphone" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="#a17cbb"/><stop offset=".28" stop-color="#714c91"/><stop offset=".7" stop-color="#4e306c"/><stop offset="1" stop-color="#332044"/></linearGradient>
  <linearGradient id="f-headphone-pad" x1="0" y1="0" x2="1" y2=".7"><stop stop-color="#271d32"/><stop offset=".55" stop-color="#43334f"/><stop offset=".8" stop-color="#80698e"/><stop offset="1" stop-color="#493654"/></linearGradient>
  <linearGradient id="f-headphone-band" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#835e9b"/><stop offset=".45" stop-color="#513168"/><stop offset="1" stop-color="#31213f"/></linearGradient>
  <linearGradient id="f-headphone-face" x1="0" y1="0" x2=".55" y2="1"><stop stop-color="#805a9b"/><stop offset=".5" stop-color="#65417f"/><stop offset="1" stop-color="#4b2f62"/></linearGradient>
  <g id="f-casual-sleeve-art">
   <path d="M-32 -15 C-43 7 -43 47 -36 94 Q0 107 36 94 C40 63 42 18 31 -13 Q0 -28 -32 -15Z" fill="url(#f-hoodie)" stroke="#321a49" stroke-width="3"/>
   <path d="M-36 80 Q0 92 36 80 L36 94 Q0 108 -36 94Z" fill="url(#f-gold)" stroke="#bd7d29" stroke-width="2"/>
   <path d="M-35 84 Q0 97 35 84 M-34 91 Q0 103 34 91" fill="none" stroke="#ffe6a2" stroke-width="2" opacity=".7"/>
   <path d="M-24 2 Q-30 33 -26 65" fill="none" stroke="#b77bdd" stroke-width="4" stroke-linecap="round" opacity=".35"/>
  </g>
  <g id="f-casual-earcup">
   <!-- A circular cup seen edge-on from Front/Back: cushion, barrel, then cap. -->
   <path d="M-8 -68 Q0 -72 8 -68 L9 -45 L-9 -45Z" fill="#4d345e" stroke="#9f7ab5" stroke-width="2"/>
   <g data-flame-part="headphoneCushion" transform="translate(17 0) scale(.16 1)"><circle r="54" fill="url(#f-headphone-pad)" stroke="#43304e" stroke-width="3"/><circle r="46" fill="none" stroke="#a58ab1" stroke-width="4" opacity=".35"/></g>
   <g data-flame-part="headphoneBarrel">
    <path d="M-17 -52 Q0 -57 17 -51 L17 51 Q0 57 -17 52Z" fill="url(#f-headphone)" stroke="#4b2d61" stroke-width="1.5" stroke-linejoin="round"/>
    <path d="M3 -49 Q7 0 3 49" fill="none" stroke="#b89bcb" stroke-width="2.5" opacity=".4"/>
   </g>
   <g data-flame-part="headphoneCircularCap" transform="translate(-17 0) scale(.045 1)">
    <circle r="52" fill="url(#f-headphone)" stroke="#452958" stroke-width="2.5"/>
    <circle r="46" fill="url(#f-headphone-face)" stroke="#d5b477" stroke-width="2"/>
    <path d="M-34 -16 Q-30 -36 -11 -39" fill="none" stroke="#d8bde9" stroke-width="3.5" stroke-linecap="round" opacity=".47"/>
    <g data-flame-part="headphoneCapEmblem" opacity="0"><path d="M0 -14 Q3 -3 13 0 Q3 3 0 14 Q-3 3 -13 0 Q-3 -3 0 -14Z" fill="#dabe87" opacity=".8"/></g>
   </g>
  </g>
 </template>
 <g v-else-if="region==='torso'" data-flame-part="casualTorso" opacity="0">
  <path d="M342 548 C303 553 280 572 272 617 C261 685 253 807 254 871 Q252 901 274 917 Q400 940 526 917 C548 902 548 885 546 871 C547 803 537 683 528 617 C520 572 497 553 458 548Z" fill="url(#f-hoodie)" stroke="#321a49" stroke-width="4"/>
  <path d="M273 634 C263 720 263 819 267 866 M527 634 C538 731 536 821 533 866" fill="none" stroke="#a772ca" stroke-opacity=".23" stroke-width="5" stroke-linecap="round"/>
  <g data-flame-part="casualBackDetails" opacity="0">
   <path d="M309 560 C297 610 309 693 357 717 Q400 741 443 717 C491 693 503 610 491 560 Q400 531 309 560Z" fill="url(#f-hood-fold)" stroke="#321a49" stroke-width="4"/>
   <path d="M330 581 C320 635 342 686 400 700 C458 686 480 635 470 581" fill="none" stroke="#b77bdd" stroke-opacity=".25" stroke-width="4"/>
   <path d="M400 722 L400 873" fill="none" stroke="#a16abf" stroke-opacity=".18" stroke-width="2"/>
  </g>
  <g data-flame-part="casualFrontDetails">
   <path d="M344 751 Q323 779 296 792 L293 852 Q331 864 369 847 L374 786Z M456 751 Q477 779 504 792 L507 852 Q469 864 431 847 L426 786Z" fill="#44255f" stroke="#2d183f" stroke-width="3"/>
   <path d="M344 757 Q329 782 308 792 M456 757 Q471 782 492 792" fill="none" stroke="#a16abd" stroke-width="4" stroke-linecap="round" opacity=".5"/>
   <path d="M397 603 L395 905 M406 603 L405 905" fill="none" stroke="#241333" stroke-width="7"/>
   <path d="M400 614 L400 904" fill="none" stroke="#b19abf" stroke-width="3" stroke-dasharray="2 4"/>
   <rect x="395" y="658" width="12" height="23" rx="4" fill="url(#f-gold)" stroke="#9e672c" stroke-width="1.5"/>
   <path d="M358 608 Q347 662 349 713 M442 608 Q453 662 451 713" fill="none" stroke="#281439" stroke-width="8" stroke-linecap="round"/>
   <path d="M357 608 Q348 663 350 710 M443 608 Q452 663 450 710" fill="none" stroke="#b6957f" stroke-width="3" stroke-linecap="round"/>
   <rect x="344" y="703" width="12" height="19" rx="3" fill="url(#f-gold)"/><rect x="444" y="703" width="12" height="19" rx="3" fill="url(#f-gold)"/>
   <path d="M463 671 L463 714 M452 685 Q464 675 473 686 Q482 696 465 700 Q486 701 477 712 Q470 719 452 715" fill="none" stroke="#e5b75f" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" opacity=".85"/>
  </g>
  <g data-flame-part="casualSideDetails" opacity="0">
   <path d="M301 551 Q359 528 423 552 C409 589 395 627 354 655 Q312 633 301 551Z" fill="url(#f-hood-fold)" stroke="#301743" stroke-width="4"/>
   <path d="M315 557 Q327 601 355 630 Q383 609 398 563" fill="none" stroke="#b578d4" stroke-width="4" opacity=".28"/>
   <path d="M356 667 Q345 768 351 873" fill="none" stroke="#2a173d" stroke-width="3"/>
  </g>
  <path d="M257 877 Q400 903 543 877 L540 909 Q400 941 260 909Z" fill="url(#f-knit)" stroke="#2d193e" stroke-width="3"/>
  <path d="M270 888 Q400 913 530 888 M271 898 Q400 925 529 898" fill="none" stroke="#8c5ca5" stroke-width="2" opacity=".42"/>
  <g data-flame-part="casualHoodFront">
   <path d="M294 549 Q321 527 356 539 L400 572 L444 539 Q479 527 506 549 C522 566 519 600 493 622 Q450 637 406 605 L400 586 L394 605 Q350 637 307 622 C281 600 278 566 294 549Z" fill="url(#f-hood-fold)" stroke="#301743" stroke-width="4"/>
   <path d="M299 553 Q324 546 354 554 L394 585 M501 553 Q476 546 446 554 L406 585" fill="none" stroke="#b578d4" stroke-width="5" stroke-linecap="round" opacity=".45"/>
   <path d="M299 582 Q333 610 382 606 M501 582 Q467 610 418 606" fill="none" stroke="#321a49" stroke-width="5" stroke-linecap="round"/>
  </g>
 </g>
 <g v-else-if="region==='headBack'" data-flame-part="casualHeadBack" opacity="0">
  <path data-flame-part="headphoneBandPad" d="M161 299 C115 45 671 45 639 299" fill="none" stroke="#291e37" stroke-width="32" stroke-linecap="round" transform="translate(0 7)"/>
  <path data-flame-part="headphoneBand" d="M161 299 C115 45 671 45 639 299" fill="none" stroke="url(#f-headphone-band)" stroke-width="29" stroke-linecap="round"/>
  <path data-flame-part="headphoneBandShine" d="M161 299 C115 45 671 45 639 299" fill="none" stroke="#d2a6e3" stroke-opacity=".3" stroke-width="5" stroke-linecap="round"/>
  <g data-flame-part="headphoneBackLeft"><use href="#f-casual-earcup"/></g>
  <g data-flame-part="headphoneBackRight"><use href="#f-casual-earcup"/></g>
 </g>
 <g v-else data-flame-part="casualHeadFront" opacity="0">
  <g data-flame-part="headphoneFrontLeft"><use href="#f-casual-earcup"/></g>
  <g data-flame-part="headphoneFrontRight"><use href="#f-casual-earcup"/></g>
 </g>
</template>
