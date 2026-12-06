import type { CharacterState } from '../character/characterTypes';
import { smoothstep } from './easing';
export class IdleAnimations {
  private nextBlink = 2.4; private blinkStart = -100; private double = false;
  constructor(private random: () => number = Math.random) {}
  reset(): void { this.nextBlink = 2.4; this.blinkStart = -100; this.double = false; }
  apply(s: CharacterState, t: number, reduced: boolean, bodyMotionWeight=1): void {
    if (t >= this.nextBlink) {
      this.blinkStart = t;
      const again = !this.double && this.random() < 0.18;
      this.nextBlink = t + (again ? 0.38 : 2.8 + this.random() * 3.7); this.double = again;
    }
    const blink = t - this.blinkStart;
    if (blink < 0.29) s.eyeOpen = blink < 0.105 ? 1 - smoothstep(blink / 0.105) : smoothstep((blink - 0.105) / 0.185);
    if (s.mood === 'sleepy') s.eyeOpen *= 0.65;
    if (reduced) return;
    s.breath = Math.sin(t * 1.65)*bodyMotionWeight;
    s.bodyScaleY += s.breath * 0.012; s.bodyScaleX -= s.breath * 0.004;
    s.headY = -s.breath * 1.3;
    const energy = s.mood === 'happy' ? 1.65 : 1;
    s.tailBase = Math.sin(t * 1.12) * 3 * energy;
    s.tailMiddle = Math.sin(t * 1.12 - 0.6) * 2 * energy;
    s.tailTip = Math.sin(t * 1.12 - 1.2) * 2.3 * energy;
    // A brief ear twitch every eleven seconds, offset between the ears.
    const earT = t % 11;
    if (earT > 7.3 && earT < 8.2) s.earTipLeft = Math.sin((earT - 7.3) / 0.9 * Math.PI * 2) * 7;
    if (earT > 7.6 && earT < 8.5) s.earTipRight = Math.sin((earT - 7.6) / 0.9 * Math.PI * 2) * -4;
    const wingT = t % 13;
    if (wingT > 10 && wingT < 11.2) {
      const flutter = Math.sin((wingT - 10) * Math.PI * 8) * Math.sin((wingT - 10) / 1.2 * Math.PI) * 5;
      s.wingLeft = flutter; s.wingRight = -flutter;
    }
  }
}
