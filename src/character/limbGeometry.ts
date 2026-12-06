import {pawArc,pawPoint,pawPoses,type PawAppearance} from './pawGeometry';
/** Rounded link between two attachment points, including a stable zero-length pose. */
export function limbPath(ax: number, ay: number, bx: number, by: number, radius: number): string {
  const dx = bx - ax, dy = by - ay, distance = Math.hypot(dx, dy);
  const tx = distance > .001 ? dx / distance : 0, ty = distance > .001 ? dy / distance : 1;
  const nx = -ty * radius, ny = tx * radius;
  return `M${ax+nx} ${ay+ny} L${bx+nx} ${by+ny} Q${bx+tx*radius} ${by+ty*radius} ${bx-nx} ${by-ny} L${ax-nx} ${ay-ny} Q${ax-tx*radius} ${ay-ty*radius} ${ax+nx} ${ay+ny}Z`;
}

export interface ArmContour { fill:string; outline:string; highlight:string }
export const pawProfile={radiusX:28,radiusY:28,shoulderRadius:8} as const;
/** The short shoulder stays inside the paw at rest; one tapered neck emerges on extension. */
export function softArmContour(out:ArmContour,ax:number,ay:number,hx:number,hy:number,angle:number,bend=0,appearance:PawAppearance=pawPoses.neutral,shoulderRadius:number=pawProfile.shoulderRadius):ArmContour {
  const {radiusX:rx,radiusY:ry}=appearance,root=shoulderRadius;
  const r=angle*Math.PI/180,cos=Math.cos(r),sin=Math.sin(r);
  const sx=(ax-hx)*cos+(ay-hy)*sin,sy=-(ax-hx)*sin+(ay-hy)*cos;
  const point=(x:number,y:number)=>`${hx+x*cos-y*sin} ${hy+x*sin+y*cos}`;
  const direction=Math.atan2(sy,sx),distance=Math.hypot(sx,sy);
  const support=(t:number)=>sx*Math.cos(t)+sy*Math.sin(t)+root-Math.hypot(rx*Math.cos(t),ry*Math.sin(t));
  if(support(direction)<=0){
    // The entire attachment is inside the paw. No root closure or connector can protrude.
    out.fill=`M${point(rx,0)}${pawArc(appearance,0,Math.PI*2,hx,hy,angle)}Z`;
    out.outline=out.fill;
  }else{
    const tangent=(from:number,to:number,positiveAtEnd:boolean)=>{
      for(let i=0;i<24;i++){const mid=(from+to)/2;if((support(mid)>0)===positiveAtEnd)to=mid;else from=mid;}
      return (from+to)/2;
    };
    const lo=tangent(direction-Math.PI,direction,true),hi=tangent(direction,direction+Math.PI,false);
    // A broad paw remains round above a narrow, smooth neck, even at maximum reach.
    const left=Math.max(lo,direction-Math.PI/4),right=Math.min(hi,direction+Math.PI/4);
    const edge=(t:number):[number,number]=>{const v=pawPoint({x:0,y:0,dx:0,dy:0},appearance,Math.atan2(ry*Math.sin(t),rx*Math.cos(t)));return [v.x,v.y];};
    const el=edge(left),er=edge(right),sl:[number,number]=[sx+root*Math.cos(left),sy+root*Math.sin(left)],sr:[number,number]=[sx+root*Math.cos(right),sy+root*Math.sin(right)];
    const bow=Math.max(-1,Math.min(1,bend))*Math.min(13,Math.max(0,distance-24)*.16);
    const nx=-Math.sin(direction),ny=Math.cos(direction);
    const neck=(a:readonly[number,number],b:readonly[number,number],normal:number)=>{
      const dx=b[0]-a[0],dy=b[1]-a[1],length=Math.hypot(dx,dy),handle=length*.28;
      const tx=-Math.sin(normal),ty=Math.cos(normal),mx=(a[0]+b[0])/2+nx*bow,my=(a[1]+b[1])/2+ny*bow;
      return `C${point(a[0]+tx*handle,a[1]+ty*handle)} ${point(mx-dx*.16,my-dy*.16)} ${point(mx,my)} C${point(mx+dx*.16,my+dy*.16)} ${point(b[0]-tx*handle,b[1]-ty*handle)} ${point(b[0],b[1])}`;
    };
    const start=neck(sr,er,right),end=neck(el,sl,left);
    const from=Math.atan2(ry*Math.sin(right),rx*Math.cos(right));
    let to=Math.atan2(ry*Math.sin(left),rx*Math.cos(left));while(to<=from)to+=Math.PI*2;
    const arc=pawArc(appearance,from,to,hx,hy,angle);
    out.outline=`M${point(sr[0],sr[1])} ${start} ${arc} ${end}`;
    out.fill=`${out.outline} A${root} ${root} ${angle} 0 1 ${point(sr[0],sr[1])}Z`;
  }
  out.highlight=`M${point(-21,1)} Q${point(-25,-9)} ${point(-18,-18)}`;
  return out;
}
export const footArtwork='M314 585 C293 584 278 594 278 608 C278 623 291 632 310 633 L324 633 C342 632 350 623 349 610 C348 595 334 585 314 585Z';
const footBoundary:Array<readonly [number,number]>=[];
for(const [ax,ay,bx,by,cx,cy,dx,dy] of [[314,585,293,584,278,594,278,608],[278,608,278,623,291,632,310,633],[324,633,342,632,350,623,349,610],[349,610,348,595,334,585,314,585]])for(let i=0;i<=24;i++){const t=i/24,u=1-t;footBoundary.push([u*u*u*ax+3*u*u*t*bx+3*u*t*t*cx+t*t*t*dx,u*u*u*ay+3*u*u*t*by+3*u*t*t*cy+t*t*t*dy]);}
/** Translation keeps the lowest contour point on the floor at every tilt/squash. */
export function footGroundOffset(side:'Left'|'Right',angle:number,scaleY:number):number {
  const px=side==='Left'?314:386,cos=Math.cos(angle*Math.PI/180),sin=Math.sin(angle*Math.PI/180),sx=1+(1-scaleY)*.45;
  let bottom=-Infinity;for(const [sourceX,y] of footBoundary){const x=side==='Left'?sourceX:700-sourceX;bottom=Math.max(bottom,607+(x-px)*sx*sin+(y-607)*scaleY*cos);}
  return 633-bottom;
}
