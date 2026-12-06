<script setup lang="ts">
defineProps<{region:'defs'|'torso'|'pants'|'shoe'|'cuff'|'case';side?:'Left'|'Right'}>();
</script>
<template>
 <template v-if="region==='defs'">
  <linearGradient id="f-business-suit" x1=".05" y1="0" x2=".95" y2="1"><stop stop-color="#535572"/><stop offset=".35" stop-color="#35384f"/><stop offset=".74" stop-color="#272a40"/><stop offset="1" stop-color="#1d2032"/></linearGradient>
  <linearGradient id="f-business-lapel" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="#676780"/><stop offset=".35" stop-color="#41445f"/><stop offset="1" stop-color="#2b2d45"/></linearGradient>
  <linearGradient id="f-business-shirt" x1="0" y1="0" x2=".75" y2="1"><stop stop-color="#fffdf8"/><stop offset=".55" stop-color="#f3eff6"/><stop offset="1" stop-color="#c9c4d7"/></linearGradient>
  <linearGradient id="f-business-tie" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#f17a91"/><stop offset=".38" stop-color="#cd3c62"/><stop offset="1" stop-color="#892743"/></linearGradient>
  <linearGradient id="f-business-shoe" x1=".1" y1="0" x2=".8" y2="1"><stop stop-color="#56546d"/><stop offset=".45" stop-color="#363447"/><stop offset="1" stop-color="#211e2e"/></linearGradient>
  <linearGradient id="f-business-case" x1="0" y1="0" x2="1" y2=".6"><stop stop-color="#d49340"/><stop offset=".35" stop-color="#b36e26"/><stop offset=".8" stop-color="#96501c"/><stop offset="1" stop-color="#753b1b"/></linearGradient>
  <linearGradient id="f-business-brass" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="#ffe5a0"/><stop offset=".45" stop-color="#e2b154"/><stop offset="1" stop-color="#a16a29"/></linearGradient>
  <g id="f-business-case-art">
   <path d="M-42 28 L-42 2 Q-42 -18 -22 -18 H22 Q42 -18 42 2 L42 28" fill="none" stroke="#643b23" stroke-width="13" stroke-linecap="round"/><path d="M-36 6 Q-36 -10 -20 -10 H20 Q36 -10 36 6" fill="none" stroke="#edb565" stroke-width="3" stroke-linecap="round"/>
   <path d="M-99 28 L98 20 L119 36 L119 215 Q118 229 100 233 L-96 240 Q-112 236 -112 220 L-112 47 Q-111 31 -99 28Z" fill="url(#f-business-case)" stroke="#693b20" stroke-width="4" stroke-linejoin="round"/>
   <path d="M98 25 L117 38 L117 214 L99 229Z" fill="#81431f" stroke="#d18a37" stroke-width="2"/>
   <path d="M-106 54 L98 45 L98 99 Q-1 118 -107 106Z" fill="#bf7a2c" stroke="#79421e" stroke-width="3" stroke-linejoin="round"/>
   <path d="M-100 40 L91 33 M-99 224 L88 216 M-102 59 L-102 205" fill="none" stroke="#f0bd6a" stroke-opacity=".6" stroke-width="2.5" stroke-linecap="round"/>
   <path d="M-68 33 L-68 232 M63 28 L63 226" stroke="#7f431f" stroke-width="11"/>
   <path d="M-66 35 L-66 231 M65 31 L65 224" stroke="#e1a44c" stroke-opacity=".7" stroke-width="3"/>
   <g fill="url(#f-business-brass)" stroke="#885522" stroke-width="2"><rect x="-77" y="92" width="24" height="33" rx="5"/><rect x="53" y="86" width="24" height="33" rx="5"/></g>
   <path d="M-65 100 V114 M65 94 V108" stroke="#fff0b2" stroke-width="3" stroke-linecap="round"/>
  </g>
 </template>
 <g v-else-if="region==='pants'" :data-flame-part="`businessPants${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M278 835 Q331 826 385 852 L379 1124 Q317 1142 252 1120 C264 1020 263 923 278 835Z" fill="#2b2e43"/>
  <path d="M321 933 L313 1104" stroke="#77768d" stroke-opacity=".47" stroke-width="3" stroke-linecap="round"/><path d="M274 953 Q269 1023 266 1077" fill="none" stroke="#44465e" stroke-width="5" stroke-opacity=".7" stroke-linecap="round"/>
  <path d="M256 1093 Q315 1110 380 1094 L379 1123 Q316 1142 252 1120Z" fill="#25283c" stroke="#55566e" stroke-width="2"/>
 </g>
 <g v-else-if="region==='shoe'" :data-flame-part="`businessShoe${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M268 1101 Q311 1087 357 1101 C380 1120 390 1160 373 1180 C344 1200 257 1198 240 1175 C234 1151 246 1117 268 1101Z" fill="url(#f-business-shoe)" stroke="#666077" stroke-width="3"/>
  <path d="M241 1166 Q303 1185 377 1169 L373 1184 Q310 1205 242 1184Z" fill="#201c2b" stroke="#655c71" stroke-width="2"/>
  <path d="M255 1145 Q313 1126 371 1150 M283 1117 L332 1120 M281 1127 L334 1130" fill="none" stroke="#8f879b" stroke-opacity=".5" stroke-width="2.5" stroke-linecap="round"/><path d="M256 1153 Q277 1142 298 1145" fill="none" stroke="#c1b7ce" stroke-width="4" stroke-linecap="round" opacity=".4"/>
 </g>
 <g v-else-if="region==='cuff'" :data-flame-part="`businessCuff${side}`" opacity="0"><path d="M-27 -27 Q0 -34 27 -27 L26 10 Q0 19 -26 10Z" fill="url(#f-business-shirt)" stroke="#c7bfd3" stroke-width="2.5"/><path d="M-26 -13 Q0 -3 26 -13" fill="none" stroke="#e2dce9" stroke-width="2"/><circle cx="-17" cy="-1" r="3.5" fill="url(#f-business-brass)"/></g>
 <g v-else-if="region==='torso'" data-flame-part="businessTorso" opacity="0">
  <path d="M345 549 Q400 566 455 549 C497 553 524 582 531 629 C539 707 536 771 542 843 Q548 885 520 902 Q400 925 280 902 Q252 885 258 843 C264 771 261 707 269 629 C276 582 303 553 345 549Z" fill="url(#f-business-suit)" stroke="#232539" stroke-width="3"/>
  <g data-flame-part="businessFrontDetails">
   <path d="M346 548 Q400 562 454 548 L450 605 L400 735 L350 605Z" fill="url(#f-business-shirt)" stroke="#bfb9cf" stroke-width="2"/>
   <path d="M348 550 L399 572 L377 610 L349 586Z M452 550 L401 572 L423 610 L451 586Z" fill="#fffdf8" stroke="#cec7dc" stroke-width="2" stroke-linejoin="round"/>
   <g data-flame-part="businessTie"><path d="M389 577 Q400 572 411 577 L416 593 L407 608 L419 686 L400 712 L381 686 L393 608 L384 593Z" fill="url(#f-business-tie)" stroke="#7d2946" stroke-width="2.5" stroke-linejoin="round"/><path d="M393 582 L404 594 L398 609 L405 682" fill="none" stroke="#ffa2b3" stroke-opacity=".5" stroke-width="3" stroke-linecap="round"/></g>
   <path d="M340 549 L301 600 L327 624 L313 646 L398 746 L365 644Z M460 549 L499 600 L473 624 L487 646 L402 746 L435 644Z" fill="url(#f-business-lapel)" stroke="#202238" stroke-width="3" stroke-linejoin="round"/>
   <path d="M340 556 L312 598 L336 620 M460 556 L488 598 L464 620 M398 746 L397 879" fill="none" stroke="#8b859f" stroke-opacity=".43" stroke-width="2.5" stroke-linecap="round"/>
   <path d="M464 652 L496 648 L498 660 L463 665Z" fill="#25283b" stroke="#7b768e" stroke-width="2"/><path d="M465 651 L470 635 L479 647 L487 633 L494 647Z" fill="#f5edf7"/>
   <path d="M279 785 L331 796 L327 809 L277 798Z M521 785 L469 796 L473 809 L523 798Z" fill="#26293c" stroke="#6a667f" stroke-width="2" stroke-linejoin="round"/>
   <circle cx="400" cy="763" r="6" fill="url(#f-business-brass)" stroke="#76603a" stroke-width="1.5"/><circle cx="400" cy="804" r="5.5" fill="url(#f-business-brass)" stroke="#76603a" stroke-width="1.5"/>
   <path d="M280 870 Q333 896 391 861 M520 870 Q467 896 409 861" fill="none" stroke="#53536d" stroke-width="2.5" stroke-opacity=".6"/>
  </g>
  <g data-flame-part="businessBackDetails" opacity="0"><path d="M341 550 Q400 570 459 550 L455 573 Q400 590 345 573Z" fill="url(#f-business-lapel)" stroke="#25283d" stroke-width="2.5"/><path d="M400 589 V831 M282 648 Q292 749 278 839 M518 648 Q508 749 522 839" fill="none" stroke="#636078" stroke-opacity=".5" stroke-width="2.5" stroke-linecap="round"/><path d="M400 834 L390 899 L410 899Z" fill="#1f2234"/><path d="M398 837 L390 893" stroke="#707087" stroke-width="2" stroke-opacity=".4"/></g>
 </g>
 <g v-else :data-flame-part="`businessCase${side}`" opacity="0" transform="translate(0 30)"><use href="#f-business-case-art"/></g>
</template>
