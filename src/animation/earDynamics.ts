import type { CharacterState } from '../character/characterTypes';
import { config } from '../character/BuzuConfig';
import { clamp } from './easing';
import { spring, advanceSpring } from './spring';

const channels = () => ({ base: spring(), upper: spring(), curl: spring(), stretch: spring(1) });
const sides = ['Left', 'Right'] as const;
const springNames = ['base', 'upper', 'curl', 'stretch'] as const;
/** Secondary motion uses the controller's clock, never its own loop or DOM writes. */
export class EarDynamics {
  private left = channels(); private right = channels();
  reset(): void {
    for (const ear of [this.left, this.right]) for (const [key, value] of Object.entries(ear)) {
      value.value = key === 'stretch' ? 1 : 0; value.velocity = 0;
    }
  }
  apply(s: CharacterState, dt: number): void {
    const c = config.ears;
    for (const key of sides) {
      const ear = key === 'Left' ? this.left : this.right;
      if (s.reducedMotion) {
        for (const name of springNames) { ear[name].value = name === 'stretch' ? 1 : 0; ear[name].velocity = 0; }
        s[`earUpper${key}`] = s[`earCurl${key}`] = 0; s[`earStretch${key}`] = 1;
        continue;
      }
      const base = s[`ear${key}`], tip = s[`earTip${key}`];
      const follow = advanceSpring(ear.base, base, dt, c.followStiffness, c.followDamping);
      const upper = s[`earUpper${key}`] + (follow - base) * .28 + tip * .38;
      s[`earUpper${key}`] = clamp(advanceSpring(ear.upper, upper, dt, c.upperStiffness, c.upperDamping), -c.upperLimit, c.upperLimit);
      const curl = s[`earCurl${key}`] + ear.upper.value * .18 + tip * .28;
      s[`earCurl${key}`] = clamp(advanceSpring(ear.curl, curl, dt, c.curlStiffness, c.curlDamping), -c.curlLimit, c.curlLimit);
      s[`earStretch${key}`] = clamp(advanceSpring(ear.stretch, s[`earStretch${key}`], dt, c.stretchStiffness, c.stretchDamping), 1-c.stretchLimit, 1+c.stretchLimit);
    }
  }
}
