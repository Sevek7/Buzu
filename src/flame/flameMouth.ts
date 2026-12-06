import {clamp,smooth,type FlameFace} from './flameDesign';

type Point=readonly [number,number];
const n=(v:number)=>Math.round(v*100)/100;
const mix=(a:number,b:number,t:number)=>a+(b-a)*t;
const color=(from:string,to:string,t:number)=>'#'+[1,3,5].map(i=>Math.round(mix(parseInt(from.slice(i,i+2),16),parseInt(to.slice(i,i+2),16),t)).toString(16).padStart(2,'0')).join('');
const midpoint=(a:Point,b:Point):Point=>[(a[0]+b[0])/2,(a[1]+b[1])/2];
const cubic=(a:Point,q:Point,b:Point):Point[]=>[
  [a[0]+(q[0]-a[0])*2/3,a[1]+(q[1]-a[1])*2/3],
  [b[0]+(q[0]-b[0])*2/3,b[1]+(q[1]-b[1])*2/3],b,
];

/** One opaque aperture contracts onto the actual lip curve. The closed stroke
 * replaces it only after closure; the two drawings never crossfade. */
export function flameMouthGeometry(f:FlameFace,opening:number,kissSend=0,whistlePulse=0){
  const amount=clamp(opening,0,1),rx=50*(1-f.round*.53),depth=(10+amount*70)*(1-f.round*.45),distress=clamp(f.tear+f.worry,0,1);
  const top=-7-f.round*26-distress*13,corner=-12+distress*9,bottom=depth*(1-distress*.65);
  const width=28-5*f.tear-10*f.thinking,lipStroke=6-.5*f.tear;
  const a:Point=[-width,-f.smile*2],q:Point=[0,f.smile*(27-8*f.tear)],b:Point=[width,-f.smile*2-3*f.thinking];
  const aq=midpoint(a,q),qb=midpoint(q,b),mid=midpoint(aq,qb);
  // Same four-cubic topology as the open silhouette, collapsed to the lip.
  const closed:Point[]=[a,...cubic(a,aq,mid),...cubic(mid,qb,b),...cubic(b,qb,mid),...cubic(mid,aq,a)];
  const opened:Point[]=[[-rx,corner],[-rx*1.04,-25-f.round*8],[-rx*.58,top],[0,top],[rx*.58,top],[rx*1.04,-25-f.round*8],[rx,corner],[rx*1.10,depth*.7],[rx*.65,depth],[0,bottom],[-rx*.65,depth],[-rx*1.10,depth*.7],[-rx,corner]];
  const blend=smooth(0,.22,amount),pucker=clamp(f.kiss,0,1)*smooth(0,.12,amount),send=clamp(kissSend,0,1);
  // A small forward-facing cartoon "3": trace the same lip curve back, leaving
  // no open cavity. Keep the topology shared with every other mouth transition.
  const kiss:Point[]=[[-10,-16],[14,-23],[22,-8],[5,0],[22,8],[14,23],[-10,16],[14,23],[22,8],[5,0],[22,-8],[14,-23],[-10,-16]];
  const whistle=clamp(f.whistle,0,1)*smooth(0,.15,amount),puff=1+whistlePulse*.055;
  const whistled:Point[]=[[-6,-5],[-6,-11],[0,-15],[7,-15],[14,-15],[19,-9],[18,-2],[20,8],[14,16],[6,16],[0,16],[-7,6],[-6,-5]];
  // Teeth are the existing aperture's material, not a second mouth overlay.
  // Matching topology lets the broad grin contract onto the same closed lip.
  const grin=clamp(f.grin,0,1)*blend;
  const grinned:Point[]=[[-82,-5],[-78,-25],[-37,-8],[0,-8],[37,-8],[78,-25],[82,-5],[91,36],[48,57],[0,57],[-48,57],[-91,36],[-82,-5]];
  const points=closed.map((p,i)=>`${n(mix(mix(mix(mix(p[0],opened[i]![0],blend),kiss[i]![0]*(1-send*.10)+send*5,pucker),whistled[i]![0]*puff,whistle),grinned[i]![0],grin))} ${n(mix(mix(mix(mix(p[1],opened[i]![1],blend),kiss[i]![1]*(1-send*.08),pucker),whistled[i]![1]/puff,whistle),grinned[i]![1],grin))}`);
  const outline=`M${points[0]} C${points.slice(1,4).join(' ')} C${points.slice(4,7).join(' ')} C${points.slice(7,10).join(' ')} C${points.slice(10,13).join(' ')}Z`;
  const openVisible=amount>.00001;
  return {outline,closed:`M${n(a[0])} ${n(a[1])} Q0 ${n(q[1])} ${n(b[0])} ${n(b[1])}`,openVisible,
    strokeWidth:mix(mix(mix(mix(lipStroke,2,blend),5.5,pucker),3.5,whistle),4,grin),lipStroke,fill:color(color(color('#4d2035','#291022',blend),'#4d2035',pucker),'#fffaf3',grin),stroke:color(color(color('#4d2035','#8c3e55',blend),'#4d2035',pucker),'#85637d',grin),
    teethOpacity:grin*smooth(.08,.35,amount),
    tongue:{cy:depth*.75,rx:rx*.72,ry:18+depth*.12,opacity:smooth(.055,.22,amount)*(1-smooth(0,.35,f.kiss+f.whistle))*(1-grin)},
  };
}
