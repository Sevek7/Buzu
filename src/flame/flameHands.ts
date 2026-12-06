const point=(x:number,y:number)=>`${Math.round(x*100)/100} ${Math.round(y*100)/100}`;
function capsule(ax:number,ay:number,bx:number,by:number,r0:number,r1:number){
  const length=Math.max(.001,Math.hypot(bx-ax,by-ay)),ux=(bx-ax)/length,uy=(by-ay)/length,k=.55228475;
  const p=(x:number,y:number,n:number,u=0)=>point(x-uy*n+ux*u,y+ux*n+uy*u);
  return `M${p(ax,ay,r0)} L${p(bx,by,r1)} C${p(bx,by,r1,k*r1)} ${p(bx,by,k*r1,r1)} ${p(bx,by,0,r1)} C${p(bx,by,-k*r1,r1)} ${p(bx,by,-r1,k*r1)} ${p(bx,by,-r1)} L${p(ax,ay,-r0)} C${p(ax,ay,-r0,-k*r0)} ${p(ax,ay,-k*r0,-r0)} ${p(ax,ay,0,-r0)} C${p(ax,ay,k*r0,-r0)} ${p(ax,ay,r0,-k*r0)} ${p(ax,ay,r0)}Z`;
}

/** Rounded palm, three short fingers and a thumb, attached at the wrist origin.
 * The thumb rolls through the palm during a turn instead of flipping the hand. */
export function flameHandGeometry(open=0,angle=0){
  const spread=Math.max(0,Math.min(1,Number.isFinite(open)?open:0)),side=Math.cos((Number.isFinite(angle)?angle:0)*Math.PI/180);
  const palm='M29 28 C29 11 16 -3 0 -3 C-16 -3 -29 11 -29 28 C-29 45 -16 59 0 59 C16 59 29 45 29 28Z';
  const fingers=[[-18,38,-20-5*spread,61+17*spread],[0,41,0,67+18*spread],[18,37,20+5*spread,60+18*spread]].map(([ax,ay,bx,by])=>capsule(ax!,ay!,bx!,by!,12,10.5));
  const outline=[capsule(0,-5,0,23,18,22),palm,...fingers,capsule(21*side,20,(37+5*spread)*side,34-6*spread,12,11)].join(' ');
  return {outline,crease:`M${point(15*side,24)} Q${point(10*side,33)} ${point(17*side,40)}`,shine:'M-19 10 Q-27 25 -23 38'};
}
