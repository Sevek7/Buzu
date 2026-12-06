import type { BehaviorName, CharacterState, EarFoldTarget } from '../character/characterTypes';
import { clamp, envelope, smoothstep } from './easing';
import { applyBodyMotion } from './bodyAnimations';
import { applyEarAnimation } from './earAnimations';
import { applyLimbAction } from './limbAnimations';
import {applyExpressionPose,applyExpressionBodyLanguage,applyRestingExpressionPose} from './expressionPoses';
import {applyEmotionReaction} from './emotionPoses';
import {applyEmotionalPerformance} from './emotionalPerformance';
import {expressionEnvelope} from './expressionPoses';
import {applySignatureMove} from './signatureAnimations';
/** Each behavior writes a target pose; the controller owns the final blended channels. */
export function applySpecial(s: CharacterState, name: BehaviorName, p: number, reduced: boolean, side: EarFoldTarget = 'left',intensity=1,time=p*4): void {
  const e = envelope(p), move = reduced ? 0 : 1;
  switch (name) {
    case 'blowKiss':case 'magicWish':case 'sneeze':case 'courtesyBow':case 'victoryHop':case 'balanceWobble':case 'moonwalk':
      applySignatureMove(s,name,p,reduced,time);break;
    case 'love':case 'sadPout':case 'grumpy':case 'worried':case 'bored':case 'proud':
    case 'bashful':case 'amazed':case 'confused':case 'determined':case 'relieved':case 'sneaky':case 'dizzy':case 'impatient':case 'grateful':
      applyEmotionReaction(s,name,p,reduced,intensity,time);break;
    case 'happy':case 'curious':case 'sleepy':
      applyExpressionPose(s,name,p,reduced);applyExpressionBodyLanguage(s,name,p,reduced);break;
    case 'restHappy':case 'restCurious':case 'restSleepy':applyRestingExpressionPose(s,name,p,reduced);break;
    case 'littleClap':case 'peekaboo':case 'tinyReach':case 'tiptoe':case 'footTap':case 'sideShuffle':
      applyLimbAction(s,name,p,reduced,side==='right'?'right':'left');break;
    case 'curiousEar': case 'happyEarWiggle': case 'shyEarFold':
      applyEarAnimation(s, name, p, reduced, side==='right'?'right':'left'); break;
    case 'softEarCurl': {
      const fold=envelope(p,.24,.62)*(reduced?0:.9);
      if(side!=='right')s.earFoldLeft+=fold;
      if(side!=='left')s.earFoldRight+=fold;
      break;
    }
    case 'walk': case 'wave': case 'dance': case 'stretch': case 'playfulKick':
      applyBodyMotion(s, name, p, reduced); break;
    case 'happyBounce': {
      const crouch = Math.sin(clamp(p / 0.2) * Math.PI) * (p < 0.2 ? 1 : 0);
      const flight = Math.sin(clamp((p - 0.2) / 0.45) * Math.PI);
      const landing = Math.sin(clamp((p - 0.65) / 0.35) * Math.PI) * 0.65;
      s.rootY += (crouch * 7 - flight * 53 + landing * 4) * move;
      s.bodyScaleY += (-crouch * 0.13 + flight * 0.08 - landing * 0.07) * move;
      s.bodyScaleX += (crouch * 0.09 - flight * 0.045 + landing * 0.05) * move;
      s.armLift = e * 13 * move; s.earLeft -= flight * 7 * move; s.earRight += flight * 7 * move;
      s.armLeftAngle += flight * 16 * move; s.armRightAngle -= flight * 16 * move;
      s.footLeftAngle -= flight * 11 * move; s.footRightAngle += flight * 11 * move;
      s.mouthOpen += e * 0.7; s.eyeOpen *= 1 - e * 0.13; s.tailMiddle += e * Math.sin(p * 13) * 7 * move; break;
    }
    case 'excitedFlutter':
      s.rootY -= e * 23 * move; s.wingLeft += Math.sin(p * 95) * e * 23 * move; s.wingRight -= Math.sin(p * 95 + 0.15) * e * 23 * move;
      s.tailBase += Math.sin(p * 28) * e * 9 * move; s.armLift = e * 18 * move;
      s.eyeOpen = 1 + e * 0.1; s.mouthOpen += e * 0.65; s.earTipLeft -= e * 5 * move; break;
    case 'curiousTilt':
      s.headAngle += e * 13 * move; s.headX += e * 4 * move; s.gazeX += e * 0.3;
      s.earLeft -= e * 12 * move; s.earTipRight += e * 10 * move;
      s.brow = e * 6; s.mouthOpen += e * 0.26; s.mouthRound = e; break;
    case 'shyHide':
      s.headY += e * 12 * move; s.headAngle -= e * 4 * move; s.armLift = e * 56 * move;
      s.blush += e * 0.32; s.eyeOpen *= 1 - e * 0.32; s.gazeY += e * 0.45;
      s.footLeftAngle += e * 6 * move; s.footRightAngle -= e * 6 * move;
      s.footLeftX += e * 2 * move; s.footRightX -= e * 2 * move;
      s.earLeft -= e * 10 * move; s.earRight += e * 10 * move; s.mouthOpen *= 1 - e; s.smile = 1 - e * 0.5; break;
    case 'sleepyYawn': {
      const yawn = envelope(p, 0.42, 0.65);
      s.eyeOpen *= 1 - yawn; s.mouthOpen += yawn * 0.96; s.mouthRound = yawn;
      s.headY += e * 9 * move; s.headAngle -= e * 4 * move; s.earLeft -= e * 13 * move; s.earRight += e * 13 * move;
      s.bodyY += e * 3 * move; s.bodyScaleY -= e * .02 * move;
      s.armLift = e * 10 * move; break;
    }
    case 'surprisedPop': {
      const pop = envelope(p, 0.1, 0.36);
      const anticipation = Math.sin(clamp(p / 0.07) * Math.PI);
      s.rootY += (anticipation * 4 - pop * 21) * move; s.bodyScaleY += pop * 0.055 * move;
      s.eyeOpen = 1 + pop * 0.12; s.earLeft += pop * 12 * move; s.earRight -= pop * 12 * move;
      s.earTipLeft += pop * 7 * move; s.earTipRight -= pop * 7 * move;
      s.footLeftX -= pop * 4 * move; s.footRightX += pop * 4 * move;
      s.footLeftAngle -= pop * 10 * move; s.footRightAngle += pop * 10 * move;
      s.mouthOpen += pop * 0.65; s.mouthRound = pop; s.brow = pop * 9; s.armLift = pop * 14 * move; break;
    }
  }
  // Existing standing/resting expressions and quick reactions use the same visual vocabulary.
  switch(name){
    case 'happy':case 'curious':case 'sleepy':applyEmotionalPerformance(s,name,expressionEnvelope(p),time,reduced);break;
    case 'restHappy':case 'restCurious':case 'restSleepy':
      applyEmotionalPerformance(s,name==='restHappy'?'happy':name==='restCurious'?'curious':'sleepy',expressionEnvelope(p),time,reduced);
      // Paw pillow reads through its resting pose and Zs, without the separate sleep bubble.
      if(name==='restSleepy')s.fxBubble=0;
      break;
    case 'happyBounce':case 'excitedFlutter':applyEmotionalPerformance(s,'happy',e,time,reduced);break;
    case 'curiousTilt':applyEmotionalPerformance(s,'curious',e,time,reduced);break;
    case 'shyHide':applyEmotionalPerformance(s,'bashful',e,time,reduced);break;
    case 'sleepyYawn':applyEmotionalPerformance(s,'sleepy',e,time,reduced);break;
    case 'surprisedPop':applyEmotionalPerformance(s,'amazed',e,time,reduced);break;
  }
  s.shadow = 1 - clamp(-s.rootY / 110) * 0.4;
  // Return facial channels to rest with a C1-continuous recovery.
  if (p > 0.95) s.brow *= 1 - smoothstep((p - 0.95) / 0.05);
}
