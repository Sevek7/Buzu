import type { CharacterState, EarBehaviorName, EarSide } from '../character/characterTypes';
import { config } from '../character/BuzuConfig';
import { clamp, envelope } from './easing';

const delayed = (p: number, delay: number) => clamp((p - delay) / (1 - delay));
const twitch = (p: number, start: number, length: number) => {
  const t = clamp((p - start) / length);
  return Math.sin(t * Math.PI * 2) * Math.sin(t * Math.PI);
};
/** Additive targets only; the existing controller supplies blending and delayed flex. */
export function applyEarAnimation(s: CharacterState, name: EarBehaviorName, p: number, reduced: boolean, side: EarSide): void {
  if (reduced) return;
  const e = envelope(p, .16, .7);
  if (name === 'curiousEar') {
    const sign = side === 'left' ? 1 : -1, key = side === 'left' ? 'Left' : 'Right';
    s[`ear${key}`] += sign * (8.5 * e + 1.4 * twitch(p, .5, .22));
    s[`earUpper${key}`] += -sign * 4.8 * envelope(delayed(p, .055), .18, .69);
    s[`earCurl${key}`] += -sign * (1.5 * envelope(delayed(p, .11), .2, .68) + .4 * twitch(p, .55, .22));
    s[`earStretch${key}`] += .004 * e;
    s[`earFold${key}`] += .16 * e;
  } else if (name === 'happyEarWiggle') {
    const anticipation = 4 * envelope(clamp(p / .28), .3, .5);
    const energy = e * (1 + .18 * Math.sin(p * Math.PI));
    const phase = p * Math.PI * 7;
    s.earLeft += anticipation + 7.3 * Math.sin(phase) * energy;
    s.earRight += -anticipation + 7 * Math.sin(phase - .65) * energy;
    s.earUpperLeft += -4 * Math.sin(phase - .55) * e;
    s.earUpperRight += -3.7 * Math.sin(phase - 1.05) * e;
    s.earCurlLeft += -1.2 * Math.sin(phase - .9) * e;
    s.earCurlRight += -1.1 * Math.sin(phase - 1.5) * e;
    s.earStretchLeft += .005 * e; s.earStretchRight += .004 * e;
    s.earFoldLeft += .09*e*(.5+.5*Math.sin(phase-.4));
    s.earFoldRight += .09*e*(.5+.5*Math.sin(phase-1.05));
  } else {
    const fold = envelope(p, .26, .62), settle = .7 * twitch(p, .81, .19);
    const soft = envelope(delayed(p, .04), .28, .6);
    s.earLeft += -11 * fold + settle; s.earRight += 10.6 * fold - settle * .8;
    s.earUpperLeft -= 5.8 * soft; s.earUpperRight += 5.6 * soft;
    const tip = envelope(delayed(p, .09), .3, .59);
    s.earCurlLeft -= 1.3 * tip; s.earCurlRight += 1.2 * tip;
    s.earStretchLeft -= .005 * fold; s.earStretchRight -= .005 * fold;
    s.earFoldLeft += .5*fold; s.earFoldRight += .5*fold;
  }
  s.earLeft = clamp(s.earLeft, -config.ears.specialBaseLimit, config.ears.specialBaseLimit);
  s.earRight = clamp(s.earRight, -config.ears.specialBaseLimit, config.ears.specialBaseLimit);
}
