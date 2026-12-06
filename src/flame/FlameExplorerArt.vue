<script setup lang="ts">
defineProps<{region:'defs'|'pack'|'torso'|'shorts'|'shoe'|'head';side?:'Left'|'Right'}>();
</script>
<template>
 <template v-if="region==='defs'">
  <linearGradient id="f-explorer-green" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#6d8960"/><stop offset=".4" stop-color="#43654a"/><stop offset="1" stop-color="#253f36"/></linearGradient>
  <linearGradient id="f-explorer-leather" x1="0" y1="0" x2="1" y2=".7"><stop stop-color="#e6ab54"/><stop offset=".35" stop-color="#c77a2d"/><stop offset="1" stop-color="#874924"/></linearGradient>
  <linearGradient id="f-explorer-gold" x1=".15" y1="0" x2=".8" y2="1"><stop stop-color="#fff0a1"/><stop offset=".45" stop-color="#edc34a"/><stop offset="1" stop-color="#bc7e28"/></linearGradient>
  <linearGradient id="f-explorer-lens" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="#241e44"/><stop offset=".45" stop-color="#625296"/><stop offset=".8" stop-color="#a889da"/><stop offset="1" stop-color="#463267"/></linearGradient>
  <g id="f-explorer-sleeve"><path d="M-32 -15 C-44 10 -44 45 -36 86 Q0 103 36 86 C42 50 42 13 31 -13 Q0 -28 -32 -15Z" fill="url(#f-explorer-green)" stroke="#2a4438" stroke-width="3"/><path d="M-37 76 Q0 92 37 76 L36 88 Q0 104 -36 88Z" fill="#9da77a" stroke="#425b40" stroke-width="2"/><path d="M-25 3 Q-32 30 -27 57" fill="none" stroke="#afc28c" stroke-opacity=".4" stroke-width="4" stroke-linecap="round"/></g>
  <g id="f-explorer-pack">
   <path d="M277 594 Q400 562 523 594 Q557 613 565 658 L582 908 Q580 952 540 965 Q400 990 260 965 Q220 952 218 908 L235 658 Q243 613 277 594Z" fill="url(#f-explorer-leather)" stroke="#754627" stroke-width="5"/>
   <path d="M260 666 Q400 640 540 666 L549 888 Q400 922 251 888Z" fill="#ae652b" stroke="#e9a552" stroke-width="3"/>
   <path d="M268 624 Q400 590 532 624 L536 709 Q400 742 264 709Z" fill="url(#f-explorer-leather)" stroke="#874c27" stroke-width="4"/>
   <path d="M290 713 L288 923 M510 713 L512 923" stroke="#754629" stroke-width="21" stroke-linecap="round"/><path d="M290 715 L288 925 M510 715 L512 925" stroke="#dfa350" stroke-width="12" stroke-linecap="round"/>
   <rect x="277" y="785" width="26" height="31" rx="5" fill="url(#f-explorer-gold)"/><rect x="497" y="785" width="26" height="31" rx="5" fill="url(#f-explorer-gold)"/>
   <path d="M329 804 Q400 788 471 804 L474 910 Q400 928 326 910Z" fill="url(#f-explorer-leather)" stroke="#874c27" stroke-width="3"/><path d="M327 819 Q400 838 473 819" fill="none" stroke="#efb563" stroke-width="3"/>
   <path d="M370 590 Q370 548 400 548 Q430 548 430 590" fill="none" stroke="#996032" stroke-width="13"/>
   <g transform="rotate(-5 400 590)">
    <path d="M236 552 Q404 528 550 552 L550 627 Q404 647 236 628Z" fill="#a1a25b" stroke="#687442" stroke-width="4"/>
    <ellipse cx="550" cy="590" rx="35" ry="39" fill="#b9b76a" stroke="#6a7441" stroke-width="4"/>
    <ellipse cx="236" cy="590" rx="35" ry="39" fill="#b9b76a" stroke="#6a7441" stroke-width="4"/>
    <path d="M239 616 C207 614 209 565 238 564 C266 566 258 606 238 604 C223 603 223 578 237 578 Q250 579 242 592" fill="none" stroke="#69763d" stroke-width="4" stroke-linecap="round"/>
    <path d="M318 543 Q302 590 318 638 M478 541 Q463 588 479 637" fill="none" stroke="#72542f" stroke-width="16"/>
    <path d="M322 548 Q310 590 322 631 M482 546 Q470 589 483 631" fill="none" stroke="#d1a85b" stroke-width="5"/>
   </g>
   <path d="M235 750 L218 761 L218 874 Q225 891 247 887Z M565 750 L582 761 L582 874 Q575 891 553 887Z" fill="#b56b2d" stroke="#784827" stroke-width="3"/>
  </g>
 </template>
 <g v-else-if="region==='pack'" :data-flame-part="side==='Right'?'explorerPackRear':'explorerPackBehind'" opacity="0"><use href="#f-explorer-pack"/></g>
 <g v-else-if="region==='shorts'" :data-flame-part="`explorerShorts${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M278 835 Q331 823 385 852 L381 1002 Q317 1023 258 1001 L268 905Z" fill="#66734d"/><path d="M264 969 Q320 988 382 973 L381 1002 Q319 1023 258 1001Z" fill="#94986a" stroke="#4a5b3e" stroke-width="2.5"/><path d="M274 895 L310 899 L307 945 L270 939Z" fill="#75815a" stroke="#475d40" stroke-width="2.5"/>
 </g>
 <g v-else-if="region==='shoe'" :data-flame-part="`explorerShoe${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M268 1094 Q311 1084 357 1098 C383 1125 391 1161 373 1182 Q312 1208 240 1180 C232 1158 247 1114 268 1094Z" fill="url(#f-explorer-green)" stroke="#69753d" stroke-width="3"/>
  <path d="M242 1144 Q282 1126 317 1149 Q341 1165 378 1152 L376 1181 Q311 1205 239 1180Z" fill="url(#f-explorer-gold)" stroke="#ba8e32" stroke-width="3"/><path d="M238 1176 Q312 1199 378 1177 L375 1190 Q311 1210 240 1191Z" fill="#75613a"/>
  <path d="M280 1109 L333 1117 M275 1122 L330 1130 M271 1135 L326 1143" stroke="#d7c88a" stroke-width="5" stroke-linecap="round"/><path d="M250 1158 Q268 1145 286 1149" fill="none" stroke="#fff0a1" stroke-width="5" stroke-linecap="round"/>
 </g>
 <g v-else-if="region==='torso'" data-flame-part="explorerTorso" opacity="0">
  <path d="M342 549 Q400 568 458 549 C499 553 525 582 532 630 L545 872 Q490 892 463 875 L448 672 L352 672 L337 875 Q310 892 255 872 L268 630 C275 582 301 553 342 549Z" fill="url(#f-explorer-green)" stroke="#2e4939" stroke-width="3"/>
  <g data-flame-part="explorerFrontDetails">
   <path d="M340 554 L310 632 L346 651 L326 754 M460 554 L490 632 L454 651 L474 754" fill="#77906a" stroke="#334c39" stroke-width="3" stroke-linejoin="round"/>
   <path d="M295 620 Q312 679 299 762 M505 620 Q488 679 501 762" stroke="#bd8d4e" stroke-width="13" fill="none" stroke-linecap="round"/>
   <rect x="289" y="683" width="20" height="27" rx="4" fill="url(#f-explorer-gold)"/><rect x="491" y="683" width="20" height="27" rx="4" fill="url(#f-explorer-gold)"/>
   <path d="M275 772 L324 785 L318 842 L270 829Z M525 772 L476 785 L482 842 L530 829Z" fill="#5c7852" stroke="#2e4939" stroke-width="2.5"/><path d="M275 780 L323 793 M525 780 L477 793" stroke="#9ba679" stroke-width="3"/>
   <path d="M309 538 Q400 559 491 538 Q500 560 486 581 L400 647 L314 581 Q300 560 309 538Z" fill="#2d5242" stroke="#637c4b" stroke-width="3"/>
   <path d="M317 550 Q400 584 483 550 M329 575 L397 626 L471 575" fill="none" stroke="#a3a264" stroke-opacity=".55" stroke-width="3" stroke-linecap="round"/>
   <g transform="translate(400 608) scale(.4)"><use href="#f-star"/></g>
  </g>
  <g data-flame-part="explorerBackDetails" opacity="0"><path d="M400 589 V856 M285 683 Q400 715 515 683" fill="none" stroke="#829266" stroke-width="3"/></g>
 </g>
 <g v-else data-flame-part="explorerHeadwear" opacity="0">
  <g clip-path="url(#f-head-clip)"><path d="M140 263 Q400 201 660 263 L660 304 Q400 241 140 304Z" fill="#684729" stroke="#c29761" stroke-width="3"/><path d="M142 270 Q400 211 658 270" fill="none" stroke="#e0b77a" stroke-width="3" stroke-opacity=".7"/></g>
  <g data-flame-part="explorerGoggles">
   <path d="M365 243 Q400 223 435 243" fill="none" stroke="#503828" stroke-width="23" stroke-linecap="round"/><path d="M369 239 Q400 224 431 239" fill="none" stroke="url(#f-explorer-gold)" stroke-width="8" stroke-linecap="round"/>
   <g v-for="(x,i) in [306,494]" :key="x" :transform="`translate(${x} 242) rotate(${i?15:-15})`">
    <ellipse cy="9" rx="77" ry="51" fill="#674026" stroke="#362a27" stroke-width="4"/>
    <ellipse rx="76" ry="51" fill="url(#f-explorer-gold)" stroke="#ad7628" stroke-width="3"/>
    <ellipse rx="62" ry="38" fill="url(#f-explorer-lens)" stroke="#ffe08a" stroke-width="3"/>
    <path d="M-46 0 Q-30 -25 -2 -25 M27 23 L47 10" fill="none" stroke="#e6d7ff" stroke-width="8" stroke-linecap="round" opacity=".7"/><path d="M-20 28 L30 -22" fill="none" stroke="#cbb7ed" stroke-width="17" opacity=".16"/>
   </g>
  </g>
  <g data-flame-part="explorerBandBack" opacity="0" transform="translate(400 266)"><rect x="-30" y="-17" width="60" height="34" rx="7" fill="url(#f-explorer-gold)" stroke="#684729" stroke-width="3"/><path d="M-16 -8 H16 V8 H-16Z" fill="#765235"/><path d="M0 -11 V11" stroke="#f5d282" stroke-width="4"/></g>
 </g>
</template>
