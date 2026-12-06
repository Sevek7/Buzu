<template>
  <g pointer-events="none" aria-hidden="true">
    <g data-part="emotionKiss" opacity="0"><path d="M0 20 C-36 0 -27 -25 -12 -21 Q-3 -20 0 -10 Q5 -24 16 -21 C34 -16 33 4 0 20Z" fill="#f2a2cb" stroke="#c977ac" stroke-width="1.6"/><path d="M-15 -9 Q-17 -16 -10 -15" fill="none" stroke="#fff1fa" stroke-width="3" stroke-linecap="round"/><path d="M22 8 L31 11 M22 -4 L34 -4" fill="none" stroke="#e8b1d1" stroke-width="2" stroke-linecap="round"/></g>
    <g data-part="emotionWish" opacity="0"><circle r="29" fill="#fff2ca" fill-opacity=".26" stroke="#dfc7ef" stroke-width="1.3" stroke-dasharray="2 7"/><path d="M0 -25 L7 -8 25 -6 12 7 15 25 0 15 -17 25 -12 7 -25 -6 -7 -8Z" fill="#ffdc94" stroke="#dba776" stroke-width="1.6" stroke-linejoin="round"/><path d="M-10 -11 L-4 -13 -6 -5" fill="none" stroke="#fffaf0" stroke-width="3" stroke-linecap="round"/><circle cx="32" cy="-17" r="3" fill="#d9b8ec"/><circle cx="-30" cy="17" r="3.5" fill="#f2bbd8"/></g>
    <g data-part="emotionAchoo" opacity="0" fill="none" stroke="#b5c7df" stroke-width="2.6" stroke-linecap="round"><path d="M15 -11 C-5 -26 -25 -13 -14 -3 C-39 -6 -41 17 -22 20 C-27 33 1 39 9 21 C27 34 41 13 25 4 C43 -7 30 -23 15 -11Z" fill="#eef1fb" fill-opacity=".85" stroke-width="1.5"/><path d="M29 -14 Q45 -19 55 -12 M33 7 H60 M25 25 Q42 34 53 30"/></g>
    <g data-part="emotionSteam" opacity="0" fill="#f8edf2" stroke="#c4acbd" stroke-width="1.6" stroke-linejoin="round">
      <path v-for="i in [0,1,2]" :key="i" :data-part="`steamPuff${i}`" d="M-23 9 C-38 7 -34 -12 -23 -12 C-26 -29 -3 -33 3 -20 C16 -32 34 -18 28 -7 C46 -1 35 20 21 16 C8 27 -8 23 -13 17 C-19 21 -29 16 -23 9Z"/>
      <path d="M183 270 C165 257 193 250 180 236 M520 270 C539 257 512 250 524 236" fill="none" stroke="#d5adb7" stroke-width="3.4" stroke-linecap="round"/>
    </g>
    <g data-part="emotionOrbit" opacity="0" transform="translate(350 172)">
      <ellipse rx="83" ry="21" fill="none" stroke="#c2a2dc" stroke-width="2" opacity=".45"/>
      <g transform="scale(1 .34)"><path data-part="dizzySwirl" d="M0 0 C-6 -8 -16 -4 -16 6 C-16 22 10 28 24 16 C46 -4 30 -44 0 -44 C-40 -48 -70 -8 -50 36 C-28 83 50 84 76 35" fill="none" stroke="#a87cc9" stroke-width="4" stroke-linecap="round"/></g>
      <path v-for="i in [0,1,2]" :key="i" :data-part="`dizzyStar${i}`" d="M0 -14 L4 -5 14 -4 7 3 9 14 0 8 -9 14 -7 3 -14 -4 -4 -5Z" fill="#ffd589" stroke="#d6a066" stroke-width="1.5" stroke-linejoin="round"/>
    </g>
    <g data-part="emotionSparkle" opacity="0" fill="#ffe1a1" stroke="#d9af73" stroke-width="1.3" stroke-linejoin="round">
      <path v-for="i in [0,1,2,3]" :key="i" :data-part="`emotionGlint${i}`" d="M0 -17 Q4 -3 14 0 Q4 3 0 17 Q-4 3 -14 0 Q-4 -3 0 -17Z"/>
    </g>
    <g data-part="emotionSweat" opacity="0" fill="#a8d7ed" stroke="#8ebad9" stroke-width="1.2">
      <path v-for="i in [0,1]" :key="i" :data-part="`sweatDrop${i}`" d="M0 -18 C-2 -9 -10 -2 -10 5 C-10 20 10 20 10 5 C10 -2 2 -9 0 -18Z"/>
    </g>
    <g data-part="emotionCloud" opacity="0">
      <g transform="translate(350 170)"><path d="M-38 6 C-58 3 -53 -22 -37 -22 C-35 -46 -5 -49 6 -32 C29 -44 49 -29 45 -13 C65 -9 58 15 42 16 H-35 Q-46 14 -38 6Z" fill="#d7d1eb" stroke="#b5a8cf" stroke-width="1.8"/><path d="M-31 -26 Q-22 -38 -10 -34" fill="none" stroke="#f2edf9" stroke-width="3" stroke-linecap="round"/></g>
      <path v-for="i in [0,1,2]" :key="i" :data-part="`rainDrop${i}`" d="M0 -6 Q-9 5 -4 9 Q3 16 6 7 Q7 4 0 -6Z" fill="#a8c6e7"/>
      <path v-for="i in [0,1]" :key="`tear${i}`" :data-part="`fallingTear${i}`" d="M0 -12 C-2 -5 -8 0 -8 5 C-8 17 8 17 8 5 C8 0 2 -5 0 -12Z" fill="#abd8eb" stroke="#8bbdd7" stroke-width=".8"/>
    </g>
    <g data-part="emotionResolve" opacity="0" transform="translate(545 305)"><path d="M5 -32 L-17 3 H0 L-6 29 23 -9 H7Z" fill="#ffc57f" stroke="#d58a75" stroke-width="1.8" stroke-linejoin="round"/><path d="M-25 -25 L-32 -30 M28 12 L36 16" fill="none" stroke="#e5aa7e" stroke-width="3" stroke-linecap="round"/></g>
    <g data-part="emotionDots" opacity="0" fill="#a68db9"><circle cx="-15" r="3.8"/><circle r="3.8"/><circle cx="15" r="3.8"/></g>
    <g data-part="emotionBubble" opacity="0"><circle r="22" fill="#edf1ff" fill-opacity=".45" stroke="#bcb5dc" stroke-width="2"/><path d="M-12 -8 Q-8 -16 0 -15" fill="none" stroke="#fff" stroke-width="3.5" stroke-linecap="round"/></g>
    <g data-part="emotionQuestions" opacity="0" fill="none" stroke="#b28bc7" stroke-width="4" stroke-linecap="round"><g transform="translate(148 290) rotate(-17) scale(.8)"><path d="M-9 -9 C-9 -23 12 -23 12 -10 C12 -3 2 -3 2 6"/><circle cy="16" cx="2" r="2.4" fill="#b28bc7" stroke="none"/></g><g transform="translate(395 177) rotate(16) scale(.6)"><path d="M-9 -9 C-9 -23 12 -23 12 -10 C12 -3 2 -3 2 6"/><circle cy="16" cx="2" r="2.4" fill="#b28bc7" stroke="none"/></g></g>
  </g>
</template>
