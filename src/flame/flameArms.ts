import type {FlameExpression} from './flameDesign';
import {flamePerformances,flamePerformanceNames,type FlamePerformanceName} from './flamePerformances';

/** Local shoulder-to-hand poses. The right arm is mirrored by the renderer. */
export interface FlameArmPose{x:number;y:number;elbowX:number;elbowY:number;wrist:number;bendSide?:number}
const pose=(x=-94,y=250,elbowX=-65,elbowY=140,wrist=0,bendSide=1):FlameArmPose=>({x,y,elbowX,elbowY,wrist,bendSide});
export const flameArmPoses:Record<FlameExpression,readonly [FlameArmPose,FlameArmPose]>={
  ...Object.fromEntries(flamePerformanceNames.map(name=>[name,flamePerformances[name].arms])) as Record<FlamePerformanceName,readonly [FlameArmPose,FlameArmPose]>,
  neutral:[pose(),pose()],
  grin:[pose(-105,215,-90,110,-5),pose(-105,215,-90,110,-5)],
  happy:[pose(-185,85,-110,130,-8,-1),pose(-185,85,-110,130,-8,-1)],
  excited:[pose(-140,-35,-130,95,0,-1),pose(-140,-35,-130,95,0,-1)],
  laugh:[pose(70,125,-75,150,10),pose(70,-5,-110,160,-12)],
  love:[pose(50,90,-100,120,-25),pose(50,90,-100,120,-25)],
  surprised:[pose(-115,-35,-125,95,-8,-1),pose(-115,-35,-125,95,-8,-1)],
  curious:[pose(-110,210,-80,140,0),pose(65,10,-110,165,10)],
  thinking:[pose(120,125,-60,165,10),pose(80,-25,-135,185,12)],
  proud:[pose(-15,145,-125,130,15),pose(-15,145,-125,130,15)],
  sad:[pose(-55,245,-45,150,5),pose(-55,245,-45,150,5)],
  worried:[pose(90,85,-65,165,-5),pose(90,85,-65,165,-5)],
  grumpy:[pose(130,100,-65,160,-10),pose(120,120,-70,170,5)],
  sleepy:[pose(75,210,-55,145,32),pose(75,215,-55,145,32)],
};

export interface FlameArmJoints{shoulder:number;elbow:number;wrist:number}
export const flameArmLengths={upper:142,forearm:128};
export const flameShoulderInset=22;
const shoulder={x:-12,y:4},rad=Math.PI/180;
const limit=(v:number,a:number,b:number)=>Math.max(a,Math.min(b,Number.isFinite(v)?v:0));
export function clampFlameArmJoints(p:FlameArmJoints):FlameArmJoints{return {shoulder:limit(p.shoulder,-160,160),elbow:limit(p.elbow,-165,165),wrist:limit(p.wrist,-60,60)};}
const wrap=(angle:number)=>((angle+180)%360+360)%360-180;

/** Two fixed-length links, with the existing authored elbow hint choosing the
 * bend side. The hand target is clamped to a reachable, nondegenerate radius. */
