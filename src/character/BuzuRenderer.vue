<template>
  <svg ref="svg" class="buzu-art" viewBox="0 0 640 700" role="img" aria-labelledby="buzu-title buzu-desc" xmlns="http://www.w3.org/2000/svg">
    <title id="buzu-title">Buzu, a little lavender fantasy companion</title>
    <desc id="buzu-desc">Cream colored, with huge violet eyes, curled lilac ears, tiny translucent wings, and a plush curled tail.</desc>
    <defs>
      <radialGradient id="cream" cx="40%" cy="30%" r="75%"><stop stop-color="#fffdf8"/><stop offset=".55" stop-color="#fff5f4"/><stop offset=".85" stop-color="#eedce8"/><stop offset="1" stop-color="#cdb1d0"/></radialGradient>
      <radialGradient id="body-cream" cx="39%" cy="27%" r="79%"><stop stop-color="#fffefa"/><stop offset=".48" stop-color="#fff6f2"/><stop offset=".8" stop-color="#f2e2ea"/><stop offset="1" stop-color="#d9bfd6"/></radialGradient>
      <radialGradient id="limb-cream" gradientUnits="userSpaceOnUse" cx="344" cy="465" r="200"><stop stop-color="#fffefa"/><stop offset=".48" stop-color="#fff6f2"/><stop offset=".8" stop-color="#f2e2ea"/><stop offset="1" stop-color="#d9bfd6"/></radialGradient>
      <radialGradient v-for="side in earSides" :key="`paw-paint-${side}`" :id="`paw-cream-${side}`" :data-part="`armPaint${side}`" gradientUnits="userSpaceOnUse" cx="-7" cy="-11" r="160"><stop stop-color="#fffefa"/><stop offset=".132" stop-color="#fff8f4"/><stop offset=".228" stop-color="#f1e0e9"/><stop offset=".3" stop-color="#e2c7db"/><stop offset=".36" stop-color="#fff6f2"/><stop offset="1" stop-color="#fff6f2"/></radialGradient>
      <radialGradient id="paw-pads" cx="36%" cy="25%" r="82%"><stop stop-color="#fbd5e2"/><stop offset=".6" stop-color="#f0b7cf"/><stop offset="1" stop-color="#d99abd"/></radialGradient>
      <radialGradient id="soft-paw-cream" data-part="softPawPaint" cx="33%" cy="25%" r="84%"><stop stop-color="#fffefa"/><stop offset=".46" stop-color="#fff7f1"/><stop offset=".78" stop-color="#f6e7eb"/><stop offset="1" stop-color="#e5ccde"/></radialGradient>
      <radialGradient id="soft-paw-pads" data-part="softPadPaint" cx="35%" cy="24%" r="85%"><stop stop-color="#ffe4ec"/><stop offset=".5" stop-color="#f8cbdd"/><stop offset="1" stop-color="#eeb3cd"/></radialGradient>
      <radialGradient id="glove-cream" data-part="glovePaint" cx="35%" cy="25%" r="80%"><stop stop-color="#fffefc"/><stop offset=".55" stop-color="#fffdfa"/><stop offset=".82" stop-color="#eee7f0"/><stop offset="1" stop-color="#cfc1d8"/></radialGradient>
      <radialGradient id="limb-contact"><stop stop-color="#ba95ba" stop-opacity=".22"/><stop offset=".55" stop-color="#cba9c8" stop-opacity=".1"/><stop offset="1" stop-color="#d9bfd6" stop-opacity="0"/></radialGradient>
      <radialGradient id="face" cx="45%" cy="35%" r="70%"><stop stop-color="#fffdf9"/><stop offset=".62" stop-color="#fff6f6"/><stop offset=".88" stop-color="#f1dfe9"/><stop offset="1" stop-color="#d7bad7"/></radialGradient>
      <radialGradient id="emotion-heat" cx="50%" cy="45%" r="68%"><stop stop-color="#ffb39e" stop-opacity=".68"/><stop offset=".62" stop-color="#f77a86" stop-opacity=".83"/><stop offset="1" stop-color="#d45578" stop-opacity=".68"/></radialGradient>
      <linearGradient id="emotion-cool" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#899edb" stop-opacity=".86"/><stop offset=".5" stop-color="#b5d7ee" stop-opacity=".48"/><stop offset="1" stop-color="#d6e8f1" stop-opacity="0"/></linearGradient>
      <radialGradient id="muzzle" cx="50%" cy="42%" r="60%"><stop stop-color="#fffdfa" stop-opacity=".9"/><stop offset="1" stop-color="#fff8f8" stop-opacity="0"/></radialGradient>
      <linearGradient id="lilac" x1=".2" y1="0" x2=".75" y2="1"><stop stop-color="#e7c7f4"/><stop offset=".26" stop-color="#d5aaeb"/><stop offset=".62" stop-color="#bb8ad3"/><stop offset="1" stop-color="#9462ad"/></linearGradient>
      <linearGradient id="ear-rim" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="#efd5fb"/><stop offset=".37" stop-color="#c99be0"/><stop offset=".78" stop-color="#b17dc7"/><stop offset="1" stop-color="#9460a9"/></linearGradient>
      <radialGradient id="ear-soft" gradientUnits="userSpaceOnUse" cx="159" cy="126" r="196"><stop stop-color="#ecd2f8"/><stop offset=".38" stop-color="#d8b4ea"/><stop offset=".76" stop-color="#bf94d4"/><stop offset="1" stop-color="#ac7dc2"/></radialGradient>
      <linearGradient id="ear-soft-light" gradientUnits="userSpaceOnUse" x1="150" y1="109" x2="221" y2="246"><stop stop-color="#fff2ff" stop-opacity=".45"/><stop offset="1" stop-color="#efd8fb" stop-opacity="0"/></linearGradient>
      <linearGradient id="pink" x1="0" y1=".2" x2="1" y2=".7"><stop stop-color="#ca86bb"/><stop offset=".32" stop-color="#edacd4"/><stop offset=".7" stop-color="#ffc6df"/><stop offset="1" stop-color="#f5badb"/></linearGradient>
      <radialGradient id="tail-shine" cx="28%" cy="18%" r="85%"><stop stop-color="#f2d7fc" stop-opacity=".7"/><stop offset=".4" stop-color="#d6aeeb" stop-opacity=".18"/><stop offset="1" stop-color="#8c54a6" stop-opacity=".25"/></radialGradient>
      <linearGradient id="wing" x1=".2" y1="0" x2=".7" y2="1"><stop stop-color="#f6e5ff" stop-opacity=".9"/><stop offset=".43" stop-color="#dcbef6" stop-opacity=".82"/><stop offset=".7" stop-color="#e6edff" stop-opacity=".9"/><stop offset="1" stop-color="#c9afea" stop-opacity=".7"/></linearGradient>
      <linearGradient id="wing-light" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#fff" stop-opacity=".9"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>
      <linearGradient id="iris" x1=".45" y1="0" x2=".55" y2="1"><stop stop-color="#30143d"/><stop offset=".33" stop-color="#64317d"/><stop offset=".66" stop-color="#9b55c6"/><stop offset=".88" stop-color="#cc83ed"/><stop offset="1" stop-color="#e9b5ff"/></linearGradient>
      <radialGradient id="iris-glow" cx="50%" cy="90%" r="70%"><stop stop-color="#f4c6ff" stop-opacity=".95"/><stop offset=".45" stop-color="#d892f8" stop-opacity=".45"/><stop offset="1" stop-color="#ad64d0" stop-opacity="0"/></radialGradient>
      <linearGradient id="eye-white" x1="0" y1="0" x2=".6" y2="1"><stop stop-color="#fffaff"/><stop offset=".55" stop-color="#fffaff"/><stop offset="1" stop-color="#e5c9ed"/></linearGradient>
      <linearGradient id="mouth" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#81304d"/><stop offset=".6" stop-color="#c34c78"/><stop offset="1" stop-color="#f68ab4"/></linearGradient>
      <linearGradient id="nose" x1="0" y1="0" x2=".3" y2="1"><stop stop-color="#ffb1d2"/><stop offset="1" stop-color="#d875a2"/></linearGradient>
      <radialGradient id="blush"><stop stop-color="#ffb7d4" stop-opacity=".9"/><stop offset=".65" stop-color="#ffc3db" stop-opacity=".6"/><stop offset="1" stop-color="#ffd2e3" stop-opacity="0"/></radialGradient>
      <radialGradient id="ground"><stop stop-color="#9c77ac" stop-opacity=".3"/><stop offset=".6" stop-color="#baa1c7" stop-opacity=".13"/><stop offset="1" stop-color="#ccb8d6" stop-opacity="0"/></radialGradient>
      <clipPath id="eye-left-clip"><path data-part="lidLeft" d="M-55 2 C-57-38-33-68 0-68 C33-68 57-38 55 2 C54 40 33 64 0 64 C-33 64-54 40-55 2Z"/></clipPath>
      <clipPath id="eye-right-clip"><path data-part="lidRight" d="M-55 2 C-57-38-33-68 0-68 C33-68 57-38 55 2 C54 40 33 64 0 64 C-33 64-54 40-55 2Z"/></clipPath>
    </defs>
    <ellipse data-part="shadow" cx="331" cy="639" rx="214" ry="20" fill="url(#ground)"/>
    <g data-part="root" data-rig="BuzuRoot">
      <g data-part="tail" data-rig="TailRig">
        <g data-part="tailArtwork" :transform="tailArtworkTransform">
        <path data-part="tailShape" d="M289 544 C254 566 192 541 165 508 C143 481 138 452 148 434 C157 417 180 413 191 426 C205 443 187 458 178 447 C174 443 176 438 179 437 C168 432 159 445 168 457 C182 479 216 460 212 434 C209 402 176 382 143 388 C91 396 62 447 65 496 C68 565 123 614 195 609 C237 608 269 588 289 566Z" fill="url(#lilac)" stroke="#b88ad0" stroke-width="1.5"/>
        <path data-part="tailShine" d="M289 544 C254 566 192 541 165 508 C143 481 138 452 148 434 C157 417 180 413 191 426 C205 443 187 458 178 447 C174 443 176 438 179 437 C168 432 159 445 168 457 C182 479 216 460 212 434 C209 402 176 382 143 388 C91 396 62 447 65 496 C68 565 123 614 195 609 C237 608 269 588 289 566Z" fill="url(#tail-shine)"/>
        </g>
      </g>
      <g data-part="wingLeft" data-rig="WingBackLeft">
        <path d="M296 494 C271 475 218 438 195 455 C173 472 193 506 224 506 C200 516 215 543 240 535 C265 529 282 511 296 494Z" fill="url(#wing)" stroke="#c598e0" stroke-width="2.5"/>
        <path d="M282 493 C254 470 213 452 201 466 C189 482 220 503 247 501 C225 509 222 525 237 526 C255 525 269 507 282 493Z" fill="url(#wing-light)"/>
        <path d="M239 504 Q263 501 289 495" fill="none" stroke="#cbb0e6" stroke-opacity=".4" stroke-width="1.5"/>
      </g>
      <g data-part="wingRight" data-rig="WingBackRight">
        <path d="M404 494 C429 475 482 438 505 455 C527 472 507 506 476 506 C500 516 485 543 460 535 C435 529 418 511 404 494Z" fill="url(#wing)" stroke="#c598e0" stroke-width="2.5"/>
        <path d="M418 493 C446 470 487 452 499 466 C511 482 480 503 453 501 C475 509 478 525 463 526 C445 525 431 507 418 493Z" fill="url(#wing-light)"/>
        <path d="M461 504 Q437 501 411 495" fill="none" stroke="#cbb0e6" stroke-opacity=".4" stroke-width="1.5"/>
      </g>
        <path data-part="legLeft" data-rig="LegLeft" d="M301 580 L301 602 Q314 615 327 602 L327 580Z" fill="url(#body-cream)" stroke="#e5d3df" stroke-width=".8"/>
        <path data-part="legRight" data-rig="LegRight" d="M373 580 L373 602 Q386 615 399 602 L399 580Z" fill="url(#body-cream)" stroke="#e5d3df" stroke-width=".8"/>
      <g data-part="body" data-rig="BodyRig">
        <g data-part="torso" data-rig="TorsoRig">
        <path data-rig="Torso" d="M350 444 C318 444 299 466 291 490 C281 511 265 534 265 559 C265 588 293 605 350 605 C407 605 435 588 435 559 C435 534 419 511 409 490 C401 466 382 444 350 444Z" fill="url(#body-cream)" stroke="#e5d3df" stroke-width=".9"/>
        <ellipse data-rig="Belly" cx="344" cy="535" rx="63" ry="51" fill="url(#muzzle)" opacity=".62"/>
        <ellipse data-part="armContactLeft" cx="312" cy="476" rx="24" ry="18" fill="url(#limb-contact)"/>
        <ellipse data-part="armContactRight" cx="388" cy="476" rx="24" ry="18" fill="url(#limb-contact)"/>
        <ellipse cx="314" cy="592" rx="33" ry="19" fill="url(#limb-contact)"/>
        <ellipse cx="386" cy="592" rx="33" ry="19" fill="url(#limb-contact)"/>
        </g>
      </g>
        <g data-part="footLeft" data-rig="FootLeft"><path :d="footArtwork" fill="url(#body-cream)" stroke="#e5d3df" stroke-width=".9"/><path d="M304 620 Q302 626 306 630 M316 622 Q315 628 319 631" fill="none" stroke="#ddc5d9" stroke-opacity=".65" stroke-width="1" stroke-linecap="round"/></g>
        <g data-part="footRight" data-rig="FootRight"><g :transform="mirrorArtwork"><path :d="footArtwork" fill="url(#body-cream)" stroke="#e5d3df" stroke-width=".9"/><path d="M304 620 Q302 626 306 630 M316 622 Q315 628 319 631" fill="none" stroke="#ddc5d9" stroke-opacity=".65" stroke-width="1" stroke-linecap="round"/></g></g>
      <g data-part="head" data-rig="HeadRig">
        <g v-for="side in earSides" :key="side" :data-part="`ear${side}`" :data-rig="`Ear${side}Base`">
          <g :transform="side === 'Right' ? mirrorArtwork : undefined" data-ear-master="base">
            <path data-ear-path="outer" :d="earArtwork.outer" fill="url(#ear-soft)" stroke="#c6a1d8" stroke-width=".9"/>
            <path data-ear-path="inner" :d="earArtwork.inner" fill="url(#pink)"/>
            <path data-ear-path="rimLight" :d="earArtwork.rimLight" fill="url(#ear-soft-light)"/>
            <path data-ear-path="baseLight" d="M248 285 C217 279 197 255 189 225" fill="none" stroke="#f5ddf7" stroke-opacity=".42" stroke-width="3.2" stroke-linecap="round"/>
            <defs><clipPath :id="`earFoldClip${side}`" clipPathUnits="userSpaceOnUse"><path data-ear-fold-path="clip" :d="earArtwork.outer"/></clipPath></defs>
            <g data-ear-fold-surface opacity="0" :clip-path="`url(#earFoldClip${side})`">
              <path data-ear-fold-path="surface" d="M150 133 C177 117 213 136 245 164 C236 174 217 179 197 169 C181 158 169 149 150 144Z" fill="url(#ear-soft)"/>
              <path data-ear-fold-path="rim" d="M151 144 C176 140 208 160 238 172" fill="none" stroke="#f5ddf7" stroke-opacity=".4" stroke-width="2.5" stroke-linecap="round"/>
            </g>
          </g>
          <!-- Tip and base share one continuous deformation field before reflection. -->
          <g :data-part="`earTip${side}`" :data-rig="`Ear${side}Tip`">
            <g :transform="side === 'Right' ? mirrorArtwork : undefined" data-ear-master="tip">
              <path data-ear-path="tip" :d="earArtwork.tip" fill="url(#ear-soft)"/>
              <path data-ear-path="tipLight" d="M108 148 C119 119 147 108 171 115" fill="none" stroke="#f5e0fc" stroke-opacity=".52" stroke-width="2.8" stroke-linecap="round"/>
            </g>
          </g>
        </g>
        <path data-part="headBase" data-rig="HeadBase" d="M350 215 C269 208 210 249 195 312 C187 339 188 358 175 364 Q185 371 199 369 Q192 390 177 389 Q185 404 204 402 Q201 417 190 417 C213 442 242 446 260 450 C301 472 397 474 442 454 C480 447 505 430 513 414 Q501 416 497 404 Q516 403 525 386 Q511 389 505 376 Q522 372 526 357 Q514 362 506 351 C504 272 442 216 350 215Z" fill="url(#face)" stroke="#e7d2e5" stroke-width="1.1"/>
        <path data-part="faceHeatWash" d="" fill="url(#emotion-heat)" opacity="0" pointer-events="none" aria-hidden="true"/>
        <path data-part="faceCoolWash" d="" fill="url(#emotion-cool)" opacity="0" pointer-events="none" aria-hidden="true"/>
        <path data-part="headHighlight" d="M205 350 C193 364 195 376 181 378 M207 390 Q207 404 194 410 M493 389 Q499 402 509 400" fill="none" stroke="#fffdfb" stroke-opacity=".7" stroke-width="3" stroke-linecap="round"/>
        <ellipse data-part="muzzle" cx="350" cy="408" rx="94" ry="46" fill="url(#muzzle)"/>
        <g data-rig="Blush" data-part="blush"><g data-part="cheekLeft"><ellipse cx="232" cy="407" rx="32" ry="25" fill="url(#blush)"/><path data-part="emoteTear" pointer-events="none" aria-hidden="true" d="M222 390 C222 390 216 397 216 400 C216 408 228 408 228 400 C228 397 222 390 222 390Z" fill="#c1dbea" stroke="#a9cbdc" stroke-width=".8" opacity="0"/></g><g data-part="cheekRight"><ellipse cx="471" cy="407" rx="32" ry="25" fill="url(#blush)"/></g></g>
        <g data-part="eyeLeft" data-rig="EyeLeft" transform="translate(278 348) rotate(-6)">
          <g data-part="eyeSurfaceLeft" clip-path="url(#eye-left-clip)">
            <path data-rig="LeftEyeWhite" d="M-55 2 C-57-38-33-68 0-68 C33-68 57-38 55 2 C54 40 33 64 0 64 C-33 64-54 40-55 2Z" fill="#412141"/>
            <path d="M-46 4 C-48-32-26-61 3-62 C33-62 52-31 50 5 C49 39 29 61 1 61 C-27 61-45 39-46 4Z" fill="url(#eye-white)"/>
            <g data-part="irisLeft" data-rig="LeftIris">
              <ellipse cx="6" cy="4" rx="43" ry="59" fill="url(#iris)" stroke="#79418f" stroke-width="1"/>
              <ellipse cx="6" cy="15" rx="40" ry="45" fill="url(#iris-glow)"/>
              <ellipse data-rig="LeftPupil" cx="7" cy="-7" rx="22" ry="35" fill="#3b174b" opacity=".87"/>
              <path d="M-21 37 Q5 62 31 36 Q14 61-1 54Z" fill="#e8adff" opacity=".45"/>
              <g data-rig="LeftHighlight"><ellipse cx="20" cy="-37" rx="12" ry="13" fill="#fff"/><ellipse cx="-18" cy="24" rx="7" ry="10" fill="#e5b8ff" opacity=".8"/><ellipse cx="17" cy="43" rx="11" ry="7" fill="#f2c7ff" opacity=".55"/><circle cx="-19" cy="-31" r="4" fill="#fff" opacity=".6"/></g>
            </g>
            <EmotionalEyes side="Left"/>
            <path d="M-54-2 C-57-41-31-69-2-68 C28-68 45-42 49-23" fill="none" stroke="#412141" stroke-width="6" stroke-linecap="round"/>
          </g>
          <path data-part="moodLidLeft" pointer-events="none" aria-hidden="true" d="M-55 2 Q0 -12 55 2" fill="none" stroke="#563052" stroke-width="3.2" stroke-linecap="round" opacity="0"/>
          <path data-part="lashLeft" data-rig="LeftEyelid" d="M-49 5 Q0 40 49 5" fill="none" stroke="#563052" stroke-width="5" stroke-linecap="round" opacity="0"/>
        </g>
        <g data-part="eyeRight" data-rig="EyeRight" transform="translate(422 348) rotate(6)">
          <g data-part="eyeSurfaceRight" clip-path="url(#eye-right-clip)">
            <path data-rig="RightEyeWhite" d="M-55 2 C-57-38-33-68 0-68 C33-68 57-38 55 2 C54 40 33 64 0 64 C-33 64-54 40-55 2Z" fill="#412141"/>
            <path d="M-50 5 C-52-31-33-62-3-62 C26-61 48-32 46 4 C45 39 27 61-1 61 C-29 61-49 39-50 5Z" fill="url(#eye-white)"/>
            <g data-part="irisRight" data-rig="RightIris">
              <ellipse cx="-6" cy="4" rx="43" ry="59" fill="url(#iris)" stroke="#79418f" stroke-width="1"/>
              <ellipse cx="-6" cy="15" rx="40" ry="45" fill="url(#iris-glow)"/>
              <ellipse data-rig="RightPupil" cx="-7" cy="-7" rx="22" ry="35" fill="#3b174b" opacity=".87"/>
              <path d="M-33 37 Q-6 62 19 36 Q3 61-12 54Z" fill="#e8adff" opacity=".45"/>
              <g data-rig="RightHighlight"><ellipse cx="6" cy="-37" rx="12" ry="13" fill="#fff"/><ellipse cx="-30" cy="24" rx="7" ry="10" fill="#e5b8ff" opacity=".8"/><ellipse cx="4" cy="43" rx="11" ry="7" fill="#f2c7ff" opacity=".55"/><circle cx="-31" cy="-31" r="4" fill="#fff" opacity=".6"/></g>
            </g>
            <EmotionalEyes side="Right"/>
            <path d="M54-2 C57-41 31-69 2-68 C-28-68-45-42-49-23" fill="none" stroke="#412141" stroke-width="6" stroke-linecap="round"/>
          </g>
          <path data-part="moodLidRight" pointer-events="none" aria-hidden="true" d="M-55 2 Q0 -12 55 2" fill="none" stroke="#563052" stroke-width="3.2" stroke-linecap="round" opacity="0"/>
          <path data-part="lashRight" data-rig="RightEyelid" d="M-49 5 Q0 40 49 5" fill="none" stroke="#563052" stroke-width="5" stroke-linecap="round" opacity="0"/>
        </g>
        <g data-part="brows" data-rig="Eyebrows" fill="#af7ac2"><g data-part="browLeft"><path d="M247 270 C252 257 268 253 277 263 Q262 261 247 270Z"/></g><g data-part="browRight"><path d="M423 263 C433 253 448 257 453 270 Q438 261 423 263Z"/></g></g>
        <g data-part="nose" data-rig="Nose"><path d="M343 386 Q350 382 357 386 Q360 390 351 394 Q347 394 342 390 Q340 388 343 386Z" fill="url(#nose)"/><path d="M345 386 Q350 385 353 386" fill="none" stroke="#ffe8f2" stroke-width="1.6" stroke-linecap="round"/></g>
        <g data-part="mouth" data-rig="Mouth">
          <path data-part="mouthOpen" d="M332 405 Q350 417 368 405 C368 435 359 449 350 450 C340 449 332 434 332 405Z" fill="url(#mouth)" opacity="0"/>
          <path data-part="tongue" d="M337 433 Q350 420 363 433 Q359 448 350 449 Q341 447 337 433Z" fill="#ff9ec4" opacity="0"/>
          <path data-part="smile" d="M333 404 Q341 414 350 405 Q359 414 367 404" fill="none" stroke="#a4567d" stroke-width="2" stroke-linecap="round"/>
        </g>
        <g data-part="forelock" data-rig="ForeheadCurl">
          <path d="M326 225 C308 228 301 241 302 253 C318 245 330 248 334 258 C341 275 321 280 314 277 C332 300 369 288 381 270 C395 251 391 230 370 215 C353 203 344 196 352 182 C327 178 313 194 322 207 C328 216 336 216 326 225Z" fill="#b484cc" opacity=".2" transform="translate(2 5)"/>
          <path d="M327 221 C310 222 300 235 301 247 C319 237 334 245 334 257 C334 269 322 275 312 272 C326 290 357 285 372 270 C389 252 386 229 367 216 C353 205 346 195 355 182 C336 178 318 188 322 200 C326 210 340 211 327 221Z" fill="url(#lilac)" stroke="#cda4e1" stroke-width="1.1"/>
          <path d="M337 226 C361 238 362 261 344 275 C364 269 375 249 366 234 C359 222 344 217 342 204 C340 194 346 189 348 187 C333 188 328 197 335 204 C344 213 346 218 337 226Z" fill="#dab8ef" opacity=".65"/>
          <path d="M312 233 Q324 223 337 229 M332 193 Q338 184 349 185" fill="none" stroke="#f0d7fb" stroke-width="2.2" stroke-linecap="round" opacity=".7"/>
        </g>
        <g data-part="headDebug" opacity="0" pointer-events="none" aria-hidden="true"/>
        <g data-rig="EmoteOverlays" pointer-events="none" aria-hidden="true">
          <EmotionalEffects/>
          <g data-part="emoteGrumpy" opacity="0" fill="none" stroke="#ba8fb6" stroke-width="2.5" stroke-linecap="round"><path d="M-10 -12 Q-2 -12 -2 -4 M10 -12 Q2 -12 2 -4 M-10 12 Q-2 12 -2 4 M10 12 Q2 12 2 4"/></g>
          <g data-part="emoteSigh" opacity="0" fill="none" stroke="#c6b4d4" stroke-width="2" stroke-linecap="round"><path d="M0 0 C11 -10 24 -1 12 5 M3 9 C14 4 21 11 13 15"/></g>
          <g data-part="restHearts" opacity="0" fill="#f5c5df" stroke="#dfa3c5" stroke-width="1.3" stroke-linejoin="round"><path d="M540 304 C521 291 528 280 536 284 Q540 286 540 289 Q546 278 553 286 C560 295 546 301 540 304Z"/><path d="M164 311 C151 302 155 294 161 297 Q164 298 164 301 Q168 292 173 298 C178 304 168 309 164 311Z"/></g>
          <g data-part="emoteHappy" opacity="0" fill="none" stroke="#e8a3c3" stroke-width="5" stroke-linecap="round"><path d="M-10 -14 L-18 -21 M-13 0 L-24 -2 M-10 14 L-18 20"/></g>
          <g data-part="emoteQuestion" opacity="0" fill="none" stroke="#ae81c5" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"><path d="M-9 -9 C-9 -23 12 -23 12 -10 C12 -3 2 -3 2 6"/><circle cx="2" cy="16" r="2.4" fill="#ae81c5" stroke="none"/></g>
          <g data-part="emoteSleep" opacity="0" fill="none" stroke="#b799cf" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path data-part="sleepZ1" d="M0 0 H13 L0 14 H13"/><path data-part="sleepZ2" d="M21 -16 H31 L21 -5 H31"/><path data-part="sleepZ3" d="M38 -30 H46 L38 -21 H46"/></g>
        </g>
      </g>
      <g v-for="side in earSides" :key="`arm-${side}`" :data-part="`arm${side}`" :data-rig="`Arm${side}`">
        <path :data-part="`armShape${side}`" d="M333 486 A27 31 0 1 1 279 486 A27 31 0 1 1 333 486Z" :fill="`url(#paw-cream-${side})`"/>
        <path :data-part="`armOutline${side}`" d="M297 505 Q307 452 317 505" fill="none" stroke="#e7d2e1" stroke-width=".8"/>
        <path :data-part="`armHighlight${side}`" d="M291 477 Q301 462 313 465" fill="none" stroke="#fffefa" stroke-opacity=".72" stroke-width="2.2" stroke-linecap="round"/>
        <path :data-part="`pawPads${side}`" :d="pawPadArtwork" fill="url(#paw-pads)" opacity="0"/>
        <path :data-part="`pawBack${side}`" :d="plushPawBackArtwork" fill="none" stroke="#d5b8cd" stroke-opacity=".38" stroke-width=".75" stroke-linecap="round" opacity="0"/>
        <g :data-part="`gloveDetail${side}`" opacity="0"><path :d="gloveCuffArtwork" fill="url(#glove-cream)" stroke="#d6c1da" stroke-width=".9"/><path :d="gloveCreasesArtwork" fill="none" stroke="#9c7b9d" stroke-opacity=".65" stroke-width="1.4" stroke-linecap="round"/></g>
      </g>
      <g data-part="limbDebug" opacity="0" pointer-events="none" aria-hidden="true"/>
    </g>
    <g data-part="debug" class="rig-debug" opacity="0" pointer-events="none" aria-hidden="true"/>
  </svg>
