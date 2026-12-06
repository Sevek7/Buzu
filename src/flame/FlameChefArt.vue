<script setup lang="ts">
defineProps<{region:'defs'|'torso'|'pants'|'hat'|'utensil';side?:'Left'|'Right'}>();
</script>
<template>
 <template v-if="region==='defs'">
  <linearGradient id="f-chef-white" x1=".2" y1="0" x2=".8" y2="1"><stop stop-color="#fffdfb"/><stop offset=".42" stop-color="#f6effb"/><stop offset=".78" stop-color="#e6d5ee"/><stop offset="1" stop-color="#bda0d3"/></linearGradient>
  <radialGradient id="f-chef-puff" cx="38%" cy="26%" r="80%"><stop stop-color="#fffefa"/><stop offset=".5" stop-color="#f7eef9"/><stop offset=".8" stop-color="#e6cfee"/><stop offset="1" stop-color="#b994d1"/></radialGradient>
  <linearGradient id="f-chef-puff-seam" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#b18fc9" stop-opacity="0"/><stop offset=".75" stop-color="#b18fc9" stop-opacity=".6"/><stop offset="1" stop-color="#a785c4" stop-opacity=".85"/></linearGradient>
  <linearGradient id="f-chef-gold" x1=".2" y1="0" x2=".8" y2="1"><stop stop-color="#ffe68d"/><stop offset=".3" stop-color="#ffd14b"/><stop offset=".7" stop-color="#f6b62e"/><stop offset="1" stop-color="#d58e20"/></linearGradient>
  <linearGradient id="f-chef-pocket" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#e8a72d"/><stop offset=".23" stop-color="#f9c747"/><stop offset=".73" stop-color="#f8c449"/><stop offset="1" stop-color="#eab03b"/></linearGradient>
  <linearGradient id="f-chef-purple" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="#9266b7"/><stop offset=".55" stop-color="#67418e"/><stop offset="1" stop-color="#482c69"/></linearGradient>
  <linearGradient id="f-chef-pants" x1="0" y1="0" x2="1" y2=".3"><stop stop-color="#9c76b6"/><stop offset=".45" stop-color="#c7a0d8"/><stop offset="1" stop-color="#88629f"/></linearGradient>
  <linearGradient id="f-chef-metal" x1="0" y1="0" x2="1" y2=".2"><stop stop-color="#806b91"/><stop offset=".35" stop-color="#f4e8f3"/><stop offset=".65" stop-color="#bba6cc"/><stop offset="1" stop-color="#705c82"/></linearGradient>
  <linearGradient id="f-chef-wood" x1="0" y1="0" x2="1" y2=".1"><stop stop-color="#ad7042"/><stop offset=".4" stop-color="#e4af6c"/><stop offset="1" stop-color="#b57543"/></linearGradient>
  <g id="f-chef-sleeve-art">
   <path d="M-31 -16 C-43 11 -43 56 -37 97 Q0 112 37 97 C43 57 42 10 31 -16 Q0 -29 -31 -16Z" fill="url(#f-chef-white)"/>
   <path d="M-38 79 Q0 96 38 79 L37 98 Q0 114 -37 98Z" fill="#eadcf2" stroke="#b293c9" stroke-width="2.5"/>
   <path d="M-37 94 Q0 109 37 94" fill="none" stroke="#e5b961" stroke-width="3"/>
   <path d="M-26 13 Q-31 39 -27 63" fill="none" stroke="#fffdfa" stroke-width="5" stroke-linecap="round" opacity=".7"/>
  </g>
 </template>
 <g v-else-if="region==='pants'" :data-flame-part="`chefPants${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M281 841 Q329 832 380 854 L376 1121 Q322 1141 259 1116 C266 1025 269 928 281 841Z" fill="url(#f-chef-pants)" stroke="#9671ad" stroke-width="2.5"/>
  <path d="M359 947 L358 1082 M275 1083 Q320 1097 374 1087" fill="none" stroke="#87609e" stroke-width="2.5" stroke-linecap="round" opacity=".5"/>
 </g>
 <g v-else-if="region==='torso'" data-flame-part="chefTorso" opacity="0">
  <path d="M345 548 Q400 570 455 548 C498 555 524 585 530 632 C538 703 542 795 545 871 Q548 900 527 918 Q400 941 273 918 Q252 900 255 871 C258 795 262 703 270 632 C276 585 302 555 345 548Z" fill="url(#f-chef-white)" stroke="#bb9fcd" stroke-width="3"/>
  <path d="M282 698 Q274 794 279 872 M518 698 Q526 794 521 872" fill="none" stroke="#c0a0d0" stroke-width="4" stroke-linecap="round" opacity=".3"/>
  <g data-flame-part="chefFrontDetails">
   <path d="M345 550 Q375 558 400 577 Q425 558 455 550 Q445 580 400 607 Q355 580 345 550Z" fill="url(#f-chef-purple)" stroke="#74528d" stroke-width="2"/>
   <path d="M354 552 Q377 566 395 583 M446 552 Q423 566 405 583" fill="none" stroke="#b891d3" stroke-width="3" stroke-linecap="round" opacity=".58"/>
   <path d="M393 578 Q400 574 407 578 L407 588 Q400 594 393 588Z" fill="#f2bb53" stroke="#a86c2a" stroke-width="1.5"/>
   <path d="M354 577 Q349 607 354 650 M446 577 Q451 607 446 650" fill="none" stroke="#ad741f" stroke-width="16" stroke-linecap="round"/>
   <path d="M354 580 Q351 612 356 650 M446 580 Q449 612 444 650" fill="none" stroke="#f5ba3d" stroke-width="10" stroke-linecap="round"/>
   <path d="M330 638 Q400 650 470 638 L478 738 L509 872 Q512 897 400 902 Q288 897 291 872 L322 738Z" fill="url(#f-chef-gold)" stroke="#cf932a" stroke-width="3" stroke-linejoin="round"/>
   <path d="M331 645 Q400 658 469 645 M303 876 Q400 896 497 876" fill="none" stroke="#fff0ad" stroke-width="2" stroke-dasharray="5 5" opacity=".65"/>
   <g fill="#93692b" stroke="#f8d67e" stroke-width="1.5"><rect x="346" y="620" width="17" height="20" rx="4"/><rect x="437" y="620" width="17" height="20" rx="4"/></g>
   <path d="M353 625 L353 635 M445 625 L445 635" fill="none" stroke="#e5b85f" stroke-width="3" stroke-linecap="round"/>
   <g transform="translate(400 675)" fill="#a6691f">
    <path d="M0 -11 Q2 -3 10 0 Q2 2 0 11 Q-2 2 -10 0 Q-2 -3 0 -11Z"/>
    <path d="M-29 0 H-18 M18 0 H29" fill="none" stroke="#ac762a" stroke-width="2" stroke-linecap="round"/>
   </g>
   <text x="400" y="719" text-anchor="middle" font-family="Trebuchet MS, sans-serif" font-size="25" font-weight="700" letter-spacing="3" fill="#8c5519">CHEF</text>
   <path d="M343 753 Q400 760 457 753 L454 824 Q450 845 400 849 Q350 845 346 824Z" fill="#ac7726" opacity=".23" transform="translate(0 3)"/>
   <path d="M343 749 Q400 757 457 749 L454 822 Q450 842 400 846 Q350 842 346 822Z" fill="url(#f-chef-pocket)" stroke="#bc8425" stroke-width="3"/>
   <path d="M344 750 Q400 758 456 750 L455 760 Q400 769 345 760Z" fill="#ffe38d" opacity=".73"/>
   <path d="M352 773 L355 818 Q359 834 400 837 Q441 834 445 818 L448 773" fill="none" stroke="#ffe59b" stroke-width="2" stroke-dasharray="4 4" opacity=".8"/>
   <path d="M316 751 Q306 811 306 846" fill="none" stroke="#fff0ae" stroke-width="4" stroke-linecap="round" opacity=".34"/>
  </g>
  <g data-flame-part="chefBackDetails" opacity="0">
   <path d="M346 550 Q400 566 454 550 L446 567 Q400 586 354 567Z" fill="url(#f-chef-purple)" stroke="#74528d" stroke-width="2"/>
   <path d="M353 568 Q400 586 447 568" fill="none" stroke="#bd852b" stroke-width="13" stroke-linecap="round"/>
   <path d="M353 567 Q400 585 447 567" fill="none" stroke="#f6c755" stroke-width="8" stroke-linecap="round"/>
   <path d="M400 604 L400 877 M288 883 Q400 910 512 883" fill="none" stroke="#c3a5d3" stroke-width="2.5" opacity=".5"/>
   <path d="M263 731 Q400 753 537 731 L539 751 Q400 774 261 751Z" fill="url(#f-chef-gold)" stroke="#d39b3b" stroke-width="2"/>
   <path d="M395 750 C370 728 347 734 350 750 C354 771 381 766 399 753 C418 771 445 772 450 752 C454 735 430 728 405 750Z" fill="#f5c15a" stroke="#c28a2f" stroke-width="2.5"/>
   <path d="M394 756 Q380 786 369 806 L391 801 L404 762 M406 756 Q419 786 431 806 L409 801 L396 762" fill="#efb33e" stroke="#c28a2f" stroke-width="2" stroke-linejoin="round"/>
   <path d="M361 748 Q380 740 392 750 M408 750 Q428 741 440 749 M382 792 L394 765 M418 792 L406 765" fill="none" stroke="#ffde87" stroke-width="2.5" stroke-linecap="round"/>
   <ellipse cx="400" cy="752" rx="9" ry="12" fill="#ffd875" stroke="#c28a2f" stroke-width="2"/>
  </g>
  <path d="M273 911 Q400 934 527 911" fill="none" stroke="#fef9fb" stroke-width="4" opacity=".8"/>
 </g>
 <g v-else-if="region==='hat'" data-flame-part="chefHat" opacity="0">
  <path d="M222 227 C171 231 148 196 155 153 C163 110 206 79 263 91 C299 96 329 118 350 145 C367 152 432 152 450 145 C474 114 505 93 542 88 C595 82 632 111 643 149 C654 190 628 226 580 229 Q400 258 222 227Z" fill="url(#f-chef-puff)" stroke="#dbbfe8" stroke-width="3"/>
  <path d="M262 113 C264 60 312 24 381 23 C452 19 512 55 527 106 C545 168 496 204 408 210 C323 216 258 180 262 113Z" fill="url(#f-chef-puff)" stroke="url(#f-chef-puff-seam)" stroke-width="4"/>
  <path d="M181 144 Q192 116 221 109 M307 69 Q344 38 392 38" fill="none" stroke="#fffdfc" stroke-width="8" stroke-linecap="round" opacity=".54"/>
  <path d="M224 191 Q254 206 284 202 M518 199 Q553 204 580 187" fill="none" stroke="#b08bc6" stroke-width="3.5" stroke-linecap="round" opacity=".43"/>
  <path d="M216 207 Q400 176 584 207 Q587 237 598 258 Q400 244 202 258 Q213 237 216 207Z" fill="url(#f-chef-white)" stroke="#b797d0" stroke-width="3" stroke-linejoin="round"/>
  <path d="M218 216 Q400 187 582 216 M209 249 Q400 231 591 249" fill="none" stroke="#fffafd" stroke-width="3.5" opacity=".75"/>
  <path d="M203 258 Q400 242 597 258" fill="none" stroke="#8860ac" stroke-width="4.5" stroke-linecap="round"/>
  <g data-flame-part="chefHatBack" opacity="0"><path d="M400 194 L400 244 M389 208 L410 208 M389 219 L410 219 M389 230 L410 230" fill="none" stroke="#c0a2d0" stroke-width="2.5" stroke-linecap="round"/></g>
 </g>
 <g v-else :data-flame-part="`chefUtensil${side}`" opacity="0" transform="translate(0 28) rotate(-55)">
  <rect x="-7" y="-72" width="14" height="122" rx="7" fill="url(#f-chef-wood)" stroke="#9c683f" stroke-width="2"/>
  <path d="M-2 -58 L-2 40" fill="none" stroke="#f5d295" stroke-width="2" stroke-linecap="round" opacity=".65"/>
  <g v-if="side==='Left'" fill="none" stroke="url(#f-chef-metal)" stroke-width="5" stroke-linecap="round" stroke-linejoin="round">
   <path d="M-5 -71 C-56 -112 -29 -171 0 -174 C29 -171 56 -112 5 -71Z"/><path d="M-3 -72 C-27 -114 -15 -166 0 -174 C15 -166 27 -114 3 -72 M0 -74 L0 -173"/>
  </g>
  <g v-else>
   <path d="M0 -69 L0 -96" fill="none" stroke="#9e87b2" stroke-width="10" stroke-linecap="round"/>
   <path d="M-2 -73 L-2 -92" fill="none" stroke="#e7d8ee" stroke-width="2" stroke-linecap="round"/>
   <path d="M-27 -164 Q0 -173 27 -164 L30 -112 Q24 -91 0 -91 Q-24 -91 -30 -112Z M-19 -152 Q-19 -156 -16 -156 Q-13 -156 -13 -152 L-11 -119 Q-11 -115 -14 -115 Q-17 -115 -17 -119Z M-3 -154 Q-3 -158 0 -158 Q3 -158 3 -154 L3 -117 Q3 -113 0 -113 Q-3 -113 -3 -117Z M13 -152 Q13 -156 16 -156 Q19 -156 19 -152 L17 -119 Q17 -115 14 -115 Q11 -115 11 -119Z" fill="url(#f-chef-metal)" fill-rule="evenodd" stroke="#8a729c" stroke-width="2" stroke-linejoin="round"/>
  </g>
 </g>
</template>
