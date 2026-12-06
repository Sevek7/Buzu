import type {AnimationController} from '../animation/AnimationController';
export type FlameTrackingMode='off'|'eyes'|'head';

export function configureFlameTracking(controller:AnimationController,mode:FlameTrackingMode){
  if(mode==='off'){controller.lookAt(0,0);controller.setHeadRotation({yaw:0,pitch:0,roll:0});}
  else if(mode==='eyes')controller.setHeadRotation({yaw:0,pitch:0,roll:0});
  else controller.setMouseHeadTracking(true);
}

/** Coordinates have already been inverted through the current SVG head matrix. */
export function flameGazeAt(x:number,y:number){
  const clamp=(value:number)=>Number.isFinite(value)?Math.max(-1,Math.min(1,value)):0;
  return {x:clamp((x-420)/300),y:clamp((y-393)/260)};
}