</template>
<script setup lang="ts">
import { ref } from 'vue';
import EmotionalEffects from './EmotionalEffects.vue';
import EmotionalEyes from './EmotionalEyes.vue';
import { config } from './BuzuConfig';
import { footArtwork } from './limbGeometry';
import { pawPadArtwork,plushPawBackArtwork } from './pawGeometry';
import { gloveCuffArtwork,gloveCreasesArtwork } from './gloveGeometry';
const earSides = ['Left', 'Right'] as const;
const mirrorArtwork = `translate(${config.pivots.head[0] * 2} 0) scale(-1 1)`;
const tailArtworkTransform = `translate(${config.pivots.tailBase.join(' ')}) scale(${config.artwork.tailScale}) translate(${-config.artwork.tailOrigin[0]} ${-config.artwork.tailOrigin[1]})`;
// One master per paired part; reflection is static, joint rotations remain independent.
const earArtwork = {
  outer: 'M251 298 C218 297 194 277 183 244 C173 214 174 188 161 166 C151 148 132 143 122 152 C115 158 118 169 125 169 C132 168 135 162 132 159 C143 165 142 178 133 184 C120 195 102 185 100 170 C94 152 104 131 120 117 C144 96 169 97 178 102 C216 114 249 145 274 179 C294 204 278 262 251 298Z',
  inner: 'M243 278 C213 276 199 253 193 225 C187 201 184 176 168 153 C193 161 229 188 255 211 C266 223 253 261 243 278Z',
  rimLight: 'M109 145 C123 115 151 107 174 112 C207 121 243 153 267 182 C244 160 209 137 174 126 C145 117 121 128 109 145Z',
  tip: 'M102 169 C96 152 106 130 122 118 C145 98 169 100 178 105 C192 110 206 119 219 132 C190 119 166 116 149 125 C129 134 116 150 119 161 C122 173 135 175 137 165 C142 179 129 189 118 182 C109 178 105 174 102 169Z',
};
const svg = ref<SVGSVGElement>();
defineExpose({ svg });
</script>
<style scoped>
.buzu-art { display: block; width: 100%; height: 100%; overflow: visible; }
</style>
