export type FlameOutfit='cape'|'bare'|'casual'|'sports'|'chef'|'magician'|'detective'|'scholar'|'ninja'|'winter'|'explorer'|'business';

function headphoneBandPoints(angle:number){
 const radians=angle*Math.PI/180,cos=Math.cos(radians),sin=Math.sin(radians);
 const x=(side:number,depth=0)=>400+side*224*cos+(50+depth)*sin;
 return [[x(-1),299],[x(-1,-70),45],[x(1,-70),45],[x(1),299]] as [number,number][];
}
const point=(p:number[])=>p.map(value=>Math.round(value*100)/100).join(' ');
export function flameHeadphoneBand(angle:number){
 const [a,b,c,d]=headphoneBandPoints(angle);
 return `M${point(a!)} C${point(b!)} ${point(c!)} ${point(d!)}`;
}

/** Temple-mounted cups rotate with head yaw; far cups stay behind the skull. */
export function flameHeadphonePose(angle:number,side:'Left'|'Right'){
 const radians=angle*Math.PI/180,cos=Math.cos(radians),sin=Math.sin(radians),sign=side==='Left'?-1:1;
 const far=Math.max(0,Math.min(1,(sign*sin-.5)/.35));
 return {x:400+sign*224*cos+sin*50,y:367,mountY:299,tilt:3*cos,scaleX:1,depth:cos,faceWidth:.045+.955*Math.abs(sin),cushionWidth:.16+.84*Math.abs(sin),emblem:sin*sin,front:1-far*far*(3-2*far)};
}
