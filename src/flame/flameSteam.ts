import {smooth} from './flameDesign';

/** Four staggered wisps, all driven by the character's existing phase. */
export function flameSteamPose(time:number,index:number,reduced=false){
  const right=index%2===1,x=right?625:180,y=right?190:280;
  if(reduced)return {x,y,opacity:index<2?.7:0,scale:.9};
  const phase=(((Number.isFinite(time)?time:0)/2.3+index*.27)%1+1)%1;
  return {
    x:x+6*Math.sin(phase*Math.PI*2),y:y-110*phase,
    opacity:smooth(0,.18,phase)*(1-smooth(.55,1,phase)),scale:.8+.3*phase,
  };
}
