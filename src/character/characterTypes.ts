export const bodyBehaviorNames = ['walk', 'wave', 'dance', 'stretch', 'playfulKick'] as const;
export const signatureMoveNames=['blowKiss','magicWish','sneeze','courtesyBow','victoryHop','balanceWobble','moonwalk'] as const;
export type SignatureMoveName=typeof signatureMoveNames[number];
export const isSignatureMove=(name:string):name is SignatureMoveName=>(signatureMoveNames as readonly string[]).includes(name);
export const expressionBehaviorNames = ['happyBounce', 'excitedFlutter', 'curiousTilt', 'shyHide', 'sleepyYawn', 'surprisedPop'] as const;
export const expressionSetNames=['happy','curious','sleepy'] as const;
export type ExpressionName=typeof expressionSetNames[number];
export const emotionSet02Names=['love','sadPout','grumpy','worried','bored','proud'] as const;
export const emotionSet03Names=['bashful','amazed','confused','determined','relieved','sneaky','dizzy','impatient','grateful'] as const;
export const emotionNames=[...emotionSet02Names,...emotionSet03Names] as const;
export type EmotionName=typeof emotionNames[number];
export interface EmotionOptions {intensity?:number}
export const isEmotionName=(name:string):name is EmotionName=>(emotionNames as readonly string[]).includes(name);
export const isExpressionName=(name:string):name is ExpressionName=>(expressionSetNames as readonly string[]).includes(name);
export const restingExpressionNames=['restHappy','restCurious','restSleepy'] as const;
export type RestingExpressionName=typeof restingExpressionNames[number];
export type ExpressionActionName=ExpressionName|RestingExpressionName|EmotionName|SignatureMoveName;
export const isRestingExpression=(name:string):name is RestingExpressionName=>(restingExpressionNames as readonly string[]).includes(name);
export const isExpressionAction=(name:string):name is ExpressionActionName=>isExpressionName(name)||isRestingExpression(name)||isEmotionName(name)||isSignatureMove(name);
export const earBehaviorNames = ['curiousEar', 'happyEarWiggle', 'shyEarFold'] as const;
export const limbBehaviorNames = ['littleClap','peekaboo','tinyReach','tiptoe','footTap','sideShuffle'] as const;
export type LimbBehaviorName=typeof limbBehaviorNames[number];
export const behaviorNames = [...bodyBehaviorNames,...signatureMoveNames, ...expressionBehaviorNames,...expressionSetNames,...restingExpressionNames,...emotionNames, ...earBehaviorNames, 'softEarCurl', ...limbBehaviorNames] as const;
export type LimbSide='left'|'right';
export interface ArmPose { shoulderRotation:number; bend:number; reach:number; handRotation:number }
export interface FootPose { lift:number; tilt:number; offset:number; squash:number }
export type EarBehaviorName = typeof earBehaviorNames[number];
/** Existing rig convention: left/right are screen sides in the neutral frontal view. */
export type EarSide = 'left' | 'right';
export type EarFoldTarget = EarSide | 'both';
export interface PlayOptions { side?: EarFoldTarget }
export type BodyBehaviorName = typeof bodyBehaviorNames[number];
export type BehaviorName = typeof behaviorNames[number];
export type Mood = 'neutral' | 'happy' | 'curious' | 'sleepy';
export type AnimationName = BehaviorName | 'idle';
export interface HeadRotation { yaw: number; pitch: number; roll: number }
export interface CharacterState {
  mood: Mood; animation: AnimationName; gazeX: number; gazeY: number; reducedMotion: boolean;
  animationProgress:number;
  expressionWeight:number;eyeJoy:number;restPose:number;browAsymmetry:number;
  emoteHappy:number;emoteQuestion:number;emoteSleep:number;emoteFloat:number;emotesEnabled:boolean;
  sleepZ1:number;sleepZ2:number;sleepZ3:number;
  eyeUpperLid:number;browTilt:number;mouthPout:number;mouthFlat:number;cheekPuff:number;
  emoteLove:number;emoteTear:number;emoteGrumpy:number;emoteSigh:number;
  faceHeat:number;faceCool:number;eyeAnger:number;eyeSpiral:number;eyeHeart:number;eyeStar:number;eyeWink:number;
  fxSteam:number;fxOrbit:number;fxSparkle:number;fxSweat:number;fxCloud:number;fxResolve:number;fxDots:number;fxBubble:number;fxQuestions:number;
  fxWeight:number;fxPhase:number;
  fxKiss:number;kissTravel:number;fxWish:number;wishRise:number;fxAchoo:number;sneezeTravel:number;
  rootX: number; rootY: number; rootRotation: number; breath: number;
  headX: number; headY: number; headAngle: number; eyeOpen: number;
  headYaw: number; headPitch: number; headRoll: number; bodyFollow: number; earFollow: number; secondaryMotion: number;
  earLeft: number; earRight: number; earTipLeft: number; earTipRight: number;
  earUpperLeft: number; earUpperRight: number; earCurlLeft: number; earCurlRight: number;
  earStretchLeft: number; earStretchRight: number;
  earFoldLeft: number; earFoldRight: number; earFoldTipLeft: number; earFoldTipRight: number;
  wingLeft: number; wingRight: number; tailBase: number; tailMiddle: number; tailTip: number;
  bodyScaleX: number; bodyScaleY: number; armLift: number; blush: number;
  bodyX: number; bodyY: number; bodyAngle: number;
  armLeftX: number; armLeftY: number; armLeftAngle: number;
  armRightX: number; armRightY: number; armRightAngle: number;
  armShoulderLeft:number;armShoulderRight:number;armBendLeft:number;armBendRight:number;
  armReachLeft:number;armReachRight:number;armHandLeft:number;armHandRight:number;armOverrideLeft:number;armOverrideRight:number;
  pawOpenLeft:number;pawOpenRight:number;pawClapLeft:number;pawClapRight:number;
  pawPeekLeft:number;pawPeekRight:number;pawReachLeft:number;pawReachRight:number;
  footLeftX: number; footLeftY: number; footLeftAngle: number; footLeftScaleY: number;
  footRightX: number; footRightY: number; footRightAngle: number; footRightScaleY: number;
  mouthOpen: number; mouthRound: number; smile: number; brow: number; shadow: number;
}
export interface BuzuAPI {
  playExpression(name:ExpressionActionName,options?:EmotionOptions):boolean;replayExpression():boolean;setEmotesEnabled(enabled:boolean):void;
  setEmotion(name:EmotionName,options?:EmotionOptions):boolean;clearEmotion():void;
  play(name: BehaviorName, options?: PlayOptions): boolean; setMood(mood: Mood): void;
  setEarFold(side: EarFoldTarget, amount: number): void; resetEarFold(): void;
  setArmPose(side:LimbSide,pose:Partial<ArmPose>):void;setFootPose(side:LimbSide,pose:Partial<FootPose>):void;resetLimbs():void;
  /** Normalized local gaze, each axis in [-1, 1]. */
  lookAt(x: number, y: number): void;
  setHeadRotation(rotation: Partial<HeadRotation>): void; resetHeadRotation(): void; setMouseHeadTracking(enabled: boolean): void;
  pause(): void; resume(): void; reset(): void; destroy(): void;
}
