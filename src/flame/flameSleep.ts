import {smooth} from './flameDesign';

/** A fresh Z starts below the previous one every 1.1 seconds on the shared clock. */
export function flameSleepPose(time:number,index:number,reduced=false){
  if(reduced)return {x:[594,626,652][index]!,y:[290,239,198][index]!,scale:[1,.77,.57][index]!,opacity:1};
  const phase=(((Number.isFinite(time)?time:0)/3.3+index/3)%1+1)%1;
  return {
    x:594+60*phase+3*Math.sin(phase*Math.PI),y:290-125*phase,scale:1-.45*phase,
    opacity:smooth(0,.14,phase)*(1-smooth(.64,1,phase)),
  };
}