export function flameArmJoints(p:FlameArmPose,positiveBend=false):FlameArmJoints{
  const {upper,forearm}=flameArmLengths,dx=p.x-shoulder.x,dy=p.y-shoulder.y,d=Math.hypot(dx,dy),distance=limit(d,38,upper+forearm-.001);
  const ux=d>1e-6?dx/d:0,uy=d>1e-6?dy/d:1,a=(upper*upper-forearm*forearm+distance*distance)/(2*distance),height=Math.sqrt(Math.max(0,upper*upper-a*a));
  const bend=positiveBend?1:p.bendSide??((p.elbowX-shoulder.x)*-uy+(p.elbowY-shoulder.y)*ux>=0?1:-1);
  const ex=ux*a-uy*height*bend,ey=uy*a+ux*height*bend,wx=ux*distance,wy=uy*distance;
  const upperAngle=Math.atan2(-ex,ey)/rad,lowerAngle=Math.atan2(-(wx-ex),wy-ey)/rad;
  return {shoulder:upperAngle,elbow:wrap(upperAngle-lowerAngle),wrist:p.wrist};
}
export function flameArmFromJoints(p:FlameArmJoints):FlameArmPose{
  const upper=p.shoulder*rad,lower=(p.shoulder-p.elbow)*rad;
  const elbowX=shoulder.x-Math.sin(upper)*flameArmLengths.upper,elbowY=shoulder.y+Math.cos(upper)*flameArmLengths.upper;
  return {x:elbowX-Math.sin(lower)*flameArmLengths.forearm,y:elbowY+Math.cos(lower)*flameArmLengths.forearm,elbowX,elbowY,wrist:p.wrist,bendSide:p.elbow<0?-1:1};
}
export function blendFlameArmJoints(from:FlameArmJoints,to:FlameArmJoints,t:number):FlameArmJoints{
  return {shoulder:from.shoulder+wrap(to.shoulder-from.shoulder)*t,elbow:from.elbow+(to.elbow-from.elbow)*t,wrist:from.wrist+wrap(to.wrist-from.wrist)*t};
}
export function flameArmTransitionDuration(from:FlameArmJoints,to:FlameArmJoints,duration:number){
  return from.elbow*to.elbow<0?Math.max(duration,1.6):duration;
}
export const flameNeutralArmJoints=flameArmJoints({...flameArmPoses.neutral[0],x:flameArmPoses.neutral[0].x-flameShoulderInset},true);

/** Overlapping tapered soft links. Stroke-before-fill hides their internal
 * seam, leaving one rounded elbow silhouette without a visible ball joint. */
export function flameArmGeometry(p:FlameArmPose){
  const solved=flameArmFromJoints(flameArmJoints(p)),elbow={x:solved.elbowX,y:solved.elbowY},hand={x:solved.x,y:solved.y};
  const point=(v:{x:number;y:number})=>`${Math.round(v.x*100)/100} ${Math.round(v.y*100)/100}`;
  const link=(a:{x:number;y:number},b:{x:number;y:number},ra:number,rb:number)=>{
    const length=Math.hypot(b.x-a.x,b.y-a.y),ux=(b.x-a.x)/length,uy=(b.y-a.y)/length,k=.55228475;
    const at=(p:{x:number;y:number},n:number,u=0)=>({x:p.x-uy*n+ux*u,y:p.y+ux*n+uy*u});
    const path=`M${point(at(a,ra))} L${point(at(b,rb))} C${point(at(b,rb,k*rb))} ${point(at(b,k*rb,rb))} ${point(at(b,0,rb))} C${point(at(b,-k*rb,rb))} ${point(at(b,-rb,k*rb))} ${point(at(b,-rb))} L${point(at(a,-ra))} C${point(at(a,-ra,-k*ra))} ${point(at(a,-k*ra,-ra))} ${point(at(a,0,-ra))} C${point(at(a,k*ra,-ra))} ${point(at(a,ra,-k*ra))} ${point(at(a,ra))}Z`;
    return {path,shine:`M${point(at({x:a.x+(b.x-a.x)*.16,y:a.y+(b.y-a.y)*.16},ra*.55))} L${point(at({x:a.x+(b.x-a.x)*.82,y:a.y+(b.y-a.y)*.82},rb*.55))}`};
  };
  const upper=link(shoulder,elbow,29,24),forearm=link(elbow,hand,24,19);
  return {outline:`${upper.path} ${forearm.path}`,shine:`${upper.shine} ${forearm.shine}`,upperOutline:upper.path,forearmOutline:forearm.path,upperShine:upper.shine,forearmShine:forearm.shine,elbow,hand,guide:`M${point(shoulder)} L${point(elbow)} L${point(hand)}`};
}
