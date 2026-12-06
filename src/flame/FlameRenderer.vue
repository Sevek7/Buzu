<script setup lang="ts">
import {ref} from 'vue';
import FlamePerformanceArt from './FlamePerformanceArt.vue';
import FlameCasualArt from './FlameCasualArt.vue';
import FlameSportsArt from './FlameSportsArt.vue';
import FlameChefArt from './FlameChefArt.vue';
import FlameMagicianArt from './FlameMagicianArt.vue';
import FlameDetectiveArt from './FlameDetectiveArt.vue';
import FlameScholarArt from './FlameScholarArt.vue';
import FlameNinjaArt from './FlameNinjaArt.vue';
import FlameWinterArt from './FlameWinterArt.vue';
import FlameExplorerArt from './FlameExplorerArt.vue';
import FlameBusinessArt from './FlameBusinessArt.vue';
import FlameCinemaGlasses from './FlameCinemaGlasses.vue';
import {headOutline,flameHeadGeometry,capeOutline,capeHem,starOutline,torsoOutline,armOutline,handOutline} from './flameDesign';
const flame=flameHeadGeometry();
const svg=ref<SVGSVGElement>();defineExpose({svg});
</script>
<template>
<svg ref="svg" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 800 1280" class="flame-artwork" role="img" aria-label="بوزو الجديد، مخلوق برأس لهب وعيون بنفسجية وكاب بنفسجي بنجمة ذهبية">
 <defs>
  <FlameCasualArt region="defs"/>
  <FlameSportsArt region="defs"/>
  <FlameChefArt region="defs"/>
  <FlameMagicianArt region="defs"/>
  <FlameDetectiveArt region="defs"/>
  <FlameScholarArt region="defs"/>
  <FlameNinjaArt region="defs"/>
  <FlameWinterArt region="defs"/><FlameExplorerArt region="defs"/><FlameBusinessArt region="defs"/>
  <radialGradient id="f-skin" cx="43%" cy="35%" r="75%"><stop data-flame-part="bodySkin0" stop-color="#fff6df"/><stop data-flame-part="bodySkin1" offset=".48" stop-color="#ffecd7"/><stop data-flame-part="bodySkin2" offset=".77" stop-color="#ffe0e9"/><stop data-flame-part="bodySkin3" offset="1" stop-color="#c6a0ee"/></radialGradient>
  <linearGradient id="f-limb" x1="0" x2="1" y2=".2"><stop data-flame-part="bodyLimb0" stop-color="#dba9ef"/><stop data-flame-part="bodyLimb1" offset=".16" stop-color="#ffe4e8"/><stop data-flame-part="bodyLimb2" offset=".42" stop-color="#fff1d5"/><stop data-flame-part="bodyLimb3" offset=".75" stop-color="#ffe6d8"/><stop data-flame-part="bodyLimb4" offset="1" stop-color="#e8b8e9"/></linearGradient>
  <radialGradient data-flame-part="headPaint" id="f-head" cx="54%" cy="62%" r="72%"><stop stop-color="#fff4df"/><stop offset=".42" stop-color="#ffebdf"/><stop offset=".65" stop-color="#ffd5eb"/><stop offset=".84" stop-color="#e9adff"/><stop offset="1" stop-color="#bd78fa"/></radialGradient>
  <radialGradient data-flame-part="heatPaint" id="f-heat" cx="54%" cy="68%" r="70%"><stop stop-color="#ff5c69"/><stop offset=".55" stop-color="#ff777d" stop-opacity=".85"/><stop offset="1" stop-color="#ff94bc" stop-opacity=".08"/></radialGradient>
  <linearGradient data-flame-part="flamePaint" id="f-sweep" x1="0" x2="1" y2=".1"><stop stop-color="#ac66fa"/><stop offset=".4" stop-color="#e7b5ff"/><stop offset=".72" stop-color="#ffd8ff"/><stop offset="1" stop-color="#fff2f9" stop-opacity="0"/></linearGradient>
  <linearGradient id="f-cape" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#d7a1ff"/><stop offset=".24" stop-color="#8e39e7"/><stop offset=".58" stop-color="#6a2ed2"/><stop offset=".84" stop-color="#9b50f3"/><stop offset="1" stop-color="#441483"/></linearGradient>
  <linearGradient id="f-collar" x1=".12" y1="0" x2=".8" y2="1"><stop stop-color="#6321aa"/><stop offset=".30" stop-color="#491184"/><stop offset=".58" stop-color="#7023b8"/><stop offset=".83" stop-color="#471083"/><stop offset="1" stop-color="#5d1b9e"/></linearGradient>
  <linearGradient id="f-collar-fold" x1=".25" y1="0" x2=".6" y2="1"><stop stop-color="#8135ca"/><stop offset=".48" stop-color="#6420ac"/><stop offset="1" stop-color="#3d096e"/></linearGradient>
  <linearGradient id="f-gold" x1=".15" y1="0" x2=".8" y2="1"><stop stop-color="#fff9b1"/><stop offset=".27" stop-color="#ffe968"/><stop offset=".52" stop-color="#ffc83d"/><stop offset=".78" stop-color="#ffae06"/><stop offset="1" stop-color="#ed7900"/></linearGradient>
  <linearGradient id="f-iris" x1="0" y1="0" x2=".1" y2="1"><stop stop-color="#0b0317"/><stop offset=".42" stop-color="#270744"/><stop offset=".72" stop-color="#6a16b7"/><stop offset="1" stop-color="#df60ff"/></linearGradient>
  <radialGradient id="f-eye-light" cx="50%" cy="90%" r="55%"><stop stop-color="#ef9dff"/><stop offset="1" stop-color="#ad32f4" stop-opacity="0"/></radialGradient>
  <radialGradient id="f-blush"><stop stop-color="#ff87bd" stop-opacity=".88"/><stop offset=".65" stop-color="#ff99c6" stop-opacity=".55"/><stop offset="1" stop-color="#ffc6df" stop-opacity="0"/></radialGradient>
  <radialGradient id="f-ground"><stop stop-color="#c361ff" stop-opacity=".48"/><stop offset=".46" stop-color="#a33bda" stop-opacity=".18"/><stop offset="1" stop-color="#751aac" stop-opacity="0"/></radialGradient>
  <linearGradient id="f-tongue" x2="0" y2="1"><stop stop-color="#ff395f"/><stop offset="1" stop-color="#ff98b9"/></linearGradient>
  <linearGradient id="f-heart" x2="0" y2="1"><stop stop-color="#ff9bbd"/><stop offset=".48" stop-color="#ff527f"/><stop offset="1" stop-color="#e91456"/></linearGradient>
  <filter id="f-glow" x="-.25" y="-.25" width="1.5" height="1.5"><feGaussianBlur in="SourceAlpha" stdDeviation="6" result="blur"/><feFlood flood-color="#e98cff" flood-opacity=".55"/><feComposite in2="blur" operator="in"/><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>
  <filter id="f-soft"><feGaussianBlur stdDeviation="3"/></filter>
  <filter id="f-sweep-soft" x="-.15" y="-.15" width="1.3" height="1.3"><feGaussianBlur stdDeviation="7"/></filter>
  <filter id="f-flame-aura" x="-.25" y="-.25" width="1.5" height="1.5"><feGaussianBlur stdDeviation="9"/></filter>
  <linearGradient id="f-flame-height" gradientUnits="userSpaceOnUse" x1="0" y1="70" x2="0" y2="325"><stop stop-color="#fff"/><stop offset=".52" stop-color="#fff" stop-opacity=".65"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>
  <mask id="f-flame-mask" maskUnits="userSpaceOnUse" x="100" y="0" width="600" height="600"><rect x="100" y="0" width="600" height="600" fill="url(#f-flame-height)"/></mask>
  <linearGradient data-flame-part="flameFlowPaint" id="f-flame-flow" gradientUnits="userSpaceOnUse" x1="265" y1="250" x2="365" y2="55"><stop stop-color="#f4b5ff" stop-opacity="0"/><stop offset=".44" stop-color="#fff5ff"/><stop offset="1" stop-color="#ffd8f8" stop-opacity=".2"/></linearGradient>
  <path id="f-head-contour" data-flame-part="headContour" :d="headOutline"/>
  <clipPath id="f-head-clip"><use data-flame-part="headClip" href="#f-head-contour"/></clipPath>
  <clipPath id="f-hand-face-clip" clipPathUnits="userSpaceOnUse"><use data-flame-part="faceHandClip" href="#f-head-contour"/></clipPath>
  <radialGradient id="f-shoulder-fade"><stop offset=".22" stop-color="#000"/><stop offset="1" stop-color="#fff"/></radialGradient>
  <mask id="f-shoulder-join" maskUnits="userSpaceOnUse" x="-400" y="-400" width="800" height="800"><rect x="-400" y="-400" width="800" height="800" fill="#fff"/><circle cx="-12" cy="4" r="55" fill="url(#f-shoulder-fade)"/></mask>
  <clipPath v-for="side in ['Left','Right']" :id="`f-eye-clip-${side}`" :key="side"><path :data-flame-part="`eyeClip${side}`" d="M-68 -86 Q0 -100 68 -86 L68 86 Q0 100 -68 86Z"/></clipPath>
  <clipPath v-for="side in ['Left','Right']" :id="`f-eye-footprint-${side}`" :key="`footprint-${side}`"><ellipse rx="63" ry="68"/></clipPath>
  <clipPath id="f-mouth-clip"><path data-flame-part="mouthClip" d="M-41 -14 Q0 -2 41 -14 C49 45 -43 56 -41 -14Z"/></clipPath>
  <g id="f-star"><path :d="starOutline" fill="url(#f-gold)" stroke="#ed8d05" stroke-width="3" stroke-linejoin="round"/><path d="M0 -53 L0 1 -46 0 -14 -15Z" fill="#fff18d"/><path d="M0 1 L47 0 14 15 0 53Z" fill="#f9a90c"/><path d="M0 -42 L3 -3 37 0 3 4 0 43 -3 4 -36 0 -3 -3Z" fill="#fffce4" opacity=".92"/></g>
  <g id="f-cape-art"><path :d="capeOutline" fill="url(#f-cape)" stroke="#d397ff" stroke-width="3"/><path d="M329 570 C307 674 276 812 211 882 M354 573 C360 723 329 848 344 917 M449 570 C443 702 493 853 535 918 M473 571 C518 704 544 822 605 887" fill="none" stroke="#3c116f" stroke-opacity=".30" stroke-width="13" stroke-linecap="round"/><path d="M320 580 C276 704 246 800 178 868 M470 583 C501 700 563 825 635 873" fill="none" stroke="#d797ff" stroke-opacity=".32" stroke-width="8" stroke-linecap="round"/><path :d="capeHem" fill="url(#f-gold)" stroke="#ffe888" stroke-width="1.5"/></g>
 </defs>
 <g data-flame-part="ground"><ellipse data-flame-part="shadow" cx="400" cy="1205" rx="261" ry="35" fill="url(#f-ground)"/>
 <ellipse cx="400" cy="1204" rx="154" ry="14" fill="none" stroke="#d178fa" stroke-opacity=".26" stroke-width="3"/></g>
 <FlameSportsArt region="ball"/>
 <g data-flame-part="root" data-flame-root="true">
  <g data-flame-part="body">
   <g data-flame-part="capeBack"><use href="#f-cape-art"/></g>
   <FlameMagicianArt region="cape" side="Left"/>
   <FlameNinjaArt region="scarf"/><FlameExplorerArt region="pack" side="Left"/>
   <g data-flame-part="legLeft"><path data-flame-part="legSkinLeft" d="M286 845 C278 910 274 1018 265 1122 Q309 1162 368 1129 L379 870Z" fill="url(#f-limb)" stroke="#f0c8ed" stroke-width="2"/><FlameSportsArt region="shorts" side="Left"/><FlameChefArt region="pants" side="Left"/><FlameMagicianArt region="pants" side="Left"/><FlameDetectiveArt region="pants" side="Left"/><FlameScholarArt region="pants" side="Left"/><FlameNinjaArt region="pants" side="Left"/><FlameWinterArt region="pants" side="Left"/><FlameExplorerArt region="shorts" side="Left"/><FlameBusinessArt region="pants" side="Left"/><g data-flame-part="footLeft"><g data-flame-part="footSkinLeft"><path d="M267 1101 C241 1113 234 1154 249 1175 C263 1195 337 1201 367 1181 C387 1167 381 1130 364 1110 C343 1086 291 1083 267 1101Z" fill="url(#f-limb)" stroke="#ffe7f3" stroke-width="2.5"/><path d="M261 1125 Q276 1101 303 1105" fill="none" stroke="#fff9f1" stroke-width="8" stroke-linecap="round" opacity=".8"/></g><FlameMagicianArt region="boot" side="Left"/><FlameDetectiveArt region="shoe" side="Left"/><FlameNinjaArt region="boot" side="Left"/><FlameWinterArt region="boot" side="Left"/><FlameExplorerArt region="shoe" side="Left"/><FlameBusinessArt region="shoe" side="Left"/></g></g>
   <g data-flame-part="legRight"><path data-flame-part="legSkinRight" d="M421 870 L432 1129 Q491 1162 535 1122 C526 1018 522 910 514 845Z" fill="url(#f-limb)" stroke="#f0c8ed" stroke-width="2"/><FlameSportsArt region="shorts" side="Right"/><FlameChefArt region="pants" side="Right"/><FlameMagicianArt region="pants" side="Right"/><FlameDetectiveArt region="pants" side="Right"/><FlameScholarArt region="pants" side="Right"/><FlameNinjaArt region="pants" side="Right"/><FlameWinterArt region="pants" side="Right"/><FlameExplorerArt region="shorts" side="Right"/><FlameBusinessArt region="pants" side="Right"/><g data-flame-part="footRight"><g data-flame-part="footSkinRight"><path d="M533 1101 C559 1113 566 1154 551 1175 C537 1195 463 1201 433 1181 C413 1167 419 1130 436 1110 C457 1086 509 1083 533 1101Z" fill="url(#f-limb)" stroke="#ffe7f3" stroke-width="2.5"/><path d="M450 1121 Q465 1103 488 1105" fill="none" stroke="#fff9f1" stroke-width="8" stroke-linecap="round" opacity=".65"/></g><FlameMagicianArt region="boot" side="Right"/><FlameDetectiveArt region="shoe" side="Right"/><FlameNinjaArt region="boot" side="Right"/><FlameWinterArt region="boot" side="Right"/><FlameExplorerArt region="shoe" side="Right"/><FlameBusinessArt region="shoe" side="Right"/></g></g>
   <!-- Solid arm silhouettes sit behind the torso. The surface fade above the
        torso blends skin, rather than revealing the background at its edge. -->
   <g v-for="(side,i) in ['Left','Right']" :key="`base-${side}`" :data-flame-part="`armBase${side}`" :transform="`translate(${i?508:292} 604) scale(${i?-1:1} 1)`">
    <path :data-flame-part="`armBaseShape${side}`" :d="armOutline" fill="url(#f-limb)" stroke="#f1c8e9" stroke-width="2" stroke-linejoin="round" paint-order="stroke fill"/>
    <g :data-flame-part="`casualSleeveBase${side}`" opacity="0"><use href="#f-casual-sleeve-art"/></g>
    <g :data-flame-part="`explorerSleeveBase${side}`" opacity="0"><use href="#f-explorer-sleeve"/></g>
    <g :data-flame-part="`sportsSleeveBase${side}`" opacity="0"><use href="#f-sports-sleeve-art"/></g>
    <g :data-flame-part="`chefSleeveBase${side}`" opacity="0"><use href="#f-chef-sleeve-art"/></g>
    <g :data-flame-part="`magicianSleeveBase${side}`" opacity="0"><use href="#f-mage-sleeve"/></g>
    <path :data-flame-part="`detectiveSleeveBase${side}`" opacity="0" fill="url(#f-detective-coat)" stroke="#97623f" stroke-width="3" stroke-linejoin="round" paint-order="stroke fill"/>
    <path :data-flame-part="`scholarSleeveBase${side}`" opacity="0" fill="url(#f-scholar-shirt)" stroke="#bcb2cb" stroke-width="2.5" paint-order="stroke fill"/>
    <path :data-flame-part="`businessSleeveBase${side}`" opacity="0" fill="url(#f-business-suit)" stroke="#303247" stroke-width="3" stroke-linejoin="round" paint-order="stroke fill"/>
    <path :data-flame-part="`ninjaSleeveBase${side}`" opacity="0" fill="url(#f-ninja-cloth)" stroke="#614573" stroke-width="2.5" paint-order="stroke fill"/>
    <path :data-flame-part="`winterSleeveBase${side}`" opacity="0" fill="url(#f-winter-coat)" stroke="#8246a8" stroke-width="5" stroke-linejoin="round" paint-order="stroke fill"/>
   </g>
   <path d="M354 514 Q400 499 446 514 L452 589 L348 589Z" fill="url(#f-skin)"/>
   <path data-flame-part="torsoSkin" :d="torsoOutline" fill="url(#f-skin)" stroke="#f0c9eb" stroke-width="2"/>
   <path data-flame-part="torsoSkinShine" d="M303 627 C292 705 291 784 291 812" fill="none" stroke="#fffaf0" stroke-width="10" stroke-linecap="round" opacity=".5"/>
   <FlameCasualArt region="torso"/>
   <FlameSportsArt region="torso"/>
   <FlameChefArt region="torso"/>
   <FlameMagicianArt region="torso"/>
   <FlameDetectiveArt region="torso"/>
   <FlameScholarArt region="shirt"/>
   <FlameScholarArt region="waist"/>
   <FlameNinjaArt region="torso"/>
   <FlameWinterArt region="torso"/><FlameExplorerArt region="torso"/><FlameBusinessArt region="torso"/>

   <g v-for="(side,i) in ['Left','Right']" :key="side" :data-flame-part="`arm${side}`" :transform="`translate(${i?508:292} 604) scale(${i?-1:1} 1)`">
    <g mask="url(#f-shoulder-join)"><path :data-flame-part="`armShape${side}`" :d="armOutline" fill="url(#f-limb)" stroke="#f1c8e9" stroke-width="2" stroke-linejoin="round" paint-order="stroke fill"/>
    <path :data-flame-part="`armShine${side}`" d="M-35 20 C-53 62 -72 118 -86 173" fill="none" stroke="#fff9ed" stroke-width="7" stroke-linecap="round" opacity=".65"/>
    <g :data-flame-part="`casualSleeve${side}`" opacity="0"><use href="#f-casual-sleeve-art"/></g>
    <g :data-flame-part="`explorerSleeve${side}`" opacity="0"><use href="#f-explorer-sleeve"/></g>
    <g :data-flame-part="`sportsSleeve${side}`" opacity="0"><use href="#f-sports-sleeve-art"/></g>
    <g :data-flame-part="`chefSleeve${side}`" opacity="0"><use href="#f-chef-sleeve-art"/></g>
    <g :data-flame-part="`magicianSleeve${side}`" opacity="0"><use href="#f-mage-sleeve"/></g>
    <path :data-flame-part="`detectiveSleeve${side}`" opacity="0" fill="url(#f-detective-coat)" stroke="#97623f" stroke-width="3" stroke-linejoin="round" paint-order="stroke fill"/>
    <path :data-flame-part="`scholarSleeve${side}`" opacity="0" fill="url(#f-scholar-shirt)" stroke="#bcb2cb" stroke-width="2.5" paint-order="stroke fill"/>
    <path :data-flame-part="`businessSleeve${side}`" opacity="0" fill="url(#f-business-suit)" stroke="#303247" stroke-width="3" stroke-linejoin="round" paint-order="stroke fill"/>
    <path :data-flame-part="`ninjaSleeve${side}`" opacity="0" fill="url(#f-ninja-cloth)" stroke="#614573" stroke-width="2.5" paint-order="stroke fill"/>
    <use :data-flame-part="`ninjaShoulder${side}`" href="#f-ninja-shoulder-art" opacity="0"/>
    <path :data-flame-part="`winterSleeve${side}`" opacity="0" fill="url(#f-winter-coat)" stroke="#8246a8" stroke-width="5" stroke-linejoin="round" paint-order="stroke fill"/>
    <path :data-flame-part="`winterSleeveShine${side}`" opacity="0" fill="none" stroke="#e8c1f5" stroke-width="5" stroke-linecap="round"/>
    </g>
   </g>
   <!-- Draped cape collar: the lower point belongs to the fabric itself. -->
   <g data-flame-part="collar">
    <path id="f-collar-neck" d="M292 542 C333 525 462 526 511 538 C522 548 519 567 506 580 C473 603 437 615 400 617 C361 614 326 599 294 579 C280 569 278 551 292 542Z" fill="#35105f" stroke="#602394" stroke-width="3"/>
    <g data-flame-part="chestMount">
     <path d="M284 548 C313 533 350 537 389 543 C431 546 479 536 520 529 C529 551 519 581 500 605 C475 635 445 660 408 702 Q403 709 398 702 C361 660 331 646 286 613 C276 602 268 590 270 578 C271 564 277 553 284 548Z" fill="url(#f-collar)" stroke="#3c126c" stroke-width="4" stroke-linejoin="round"/>
     <path d="M284 548 C331 560 375 567 418 563 C459 560 491 547 520 529 C506 554 478 574 445 583 C389 583 337 563 284 548Z" fill="#230b48" opacity=".88"/>
     <path d="M284 554 C324 573 366 592 410 602 C454 593 489 567 516 538 C510 569 476 609 424 644 C373 628 327 609 285 586 C277 578 278 564 284 554Z" fill="url(#f-collar-fold)"/>
     <path d="M287 556 C329 578 369 593 410 602 C453 593 492 563 514 541" fill="none" stroke="#381064" stroke-width="4" stroke-linecap="round"/>
     <path d="M294 551 C337 569 378 584 417 585 C456 578 487 558 509 540" fill="none" stroke="#ab63e0" stroke-width="4" stroke-linecap="round" opacity=".33"/>
     <path d="M282 583 C319 607 353 623 380 637 M501 578 C479 609 451 635 433 652" fill="none" stroke="#361062" stroke-width="5" stroke-linecap="round" opacity=".55"/>
     <path d="M377 672 Q392 690 403 702 Q414 690 429 672" fill="none" stroke="#7e36b3" stroke-width="3" stroke-linecap="round" opacity=".55"/>
     <g data-flame-part="chestStar" transform="translate(403 623) scale(.8)">
      <path d="M-3 -61 C2 -66 9 -28 21 -19 C32 -9 48 -9 54 -4 Q59 0 52 5 C34 12 24 19 17 34 L4 65 Q1 75 -4 65 C-12 43 -18 24 -31 17 C-40 12 -57 10 -59 5 Q-62 1 -55 -4 C-39 -12 -24 -17 -17 -31 C-10 -45 -7 -56 -3 -61Z" fill="url(#f-gold)" stroke="#cf820b" stroke-width="2.3" stroke-linejoin="round"/>
      <path d="M-3 -57 C0 -27 6 -9 12 -2 C-10 6 -31 8 -54 5 C-32 -1 -19 -12 -13 -30Z" fill="#ffe974" opacity=".85"/>
      <path d="M12 -2 C29 -1 42 -2 53 -2 C31 9 22 19 16 34 L2 65 C4 40 9 18 12 -2Z" fill="#f4a700" opacity=".7"/>
      <path d="M-54 5 C-27 12 -18 23 -5 63 L1 67 C0 42 0 19 4 6Z" fill="#f58e00" opacity=".6"/>
      <path d="M-3 -50 C0 -29 3 -12 11 -3 C22 -1 36 -1 46 -2 M11 -3 C-6 3 -25 6 -47 5" fill="none" stroke="#fff8ca" stroke-width="2.5" stroke-linecap="round" opacity=".92"/>
     </g>
    </g>
   </g>
   <!-- End draped cape collar. -->
   <FlameNinjaArt region="collar"/>
   <FlameWinterArt region="scarf"/>
   <g v-for="(side,i) in ['Left','Right']" :key="`front-${side}`" :id="`f-front-arm-${side}`" :data-flame-part="`armFront${side}`" :transform="`translate(${i?508:292} 604) scale(${i?-1:1} 1)`">
    <path :data-flame-part="`forearmShape${side}`" fill="url(#f-limb)" stroke="#f1c8e9" stroke-width="2" stroke-linejoin="round" paint-order="stroke fill"/>
    <path :data-flame-part="`forearmShine${side}`" fill="none" stroke="#fff9ed" stroke-width="7" stroke-linecap="round" opacity=".65"/>
    <path :data-flame-part="`detectiveForearm${side}`" opacity="0" fill="url(#f-detective-coat)" stroke="#97623f" stroke-width="3" stroke-linejoin="round" paint-order="stroke fill"/>
    <path :data-flame-part="`scholarForearm${side}`" opacity="0" fill="url(#f-scholar-shirt)" stroke="#bcb2cb" stroke-width="2.5" paint-order="stroke fill"/>
    <path :data-flame-part="`businessForearm${side}`" opacity="0" fill="url(#f-business-suit)" stroke="#303247" stroke-width="3" stroke-linejoin="round" paint-order="stroke fill"/>
    <path :data-flame-part="`ninjaForearm${side}`" opacity="0" fill="url(#f-ninja-cloth)" stroke="#614573" stroke-width="2.5" paint-order="stroke fill"/>
    <path :data-flame-part="`ninjaForearmShine${side}`" opacity="0" fill="none" stroke="#c695dc" stroke-width="3.5" stroke-linecap="round"/>
    <path :data-flame-part="`winterForearm${side}`" opacity="0" fill="url(#f-winter-coat)" stroke="#8246a8" stroke-width="5" stroke-linejoin="round" paint-order="stroke fill"/>
    <path :data-flame-part="`winterForearmShine${side}`" opacity="0" fill="none" stroke="#e8c1f5" stroke-width="5" stroke-linecap="round"/>
    <g :data-flame-part="`hand${side}`" transform="translate(-94 250)">
     <FlameBusinessArt region="cuff" :side="side==='Left'?'Left':'Right'"/>
     <g :data-flame-part="`winterCuff${side}`" opacity="0"><path d="M-30 -32 Q0 -40 30 -32 L29 10 Q0 23 -29 10Z" fill="url(#f-winter-knit)" stroke="#bd88cd" stroke-width="2.5"/><path d="M-21 -28 L-20 11 M-8 -29 L-8 15 M6 -29 L6 15 M20 -28 L20 11" stroke="#fff0f8" stroke-width="4" stroke-opacity=".7" stroke-linecap="round"/></g>
     <g :data-flame-part="`scholarCuff${side}`" opacity="0"><path d="M-27 -28 Q0 -34 27 -28 L26 9 Q0 18 -26 9Z" fill="#f5f1f7" stroke="#b6a9c4" stroke-width="2.5"/><path d="M-26 -15 Q0 -5 26 -15" fill="none" stroke="#d2c8dc" stroke-width="2"/><circle cx="-17" cy="-4" r="3.5" fill="#b79a64"/></g>
     <g :data-flame-part="`ninjaCuff${side}`" opacity="0"><path d="M-27 -30 Q0 -36 27 -30 L26 10 Q0 20 -26 10Z" fill="#392446" stroke="#9970ad" stroke-width="2.5"/><path d="M-26 -18 Q0 -7 26 -18 M-26 -4 Q0 7 26 -4" fill="none" stroke="#bd96ca" stroke-width="2.5" stroke-opacity=".75"/></g>
     <g :data-flame-part="`detectiveCuff${side}`" opacity="0"><path d="M-27 -22 Q0 -28 27 -22 L26 8 Q0 19 -26 8Z" fill="url(#f-detective-lapel)" stroke="#95603f" stroke-width="2.5"/><path d="M-25 0 Q0 10 25 0" fill="none" stroke="#e5b98b" stroke-width="3"/><circle cx="-17" cy="-10" r="3.5" fill="#745035"/></g>
     <g v-if="side==='Right'" data-flame-part="heldSneezeTissue" opacity="0" transform="translate(0 97)"><path d="M-24 -19 Q-4 -25 21 -19 L27 22 Q7 17 -21 27 L-28 2Z" fill="#fff9fc" stroke="#bdc4e4" stroke-width="2"/><path d="M-20 -8 Q0 0 21 -7 M1 -1 L3 19" fill="none" stroke="#ddd3ed" stroke-width="2"/></g>
     <FlameChefArt region="utensil" :side="side==='Left'?'Left':'Right'"/>
     <FlameMagicianArt region="staff" :side="side==='Left'?'Left':'Right'"/>
     <FlameDetectiveArt region="magnifier" :side="side==='Left'?'Left':'Right'"/>
     <FlameBusinessArt region="case" :side="side==='Left'?'Left':'Right'"/>
     <path :data-flame-part="`handShape${side}`" :d="handOutline" fill="url(#f-limb)" stroke="#edbfda" stroke-width="1.5" paint-order="stroke fill"/><path :data-flame-part="`handCrease${side}`" d="M15 24 Q10 33 17 40" fill="none" stroke="#d998b8" stroke-opacity=".42" stroke-width="2" stroke-linecap="round"/><path :data-flame-part="`handShine${side}`" d="M-19 10 Q-27 25 -23 38" fill="none" stroke="#fff9ef" stroke-width="4" stroke-linecap="round" opacity=".5"/>
     <FlameScholarArt region="book" :side="side==='Left'?'Left':'Right'"/>
    </g>
    <g :data-flame-part="`joints${side}`" data-flame-guides="true" opacity="0" pointer-events="none" fill="#ffdf85" stroke="#58275f" stroke-width="2"><path :data-flame-part="`jointLine${side}`" fill="none" stroke="#dc6fa9" stroke-width="2.5"/><circle cx="-12" cy="4" r="6"/><circle :data-flame-part="`elbowJoint${side}`" r="7"/><circle :data-flame-part="`wristJoint${side}`" r="6"/></g>
   </g>
   <g data-flame-part="capeOverlay" opacity="0"><use href="#f-cape-art"/></g>
   <g data-flame-part="collarRear" opacity="0"><use href="#f-collar-neck"/></g>
   <FlameMagicianArt region="cape" side="Right"/><FlameExplorerArt region="pack" side="Right"/>

  </g>
  <g data-flame-part="head">
   <FlameWinterArt region="headBack"/>
   <FlameNinjaArt region="headBack"/>
   <FlameCasualArt region="headBack"/>
   <g data-flame-part="headSurface">
   <use data-flame-part="flameAura" href="#f-head-contour" fill="none" stroke="#efa8ff" stroke-width="17" opacity=".18" filter="url(#f-flame-aura)" mask="url(#f-flame-mask)"/>
   <use data-flame-part="headShape" href="#f-head-contour" fill="url(#f-head)" stroke="#ffe2ff" stroke-width="3" filter="url(#f-glow)"/>
   <g clip-path="url(#f-head-clip)"><use data-flame-part="headRim" href="#f-head-contour" fill="none" stroke="#ffc8ef" stroke-width="17" opacity=".38" filter="url(#f-soft)"/><path data-flame-part="flameSweep" :d="flame.sweep" fill="url(#f-sweep)" filter="url(#f-sweep-soft)"/><path data-flame-part="flameFlow" :d="flame.flow" fill="none" stroke="url(#f-flame-flow)" stroke-width="24" stroke-linecap="round" opacity=".13" filter="url(#f-soft)"/><g mask="url(#f-flame-mask)"><ellipse data-flame-part="flameCurrent0" rx="28" ry="47" fill="#fff4ff" opacity="0" filter="url(#f-flame-aura)"/><ellipse data-flame-part="flameCurrent1" rx="24" ry="40" fill="#ffd5ff" opacity="0" filter="url(#f-flame-aura)"/></g><path data-flame-part="flameHighlight" :d="flame.highlight" fill="none" stroke="#fff2ff" stroke-width="8" stroke-linecap="round" opacity=".5"/><path data-flame-part="flameCurl" :d="flame.curl" fill="none" stroke="#fff3ff" stroke-width="4" stroke-linecap="round" opacity=".6"/><use href="#f-head-contour" fill="url(#f-heat)" data-flame-part="heat" opacity="0"/></g>
   <use data-flame-part="coolTint" href="#f-head-contour" fill="#a3bdf7" opacity="0"/>
   <g clip-path="url(#f-head-clip)"><g data-flame-part="face">
    <ellipse data-flame-part="cheekLeft" cx="243" cy="457" rx="43" ry="30" fill="url(#f-blush)"/>
    <ellipse data-flame-part="cheekRight" cx="557" cy="457" rx="43" ry="30" fill="url(#f-blush)"/>
    <g v-for="(side,i) in ['Left','Right']" :key="side" :data-flame-part="`eye${side}`" :transform="`translate(${i?498:302} 382)`">
     <g :clip-path="`url(#f-eye-footprint-${side})`">
     <g :data-flame-part="`eyeNormal${side}`" :clip-path="`url(#f-eye-clip-${side})`"><ellipse rx="63" ry="68" fill="#13081e"/><ellipse rx="56" ry="61" cy="2" fill="url(#f-iris)"/><ellipse rx="52" ry="55" cy="7" fill="url(#f-eye-light)"/><g :data-flame-part="`pupil${side}`"><ellipse rx="30" ry="39" cy="-5" fill="#10051d"/><ellipse cx="-20" cy="-32" rx="16" ry="18" fill="#fff"/><circle cx="26" cy="27" r="5" fill="#fff5ff"/><ellipse cx="-13" cy="47" rx="19" ry="8" fill="#e697ff" opacity=".43"/></g></g>

     <g :data-flame-part="`eyeHeart${side}`" :clip-path="`url(#f-eye-clip-${side})`" opacity="0"><g transform="translate(0 -21) scale(.77)"><path d="M0 35 C-70 -3 -45 -46 -13 -24 Q0 -15 0 -8 Q19 -44 43 -26 C75 2 22 33 0 45Z" fill="url(#f-heart)" stroke="#ffb5da" stroke-width="2"/><ellipse cx="-25" cy="-13" rx="10" ry="5" transform="rotate(-28 -25 -13)" fill="#fff5fa" opacity=".85"/></g></g>
     <g :clip-path="`url(#f-eye-clip-${side})`"><g :data-flame-part="`eyeSpiral${side}`" opacity="0"><path d="M0 0 C-5 -10 -18 -4 -14 7 C-7 25 22 18 22 -3 C22 -35 -24 -37 -34 -12 C-50 27 -6 57 28 34 C70 4 34 -63 -11 -52" fill="none" stroke="#fff0c8" stroke-width="5.5" stroke-linecap="round"/></g><g :data-flame-part="`eyeStar${side}`" opacity="0"><use href="#f-star" transform="scale(.6)"/></g></g>
     <path :data-flame-part="`eyeClosed${side}`" d="M-52 5 Q0 -51 52 5" fill="none" stroke="#22102b" stroke-width="17" stroke-linecap="round" opacity="0"/>
     </g>
     <path :data-flame-part="`brow${side}`" d="M-36 -99 Q0 -112 36 -100" fill="none" stroke="#9a60b4" stroke-width="6" stroke-linecap="round" opacity=".48"/>
     <g :data-flame-part="`tear${side}`" opacity="0"><path d="M0 -16 C-5 -7 -12 3 -12 11 C-12 27 13 27 13 11 C13 3 5 -7 0 -16Z" fill="#8cddff" stroke="#d6f9ff" stroke-width="2"/><ellipse cx="-4" cy="8" rx="3.5" ry="6" fill="#fff"/></g>
    </g>
    <g data-flame-part="mouth" transform="translate(400 478)"><g data-flame-part="mouthOpen"><path data-flame-part="mouthShape" d="M-41 -14 Q0 -2 41 -14 C49 45 -43 56 -41 -14Z" fill="#291022" stroke="#8c3e55" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"/><g clip-path="url(#f-mouth-clip)"><path data-flame-part="grinTeeth" d="M-80 13 Q-62 20 -42 20 M42 20 Q62 20 80 13" fill="none" stroke="#c1aec8" stroke-width="3" stroke-linecap="round" opacity="0"/><ellipse data-flame-part="tongue" cx="0" cy="28" rx="31" ry="24" fill="url(#f-tongue)"/></g></g><path data-flame-part="mouthClosed" d="M-30 0 Q0 28 30 0" fill="none" stroke="#4d2035" stroke-width="6" stroke-linecap="round" opacity="0"/></g>
   </g>
   </g>
   </g>
  </g>
  <g data-flame-part="headAccessories"><FlameCasualArt region="headFront"/><FlameChefArt region="hat"/><FlameMagicianArt region="hat"/><FlameDetectiveArt region="hat"/><FlameScholarArt region="glasses"/><FlameNinjaArt region="headFront"/><FlameWinterArt region="hat"/><FlameExplorerArt region="head"/><FlameCinemaGlasses/></g>
  <!-- Paint only the head-overlap portion of the same connected forearms above
       the face. Their source remains under the rear cape and behind the head. -->
  <g data-flame-part="faceHandOverlay" clip-path="url(#f-hand-face-clip)" pointer-events="none" opacity="0">
   <g data-flame-part="faceHandBody"><use href="#f-front-arm-Left"/><use href="#f-front-arm-Right"/></g>
  </g>
  <!-- Foreground effects stay outside head/garment clips. Head-local motifs
       share the exact head transform, while body particles keep root space. -->
  <g data-flame-part="wish" opacity="0" filter="url(#f-glow)" pointer-events="none"><use href="#f-star"/><circle r="80" fill="none" stroke="#ffc83d" stroke-width="3" opacity=".35"/></g>
  <FlamePerformanceArt region="body"/>
  <g data-flame-part="headEffects" pointer-events="none">
   <FlamePerformanceArt region="head"/>
   <g data-flame-part="motifs" fill="none" stroke-linecap="round">
    <g data-flame-part="questions" opacity="0"><text x="632" y="228" fill="#e2b1ff" stroke="#43145e" stroke-width="1" font-size="83" font-weight="700" font-family="Trebuchet MS, sans-serif">?</text></g>
    <g data-flame-part="sleep" opacity="0" fill="#ddbbfa" font-family="Trebuchet MS, sans-serif" font-weight="700" font-size="47"><text data-flame-part="sleepZ0" opacity="0">Z</text><text data-flame-part="sleepZ1" opacity="0">Z</text><text data-flame-part="sleepZ2" opacity="0">Z</text></g>
    <g data-flame-part="hearts" opacity="0" fill="#ff79bb" stroke="#ffc3e3" stroke-width="2"><path d="M166 232 C111 200 125 164 150 179 Q165 185 166 199 Q185 164 207 186 C230 210 186 234 166 245Z"/><path d="M632 160 C593 136 602 111 622 120 Q632 124 633 134 Q646 110 662 126 C679 143 647 162 633 170Z"/></g>
    <g data-flame-part="excitement" opacity="0" fill="#ffc83d" stroke="#fff0aa" stroke-width="2"><path d="M622 285 L654 252 665 270Z M642 312 L690 304 688 320Z M600 257 L608 214 626 220Z"/></g>
    <g data-flame-part="thought" opacity="0" fill="#e7d6ff"><circle cx="605" cy="237" r="7"/><circle cx="637" cy="228" r="9"/><circle cx="675" cy="220" r="11"/></g>
    <g data-flame-part="sweat" opacity="0"><path d="M618 213 C581 255 589 276 611 279 C644 281 642 255 618 213Z" fill="#82deff" stroke="#dbfaff" stroke-width="3"/></g>
    <g data-flame-part="anger" opacity="0" stroke="#ff4586" stroke-width="6.5" transform="translate(640 240) rotate(-8) scale(1.1)"><path d="M-21 -24 C-9 -14 9 -14 21 -24 M24 -21 C14 -9 14 9 24 21 M21 24 C9 14 -9 14 -21 24 M-24 21 C-14 9 -14 -9 -24 -21"/></g>
    <g data-flame-part="steam" opacity="0" stroke="#fff0f2" stroke-width="5" stroke-linejoin="round">
     <g data-flame-part="steam0" opacity="0"><path d="M0 0 C-12 -12 12 -26 0 -42"/></g>
     <g data-flame-part="steam1" opacity="0"><path d="M0 0 C-12 -12 12 -26 0 -42"/></g>
     <g data-flame-part="steam2" opacity="0"><path d="M0 0 C-12 -12 12 -26 0 -42"/></g>
     <g data-flame-part="steam3" opacity="0"><path d="M0 0 C-12 -12 12 -26 0 -42"/></g>
    </g>
   </g>
  </g>
 </g>
</svg>
</template>
<style scoped>.flame-artwork{display:block;width:100%;height:100%;overflow:visible;user-select:none;-webkit-user-select:none}</style>
