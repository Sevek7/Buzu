<script setup lang="ts">
defineProps<{region:'defs'|'cape'|'torso'|'pants'|'boot'|'hat'|'staff';side?:'Left'|'Right'}>();
</script>

<template>
 <template v-if="region==='defs'">
  <linearGradient id="f-mage-violet" x2=".88" y2="1">
   <stop stop-color="#a667ef"/><stop offset=".32" stop-color="#793bd3"/><stop offset=".74" stop-color="#542293"/><stop offset="1" stop-color="#321359"/>
  </linearGradient>
  <linearGradient id="f-mage-cape" x1=".05" y1="0" x2=".85" y2=".9">
   <stop stop-color="#b06cf0"/><stop offset=".3" stop-color="#7431c5"/><stop offset=".66" stop-color="#50218d"/><stop offset="1" stop-color="#311650"/>
  </linearGradient>
  <linearGradient id="f-mage-brim" x2=".25" y2="1">
   <stop stop-color="#572498"/><stop offset=".47" stop-color="#331452"/><stop offset="1" stop-color="#7738b1"/>
  </linearGradient>
  <linearGradient id="f-mage-hat-brim" x1=".18" y1="0" x2=".61" y2="1">
   <stop stop-color="#a96bef"/><stop offset=".43" stop-color="#7536bc"/><stop offset="1" stop-color="#472075"/>
  </linearGradient>
  <linearGradient id="f-mage-gold" x2=".9" y2="1">
   <stop stop-color="#fff1a2"/><stop offset=".34" stop-color="#ffce56"/><stop offset=".71" stop-color="#ec9b26"/><stop offset="1" stop-color="#af561c"/>
  </linearGradient>
  <linearGradient id="f-mage-wood" x2="1" y2=".13">
   <stop stop-color="#8f421d"/><stop offset=".34" stop-color="#f6b353"/><stop offset=".61" stop-color="#cb7c35"/><stop offset="1" stop-color="#783921"/>
  </linearGradient>
  <radialGradient id="f-mage-orb">
   <stop stop-color="#fffdf3"/><stop offset=".37" stop-color="#fff3bb"/><stop offset=".73" stop-color="#ffce63"/><stop offset="1" stop-color="#f89825"/>
  </radialGradient>
  <radialGradient id="f-mage-halo">
   <stop stop-color="#ffb649" stop-opacity=".66"/><stop offset=".56" stop-color="#ff9930" stop-opacity=".23"/><stop offset="1" stop-color="#f67821" stop-opacity="0"/>
  </radialGradient>
  <path id="f-mage-spark" d="M0 -17 Q3 -4 15 0 Q3 4 0 17 Q-3 4 -15 0 Q-3 -4 0 -17Z"/>
  <clipPath id="f-mage-head-cut"><path d="M-500 246 H1300 V850 H-500Z" data-flame-part="magicianHeadCut"/></clipPath>
  <g id="f-mage-sleeve">
   <path d="M-31 -18 C-44 8 -44 61 -37 100 Q0 116 37 100 C44 59 42 9 31 -18 Q0 -30 -31 -18Z" fill="url(#f-mage-violet)"/>
   <path d="M-38 85 Q0 99 38 85 L37 101 Q0 116 -37 101Z" fill="#4a1d79" stroke="#a05ed9" stroke-width="2"/>
   <path d="M-37 98 Q0 113 37 98" fill="none" stroke="#efb74d" stroke-width="3"/>
   <path d="M-27 14 Q-33 42 -28 64" fill="none" stroke="#cb95f6" stroke-opacity=".46" stroke-width="4" stroke-linecap="round"/>
  </g>
  <g id="f-mage-cape-art">
   <path d="M302 554 C251 574 218 622 165 617 Q123 612 96 639 C139 655 153 696 194 701 C149 716 130 745 112 772 Q154 761 185 801 C217 847 182 896 153 920 C198 948 230 981 283 961 C329 945 356 962 390 980 C432 1001 466 963 507 971 C553 987 607 974 649 925 C613 886 600 842 605 797 C611 716 561 615 487 565 Q396 543 302 554Z" fill="url(#f-mage-cape)" stroke="#a865d9" stroke-width="3" stroke-linejoin="round"/>
   <path d="M109 638 C160 630 164 664 222 664 Q265 663 311 623 M135 764 C185 753 211 805 237 812 C294 833 308 745 340 659 M224 944 C277 916 303 906 337 826 M441 681 C461 773 519 899 576 943" fill="none" stroke="#c884fb" stroke-opacity=".32" stroke-width="9" stroke-linecap="round"/>
   <path d="M156 920 C198 948 230 981 283 961 C329 945 356 962 390 980 C432 1001 466 963 507 971 C553 987 607 974 649 925 M98 639 C139 655 153 696 194 701 M112 772 Q154 761 185 801" fill="none" stroke="url(#f-mage-gold)" stroke-width="10" stroke-linecap="round"/>
  </g>
  <g id="f-mage-staff-art">
   <path d="M-7 344 C-9 236 -3 91 -5 23 C-6 -48 -16 -164 -12 -219 Q-7 -230 2 -226 C11 -158 11 -49 11 23 C11 104 7 234 10 340 Q7 352 -7 344Z" fill="url(#f-mage-wood)" stroke="#8b471f" stroke-width="2.5"/>
   <path d="M-5 -192 Q1 -96 2 -47 M0 62 Q-1 181 1 323" fill="none" stroke="#ffd389" stroke-width="3" opacity=".63" stroke-linecap="round"/>
   <path d="M-8 331 Q0 337 9 329 L10 343 Q0 355 -8 344Z" fill="url(#f-mage-gold)"/>
   <g transform="translate(0 -53)">
    <path d="M-13 -131 Q-1 -119 10 -132 L8 -108 Q-1 -97 -12 -108Z" fill="#74419d" stroke="#eebc57" stroke-width="2"/>
    <circle data-flame-part="magicianOrbLight" cy="-209" r="106" fill="url(#f-mage-halo)"/>
    <circle cy="-209" r="49" fill="url(#f-mage-orb)" stroke="#ffd77d" stroke-width="3"/>
    <path d="M0 -247 Q7 -222 27 -211 Q7 -204 0 -177 Q-7 -203 -27 -211 Q-8 -221 0 -247Z" fill="#fff9ea"/>
    <path d="M-32 -228 Q-22 -243 -8 -244" fill="none" stroke="#fff6cf" stroke-width="5" stroke-linecap="round"/>
    <g fill="#ffd780"><use href="#f-mage-spark" transform="translate(44 -266) scale(.66)"/><use href="#f-mage-spark" transform="translate(-49 -162) scale(.4)"/></g>
    <path d="M-10 -126 C-15 -155 -54 -176 -47 -211 Q-40 -177 -16 -175 Q-6 -166 0 -152 Q6 -166 16 -175 Q40 -177 47 -211 C54 -176 15 -155 10 -126Z" fill="url(#f-mage-gold)" stroke="#cc7826" stroke-width="2"/>
   </g>
  </g>
 </template>

 <g v-else-if="region==='cape'" :data-flame-part="side==='Left'?'magicianCapeBehind':'magicianCapeRear'" opacity="0">
  <use href="#f-mage-cape-art" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined"/>
  <g v-if="side==='Right'" fill="#ffd976" opacity=".88">
   <path d="M400 679 C369 677 349 698 350 724 C351 756 385 775 416 757 C387 758 374 737 379 715 C382 700 390 689 400 679Z"/>
   <use href="#f-mage-spark" transform="translate(428 694) scale(.76)"/>
   <use href="#f-mage-spark" transform="translate(325 813) scale(.42)"/>
   <use href="#f-mage-spark" transform="translate(471 824) scale(.52)"/>
  </g>
 </g>
 <g v-else-if="region==='pants'" :data-flame-part="`magicianPants${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M275 837 Q328 829 384 857 L381 1124 Q328 1151 252 1116 C259 1020 262 923 275 837Z" fill="url(#f-mage-violet)" stroke="#7443ae" stroke-width="3"/>
  <path d="M265 1078 Q315 1100 378 1082 L378 1102 Q318 1121 262 1098Z" fill="#4d237a"/>
  <path d="M264 1096 Q316 1119 379 1100" fill="none" stroke="#e4a644" stroke-width="3"/>
  <path d="M284 917 Q269 1002 271 1058" fill="none" stroke="#ba80ec" stroke-opacity=".43" stroke-width="4" stroke-linecap="round"/>
  <g fill="#f4bd55"><use href="#f-mage-spark" transform="translate(326 1001) scale(.75)"/><circle cx="347" cy="952" r="4"/><circle cx="303" cy="1046" r="3"/></g>
 </g>
 <g v-else-if="region==='boot'" :data-flame-part="`magicianBoot${side}`" opacity="0" :transform="side==='Right'?'translate(800 0) scale(-1 1)':undefined">
  <path d="M269 1096 C244 1106 232 1149 242 1175 C250 1199 346 1201 370 1183 C391 1165 382 1126 363 1108 C340 1086 294 1086 269 1096Z" fill="url(#f-mage-violet)" stroke="#ad75dc" stroke-width="3"/>
  <path d="M242 1170 Q303 1190 375 1172 L370 1183 C346 1202 254 1201 242 1181Z" fill="#3a2059" stroke="#c6a0e3" stroke-width="2"/>
  <path d="M259 1134 Q275 1112 304 1115" fill="none" stroke="#d79ef5" stroke-width="5" stroke-linecap="round" opacity=".55"/>
 </g>
 <g v-else-if="region==='torso'" data-flame-part="magicianTorso" opacity="0">
  <path d="M343 547 Q400 570 457 547 C496 554 520 580 529 627 C537 682 535 777 550 861 Q552 887 533 910 C489 925 447 914 400 882 C353 914 311 925 267 910 Q248 887 250 861 C265 777 263 682 271 627 C280 580 304 554 343 547Z" fill="url(#f-mage-violet)" stroke="#7940b0" stroke-width="3"/>
  <path d="M269 905 Q328 927 400 882 Q472 927 531 905" fill="none" stroke="#d995ef" stroke-opacity=".6" stroke-width="3"/>
  <g data-flame-part="magicianFrontDetails">
   <path d="M358 585 Q390 631 400 689 Q410 631 442 585 L420 719 L400 746 L380 719Z" fill="#3f196d"/>
   <path d="M400 729 V877" fill="none" stroke="#492070" stroke-width="4"/>
   <path d="M287 748 Q303 815 290 884 M513 748 Q497 815 510 884" fill="none" stroke="#b57aeb" stroke-opacity=".44" stroke-width="4"/>
   <path d="M270 581 C296 536 345 535 399 580 C443 540 492 538 530 571 Q525 614 472 645 Q430 656 400 627 C360 660 306 650 270 610 Q266 597 270 581Z" fill="url(#f-mage-brim)" stroke="#7a3db0" stroke-width="4" stroke-linejoin="round"/>
   <path d="M275 591 Q331 625 389 610 M411 609 Q466 621 522 583" fill="none" stroke="#bc77f1" stroke-opacity=".49" stroke-width="5" stroke-linecap="round"/>
   <path d="M271 607 Q327 669 400 628 Q466 669 527 600" fill="none" stroke="url(#f-mage-gold)" stroke-width="4.5" stroke-linecap="round"/>
   <path d="M418 634 Q452 662 464 723 L447 715 L436 737 Q430 694 407 648Z" fill="#bd762e" stroke="#74344b" stroke-width="2"/>
   <path d="M421 645 Q446 677 448 711 M428 647 Q453 673 458 709" fill="none" stroke="#ffe08b" stroke-width="3" stroke-linecap="round"/>
   <path d="M400 592 Q407 614 426 624 Q408 633 400 657 Q393 634 374 624 Q393 614 400 592Z" fill="url(#f-mage-gold)" stroke="#c78a30" stroke-width="2.5"/>
   <path d="M400 601 L401 623 L416 624 L401 627 L400 646 L397 627 L382 624 L397 622Z" fill="#fff0ac"/>
   <g fill="#ffd276"><use href="#f-mage-spark" transform="translate(330 785) scale(.66)"/><circle cx="343" cy="754" r="3"/><use href="#f-mage-spark" transform="translate(473 844) scale(.5)"/></g>
  </g>
 </g>
 <g v-else-if="region==='hat'" data-flame-part="magicianHat" opacity="0">
  <g data-flame-part="magicianHatTilt" transform="rotate(-7 400 226)">
   <g>
    <path d="M222 215 C237 179 234 136 218 110 C200 92 195 131 168 140 C149 146 129 139 124 128 C122 123 128 122 135 122 C156 120 161 100 172 77 C195 27 235 9 284 12 C393 18 498 82 579 203 C472 233 331 239 222 215Z" fill="url(#f-mage-violet)" stroke="#ac70d9" stroke-width="3" stroke-linejoin="round"/>
    <path d="M129 124 C143 131 160 134 176 136 C157 148 136 142 125 131 Q121 126 129 124Z" fill="url(#f-mage-gold)"/>
    <path d="M219 110 C244 125 260 146 269 167 C247 152 239 124 219 110Z" fill="#432067" opacity=".57"/>
    <path d="M174 83 C194 38 231 17 281 18 C358 21 444 59 502 116" fill="none" stroke="#dca6ff" stroke-opacity=".45" stroke-width="4" stroke-linecap="round"/>
    <path d="M234 174 C327 139 437 123 534 145 C550 163 564 183 577 203 C479 180 334 190 222 215 Q231 194 234 174Z" fill="url(#f-mage-gold)" stroke="#ce8d38" stroke-width="2"/>
    <path d="M237 179 C329 145 435 130 536 151" fill="none" stroke="#ffec9e" stroke-width="2.5" opacity=".73" stroke-linecap="round"/>
    <g fill="#fbc95b"><use href="#f-mage-spark" transform="translate(348 83) scale(.72)"/><circle cx="284" cy="107" r="5"/><circle cx="426" cy="104" r="3.5"/></g>
   </g>
   <path d="M142 228 C173 200 267 185 384 183 C506 181 617 194 657 218 C684 234 637 255 549 263 C443 273 289 275 197 262 C155 256 124 245 142 228Z" fill="url(#f-mage-brim)" stroke="#9e60d1" stroke-width="3"/>
   <path d="M142 228 C173 200 267 185 384 183 C506 181 617 194 657 218 C676 230 645 246 576 254 C480 266 308 267 214 253 C171 246 150 237 142 228Z" fill="url(#f-mage-hat-brim)"/>
   <path d="M147 230 C171 242 215 252 274 257 C365 266 494 263 567 255 C616 250 648 241 658 232" fill="none" stroke="#cc8eec" stroke-width="2.8" opacity=".64" stroke-linecap="round"/>
   <path d="M155 224 C186 205 245 194 313 190 M539 194 C582 199 618 207 642 217" fill="none" stroke="#dda6fd" stroke-width="3" opacity=".39" stroke-linecap="round"/>
   <g data-flame-part="magicianHatBadge" transform="translate(438 164) scale(.82)">
    <path d="M0 -28 L24 0 L0 23 L-24 0Z" fill="url(#f-mage-gold)" stroke="#ce8b37" stroke-width="2.5"/>
    <path d="M0 -23 L14 0 L0 17 L-14 0Z" fill="#e68c2e" stroke="#fff0a6" stroke-width="2"/>
    <path d="M0 -19 L5 -4 L14 0 L5 4 L0 16 L-4 4 L-14 0 L-4 -4Z" fill="#fff1aa"/>
   </g>
  </g>
 </g>
 <g v-else :data-flame-part="`magicianStaff${side}`" opacity="0">
  <use href="#f-mage-staff-art"/>
 </g>
</template>
