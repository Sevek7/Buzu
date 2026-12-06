import type { BodyBehaviorName, CharacterState } from '../character/characterTypes';
import { envelope } from './easing';
const tau = Math.PI * 2;
export const walkDistance = 72;

/** Whole-body poses use the same blended channels and lifecycle as facial specials. */
export function applyBodyMotion(s: CharacterState, name: BodyBehaviorName, p: number, reduced: boolean): void {
  const expression = envelope(p, .16, .8);
  const e = expression * (reduced ? 0 : 1);
  switch (name) {
    case 'walk': {
      // Seven full strides; the path turns gently at halfway and ends at home.
      const walkEnvelope = envelope(p, .07, .92) * (reduced ? 0 : 1);
      const phase = p * tau * 7, step = Math.sin(phase), roll = Math.cos(phase);
      const heading = -Math.tanh(Math.sin(p * tau) * 5);
      const leftLift = Math.max(0, step), rightLift = Math.max(0, -step);
      s.rootX -= walkDistance * Math.sin(p * Math.PI) ** 2 * walkEnvelope;
      s.bodyX += step * 3 * walkEnvelope;
      s.bodyY -= (1 - Math.cos(phase * 2)) * 2.5 * walkEnvelope;
      s.bodyAngle += step * 3 * walkEnvelope;
      s.headAngle -= step * 1.3 * walkEnvelope;
      s.headY += (1 - Math.cos(phase * 2)) * .7 * walkEnvelope;
      // Swing forward while lifted; reverse through the planted stance phase.
      s.footLeftX -= heading * roll * 10 * walkEnvelope;
      s.footRightX += heading * roll * 10 * walkEnvelope;
      s.footLeftY -= leftLift * 18 * walkEnvelope;
      s.footRightY -= rightLift * 18 * walkEnvelope;
      s.footLeftAngle -= heading * leftLift * 15 * walkEnvelope;
      s.footRightAngle -= heading * rightLift * 15 * walkEnvelope;
      s.footLeftScaleY += leftLift * .08 * walkEnvelope;
      s.footRightScaleY += rightLift * .08 * walkEnvelope;
      s.armLeftAngle -= step * 23 * walkEnvelope;
      s.armRightAngle += step * 23 * walkEnvelope;
      s.armLeftY -= rightLift * 4 * walkEnvelope;
      s.armRightY -= leftLift * 4 * walkEnvelope;
      s.tailBase += Math.sin(phase - .65) * 2 * walkEnvelope;
      s.earTipLeft += Math.sin(phase - .3) * 2 * walkEnvelope;
      s.earTipRight -= Math.sin(phase + .3) * 2 * walkEnvelope;
      s.mouthOpen += expression * .12;
      break;
    }
    case 'wave': {
      s.pawOpenRight=e;
      s.bodyAngle -= e * 3; s.bodyX -= e * 3;
      s.armRightX += e * 17; s.armRightY -= e * 26;
      s.armRightAngle += (-70 + Math.sin(p * tau * 3) * 22) * e;
      s.armLeftAngle += e * 7;
      s.footLeftAngle -= e * 4;
      s.headAngle += e * 3;
      s.mouthOpen += expression * .22; break;
    }
    case 'dance': {
      s.pawOpenLeft=s.pawOpenRight=e*.65;
      const beat = Math.sin(p * tau * 4), leftLift = Math.max(0, beat), rightLift = Math.max(0, -beat);
      s.rootX -= beat * 6 * e; s.bodyX += beat * 4 * e;
      s.bodyAngle += beat * 4.8 * e; s.headAngle -= beat * 2 * e;
      s.bodyY -= (1 - Math.cos(p * tau * 8)) * 2.5 * e;
      s.armLeftX -= e * 7; s.armRightX += e * 7;
      s.armLeftY -= e * 12; s.armRightY -= e * 12;
      s.armLeftAngle += (32 + beat * 22) * e;
      s.armRightAngle += (-32 + beat * 22) * e;
      s.footLeftY -= leftLift * 15 * e; s.footRightY -= rightLift * 15 * e;
      s.footLeftX -= beat * 6 * e; s.footRightX -= beat * 6 * e;
      s.footLeftAngle -= leftLift * 14 * e; s.footRightAngle += rightLift * 14 * e;
      s.tailBase += Math.sin(p * tau * 4 - .5) * 6 * e;
      s.mouthOpen += expression * .36; s.blush += expression * .1; break;
    }
    case 'stretch':
      s.pawOpenLeft=s.pawOpenRight=e;
      s.bodyY -= e * 7; s.bodyScaleY += e * .055; s.bodyScaleX -= e * .025;
      s.armLeftX -= e * 14; s.armRightX += e * 14;
      s.armLeftY -= e * 22; s.armRightY -= e * 22;
      s.armLeftAngle += e * 64; s.armRightAngle -= e * 64;
      s.footLeftX -= e * 4; s.footRightX += e * 4;
      s.footLeftAngle -= e * 5; s.footRightAngle += e * 5;
      s.headY -= e * 2; s.eyeOpen *= 1 - expression * .25;
      s.mouthOpen += expression * .24; break;
    case 'playfulKick': {
      const kick = envelope(p, .32, .58) * (reduced ? 0 : 1);
      s.bodyX -= e * 7; s.bodyAngle -= e * 4; s.headAngle += e * 4;
      s.footRightX += kick * 15; s.footRightY -= kick * 24;
      s.footRightAngle -= kick * 19; s.footRightScaleY += kick * .12;
      s.armLeftAngle += e * 27; s.armRightAngle -= e * 27;
      s.armLeftX -= e * 4; s.armRightX += e * 4;
      s.armLeftY -= e * 5; s.armRightY -= e * 5;
      s.tailBase += e * 5; s.mouthOpen += expression * .2; break;
    }
  }
}
