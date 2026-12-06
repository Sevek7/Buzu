<script setup lang="ts">
defineProps<{region:'defs'|'torso'|'pants'|'shoe'|'hat'|'magnifier';side?:'Left'|'Right'}>();
</script>

<template>
 <template v-if="region==='defs'">
  <linearGradient id="f-detective-coat" x1=".1" y1="0" x2=".9" y2=".7"><stop stop-color="#ebba7f"/><stop offset=".34" stop-color="#bf8450"/><stop offset=".73" stop-color="#a1653e"/><stop offset="1" stop-color="#79452f"/></linearGradient>
  <linearGradient id="f-detective-lapel" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#efc28a"/><stop offset=".5" stop-color="#ca905a"/><stop offset="1" stop-color="#ad7047"/></linearGradient>
  <linearGradient id="f-detective-brown" x1=".1" y1="0" x2=".9" y2=".5"><stop stop-color="#a16c51"/><stop offset=".45" stop-color="#815139"/><stop offset="1" stop-color="#573525"/></linearGradient>
  <linearGradient id="f-detective-cap" x1=".2" y1="0" x2=".85" y2="1"><stop stop-color="#cf9b94"/><stop offset=".42" stop-color="#aa7778"/><stop offset=".8" stop-color="#82535f"/><stop offset="1" stop-color="#633e50"/></linearGradient>
  <linearGradient id="f-detective-gold" x1="0" y1="0" x2=".9" y2="1"><stop stop-color="#ffe4a0"/><stop offset=".35" stop-color="#edba59"/><stop offset=".7" stop-color="#bd8130"/><stop offset="1" stop-color="#8b5026"/></linearGradient>
  <linearGradient id="f-detective-glass" x1=".12" y1="0" x2=".85" y2="1"><stop stop-color="#f1ecff" stop-opacity=".78"/><stop offset=".4" stop-color="#a8b8ed" stop-opacity=".49"/><stop offset="1" stop-color="#6a72a8" stop-opacity=".36"/></linearGradient>
  <clipPath id="f-detective-head-cut"><path d="M-500 242 H1300 V850 H-500Z"/></clipPath>
  <g id="f-detective-magnifier-art">
   <g transform="rotate(14 0 26)">
    <path d="M-8 34 L-10 -77 Q0 -91 10 -77 L8 34 Q0 44 -8 34Z" fill="url(#f-detective-brown)" stroke="#53382d" stroke-width="3"/>
    <path d="M-7 -66 V-87 Q0 -96 7 -87 V-66Z" fill="url(#f-detective-gold)"/>
    <ellipse cy="-157" rx="63" ry="77" fill="#633a28" stroke="#4a302b" stroke-width="3"/>
    <ellipse cy="-160" rx="59" ry="73" fill="url(#f-detective-gold)"/>
    <ellipse cy="-160" rx="50" ry="63" fill="url(#f-detective-glass)" stroke="#574c68" stroke-width="4"/>
    <path d="M-33 -173 Q-20 -208 12 -210 M-30 -142 L27 -192" fill="none" stroke="#fff7ff" stroke-width="6" stroke-linecap="round" opacity=".48"/>
    <path d="M-49 -173 C-43 -205 -24 -224 3 -227" fill="none" stroke="#ffe5ac" stroke-width="3" stroke-linecap="round" opacity=".72"/>
    <path d="M-3 -53 V16" stroke="#d3a27a" stroke-opacity=".44" stroke-width="3" stroke-linecap="round"/>
   </g>
  </g>
 </template>
 <g v-else-if="region==='pants'" :data-flame-part="`detectivePants${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M276 827 Q329 816 384 841 L380 1129 Q318 1151 256 1120 C264 1016 265 916 276 827Z" fill="url(#f-detective-brown)" stroke="#6e4633" stroke-width="3"/>
  <path d="M313 942 Q302 1027 302 1099 M261 1106 Q315 1128 380 1110" fill="none" stroke="#c48f65" stroke-opacity=".45" stroke-width="3" stroke-linecap="round"/>
 </g>
 <g v-else-if="region==='shoe'" :data-flame-part="`detectiveShoe${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M269 1103 Q312 1084 358 1105 C379 1121 389 1158 375 1180 C349 1200 261 1199 242 1178 C234 1156 247 1120 269 1103Z" fill="url(#f-detective-brown)" stroke="#62402f" stroke-width="3"/>
  <path d="M241 1167 Q304 1188 378 1169 L375 1182 Q309 1206 243 1183Z" fill="#4b3028" stroke="#a37658" stroke-width="2"/>
  <path d="M259 1134 Q277 1116 305 1117 M321 1123 L341 1129 M320 1133 L343 1139" fill="none" stroke="#d2a07b" stroke-opacity=".64" stroke-width="4" stroke-linecap="round"/>
 </g>
 <g v-else-if="region==='torso'" data-flame-part="detectiveTorso" opacity="0">
  <!-- One coat silhouette covers the trunk and leg roots in either main view. -->
  <path data-flame-part="detectiveCoatBase" d="M341 549 Q400 563 459 549 C498 548 526 575 536 628 C542 726 557 857 606 983 Q570 1015 513 1023 L454 910 L346 910 L287 1023 Q230 1015 194 983 C243 857 258 726 264 628 C274 575 302 548 341 549Z" fill="url(#f-detective-coat)" stroke="#835039" stroke-width="3" stroke-linejoin="round"/>
  <g data-flame-part="detectiveFrontDetails">
   <path d="M348 555 Q400 578 452 555 L472 839 Q400 861 328 839Z" fill="url(#f-detective-brown)" stroke="#73482f" stroke-width="3"/>
   <path d="M350 551 L400 572 L450 551 L429 657 L399 679 L369 650Z" fill="#fff2dd" stroke="#d9b8a0" stroke-width="2"/>
   <path d="M350 552 L398 572 L377 613 L345 585Z M450 552 L402 572 L423 613 L455 585Z" fill="#fff9eb" stroke="#d9b8a0" stroke-width="2" stroke-linejoin="round"/>
   <path d="M390 578 L410 578 L419 599 L407 615 L421 685 L400 707 L379 685 L393 615 L382 600Z" fill="#473044" stroke="#342135" stroke-width="2"/>
   <path d="M345 598 L400 707 L455 598 L443 752 L400 785 L357 752Z" fill="url(#f-detective-brown)" stroke="#68412e" stroke-width="3"/>
   <path d="M400 710 V780" stroke="#4c3027" stroke-width="3"/>
   <g fill="url(#f-detective-gold)" stroke="#775027" stroke-width="1.5"><circle cx="402" cy="732" r="4.5"/><circle cx="402" cy="761" r="4.5"/></g>
   <path d="M322 797 Q400 812 478 797 L479 824 Q400 842 321 824Z" fill="#60402c" stroke="#4e3026" stroke-width="2"/>
   <rect x="375" y="800" width="51" height="34" rx="7" fill="url(#f-detective-gold)" stroke="#9e6729" stroke-width="2"/><rect x="387" y="807" width="27" height="20" rx="3" fill="#62412c"/><path d="M405 807 V826" stroke="#efbf5f" stroke-width="4" stroke-linecap="round"/>
   <path d="M339 550 L370 626 L352 651 L374 668 L316 855 L287 1023 Q243 1015 194 983 C237 871 254 739 264 629 C272 585 298 556 339 550Z" fill="url(#f-detective-coat)" stroke="#875137" stroke-width="3" stroke-linejoin="round"/>
   <path d="M461 550 L430 626 L448 651 L426 668 L484 855 L513 1023 Q557 1015 606 983 C563 871 546 739 536 629 C528 585 502 556 461 550Z" fill="url(#f-detective-coat)" stroke="#875137" stroke-width="3" stroke-linejoin="round"/>
   <path d="M339 550 L370 626 L352 651 L374 668 L319 815 L326 666 L303 619 L323 606 L309 572Z M461 550 L430 626 L448 651 L426 668 L481 815 L474 666 L497 619 L477 606 L491 572Z" fill="url(#f-detective-lapel)" stroke="#845136" stroke-width="3" stroke-linejoin="round"/>
   <path d="M317 576 L337 625 L322 638 M483 576 L463 625 L478 638 M292 832 L257 914 M508 832 L543 914" fill="none" stroke="#efc394" stroke-width="3" stroke-opacity=".62" stroke-linecap="round"/>
   <path d="M257 831 L307 849 L295 872 L247 855Z M543 831 L493 849 L505 872 L553 855Z" fill="#a46a43" stroke="#815037" stroke-width="2.5" stroke-linejoin="round"/>
   <g fill="#68452f" stroke="#d2a06d" stroke-width="2"><circle cx="348" cy="726" r="5"/><circle cx="335" cy="778" r="5"/><circle cx="452" cy="726" r="5"/><circle cx="465" cy="778" r="5"/></g>
   <path d="M207 978 Q244 1000 282 1007 M593 978 Q556 1000 518 1007" fill="none" stroke="#e3ac78" stroke-width="3" opacity=".6"/>
  </g>
  <g data-flame-part="detectiveBackDetails" opacity="0">
   <path d="M341 549 Q400 563 459 549 C498 548 526 575 536 628 C542 726 557 857 606 983 Q519 1026 408 1015 L400 957 L392 1015 Q281 1026 194 983 C243 857 258 726 264 628 C274 575 302 548 341 549Z" fill="url(#f-detective-coat)" stroke="#835039" stroke-width="3" stroke-linejoin="round"/>
   <path d="M340 550 Q400 568 460 550 L490 596 Q400 627 310 596Z" fill="url(#f-detective-lapel)" stroke="#835039" stroke-width="3"/>
   <path d="M270 645 Q400 675 530 645 L534 696 Q400 725 266 696Z" fill="url(#f-detective-lapel)" stroke="#98623f" stroke-width="3"/>
   <path d="M400 717 V950" fill="none" stroke="#805037" stroke-width="3" stroke-linecap="round"/>
   <path d="M258 792 Q400 812 542 792 L548 824 Q400 846 252 824Z" fill="url(#f-detective-lapel)" stroke="#835039" stroke-width="3"/>
   <g fill="#765035" stroke="#e0b07b" stroke-width="2"><circle cx="311" cy="814" r="6"/><circle cx="489" cy="814" r="6"/></g>
   <path d="M264 857 Q253 919 218 977 M536 857 Q547 919 582 977" fill="none" stroke="#e4b382" stroke-opacity=".48" stroke-width="4" stroke-linecap="round"/>
  </g>
 </g>
 <g v-else-if="region==='hat'" data-flame-part="detectiveHat" opacity="0">
  <path d="M190 239 C194 171 218 106 271 76 C335 39 437 42 502 75 C558 103 591 162 610 236 Q406 266 190 239Z" fill="url(#f-detective-cap)" stroke="#9d6c78" stroke-width="3"/>
  <path d="M211 202 C248 114 299 70 376 61 C435 61 495 93 541 151" fill="none" stroke="#ebbec0" stroke-opacity=".47" stroke-width="5" stroke-linecap="round"/>
  <path d="M392 57 C322 62 289 137 286 225 M402 57 C463 72 508 142 515 224 M214 197 Q244 142 276 125" fill="none" stroke="#744955" stroke-width="4" stroke-linecap="round" opacity=".68"/>
  <path d="M190 229 Q397 195 610 227 L613 248 Q400 224 186 250Z" fill="#65404f" stroke="#9b6c76" stroke-width="2.5"/>
  <path d="M377 52 Q371 41 378 34 Q398 25 417 36 Q425 43 419 54 Q399 62 377 52Z" fill="url(#f-detective-cap)" stroke="#9d6c78" stroke-width="3"/>
  <g data-flame-part="detectiveHatFront">
   <path d="M189 236 C229 214 294 209 368 213 C471 183 573 193 616 224 C636 239 624 259 602 266 C553 263 514 248 470 246 C368 250 296 280 231 280 C203 279 172 260 189 236Z" fill="url(#f-detective-brown)" stroke="#b27c7e" stroke-width="3"/>
   <path d="M202 237 C248 219 304 219 365 223 C465 194 562 202 607 228" fill="none" stroke="#d5a28f" stroke-width="4" opacity=".65" stroke-linecap="round"/>
  </g>
  <g data-flame-part="detectiveHatBack" opacity="0">
   <path d="M188 237 Q400 207 613 237 Q632 258 604 265 Q400 251 195 265 Q171 258 188 237Z" fill="url(#f-detective-brown)" stroke="#b27c7e" stroke-width="3"/>
   <path d="M347 233 Q400 223 453 233 L449 252 Q400 244 351 252Z" fill="#aa7878" stroke="#6e4856" stroke-width="2"/>
   <g fill="#593c4a"><circle cx="383" cy="239" r="3"/><circle cx="399" cy="238" r="3"/><circle cx="415" cy="239" r="3"/></g>
  </g>
 </g>
 <g v-else :data-flame-part="`detectiveMagnifier${side}`" opacity="0"><use href="#f-detective-magnifier-art"/></g>
</template>
