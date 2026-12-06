import frontContour from './frontHeadContour.json';
import {flamePerformanceNames,flamePerformances,type FlamePerformanceName} from './flamePerformances';
import {flameHandGeometry} from './flameHands';
import {sideFlameContour,flameViewProjection,flameSurfaceDepth,smallCurlTip,sideCurlTip,curlRigidity} from './flamePerspective';
export const flameBaseExpressions=['neutral','happy','grin','excited','laugh','love','surprised','curious','thinking','proud','sad','worried','grumpy','sleepy'] as const;
export const flameExpressions=[...flameBaseExpressions,...flamePerformanceNames] as const;
export type FlameExpression=typeof flameExpressions[number];
export const expressionLabels:Record<FlameExpression,string>={neutral:'هادئ',happy:'سعيد',grin:'ابتسامة عريضة',excited:'متحمس',laugh:'بيضحك',love:'حب',surprised:'متفاجئ',curious:'فضولي',thinking:'بيفكّر',proud:'فخور',sad:'حزين',worried:'قلقان',grumpy:'متضايق',sleepy:'نعسان',...Object.fromEntries(flamePerformanceNames.map(name=>[name,flamePerformances[name].label])) as Record<FlamePerformanceName,string>};
export const flameViews=[{angle:0,label:'أمامي'},{angle:40,label:'ثلاثة أرباع'},{angle:90,label:'جانبي'},{angle:180,label:'خلفي'},{angle:270,label:'الجانب الآخر'}] as const;
export const palette=['#FFF5F3','#FFEBFF','#E7D6FF','#C9A7FF','#9B6BFF','#6A2EFF','#FFC83D'] as const;
type BendPoint={x:number;y:number;height:number;weight:number;phase:number;rest:number;verticalRest:number};
type FlameSample={front:BendPoint;side:BendPoint;rigidity:number;stamp:number;value:string};
const prepareBend=(x:number,y:number):BendPoint=>{
  const height=Math.min(1,Math.max(0,(335-y)/280)),weight=height*height*(3-2*height),phase=-height*1.8+(x-400)/260*.45;
  return{x,y,height,weight,phase,rest:18*Math.sin(phase)+7*Math.sin(-height*3),verticalRest:5*Math.sin(-height*.7)};
};
const prepareSample=(x:number,y:number,profile=flameSurfaceDepth([x,y])):FlameSample=>({front:prepareBend(x,y),side:prepareBend(profile[0]!,profile[1]!),rigidity:curlRigidity([x,y]),stamp:-1,value:''});
const contourStart=prepareSample(frontContour.first[0]!,frontContour.first[1]!,sideFlameContour.first);
const contourSamples=frontContour.segments.map((segment,index)=>segment.map((point,control)=>prepareSample(point[0]!,point[1]!,sideFlameContour.segments[index]![control]!)));
const imagePoint=(x:number,y:number)=>prepareSample(400+(x-(frontContour.bounds.left+frontContour.bounds.right)/2)*frontContour.scale,555+(y-frontContour.bounds.bottom)*frontContour.scale);
const paintSamples=new Map([
  [181,140],[232,147],[258,205],[224,251],[203,278],[147,290],[123,320],[93,351],[90,402],[123,433],[149,463],[184,477],[225,480],[142,480],[97,449],[79,387],[63,331],[79,288],[127,258],[127,240],[143,225],[161,219],[147,235],[150,248],[166,242],[208,226],[225,182],[198,154],[190,146],[186,143],[190,142],[248,146],[299,193],[321,242],[157,222],[143,240],[153,250],[168,244],[194,235],[211,216],[214,193],[132,269],[154,250],[198,249],[217,213],[237,178],[214,151],[190,144],
].map(([x,y])=>[`${x} ${y}`,imagePoint(x!,y!)]));
const gradientSamples=[prepareSample(265,250),prepareSample(365,55)];
const frontTip=prepareBend(smallCurlTip[0]!,smallCurlTip[1]!),sideTip=prepareBend(sideCurlTip[0]!,sideCurlTip[1]!);
let geometryStamp=0;
/** Contour traced from the supplied Front image; no imposed circle or shield. */
export function flameHeadGeometry(time=0,reduced=false,strength=1,angle=0){
  const t=Number.isFinite(time)&&!reduced?time:0;
  const intensity=reduced?0:Math.max(0,Math.min(1.5,Number.isFinite(strength)?strength:1));
  const view=flameViewProjection(angle);
  const decay=Math.exp(-t*2),stamp=++geometryStamp,front=[0,0],side=[0,0];
  const bend=(point:BendPoint,out:number[])=>{
    const {x,y,height,weight:w,phase}=point;
    // Visible flowing curls, with separate phase across the crown and a fixed face.
    const sway=18*Math.sin(t*1.75+phase)+7*Math.sin(t*2.8-height*3);
    const dx=(sway-point.rest*decay)*w*intensity,dy=(5*Math.sin(t*2.05-height*.7)+2*Math.sin(t*3.1)-point.verticalRest*decay)*w*intensity;
    out[0]=x+dx;out[1]=y+dy;
  };
  bend(frontTip,front);const frontTipX=front[0]!,frontTipY=front[1]!;
  bend(sideTip,side);const sideTipX=side[0]!,sideTipY=side[1]!;
  const p=(sample:FlameSample)=>{
    if(sample.stamp===stamp)return sample.value;
    const {x,y}=sample.front,profile=sample.side,rigidity=sample.rigidity;
    bend(sample.front,front);bend(profile,side);
    // The small tongue rides the wave as one shape; its two edges cannot flatten apart.
    front[0]!+=(x+frontTipX-smallCurlTip[0]!-front[0]!)*rigidity;
    front[1]!+=(y+frontTipY-smallCurlTip[1]!-front[1]!)*rigidity;
    side[0]!+=(profile.x+sideTipX-sideCurlTip[0]!-side[0]!)*rigidity;
    side[1]!+=(profile.y+sideTipY-sideCurlTip[1]!-side[1]!)*rigidity;
    sample.stamp=stamp;sample.value=`${Math.round((400+(front[0]!-400)*view.front+(side[0]!-400)*view.side)*100)/100} ${Math.round((front[1]!*(1-view.sideBlend)+side[1]!*view.sideBlend)*100)/100}`;return sample.value;
  };
  // Only the two moving light positions need fresh surface metadata. Static
  // contour/paint points are prepared once, never in an unbounded cache.
  const q=(x:number,y:number)=>p(paintSamples.get(`${x} ${y}`)??imagePoint(x,y));
  let outline=`M${p(contourStart)} `;
  for(let i=0;i<contourSamples.length;i++){const segment=contourSamples[i]!;if(i)outline+=' ';outline+=`C${p(segment[0]!)} ${p(segment[1]!)} ${p(segment[2]!)}`;}
  outline+='Z';
  return {
    outline,
    sweep:`M${q(181,140)} C${q(232,147)} ${q(258,205)} ${q(224,251)} C${q(203,278)} ${q(147,290)} ${q(123,320)} C${q(93,351)} ${q(90,402)} ${q(123,433)} C${q(149,463)} ${q(184,477)} ${q(225,480)} C${q(142,480)} ${q(97,449)} ${q(79,387)} C${q(63,331)} ${q(79,288)} ${q(127,258)} C${q(127,240)} ${q(143,225)} ${q(161,219)} C${q(147,235)} ${q(150,248)} ${q(166,242)} C${q(208,226)} ${q(225,182)} ${q(198,154)} C${q(190,146)} ${q(186,143)} ${q(181,140)}Z`,
    highlight:`M${q(190,142)} C${q(248,146)} ${q(299,193)} ${q(321,242)}`,
    curl:`M${q(157,222)} C${q(143,240)} ${q(153,250)} ${q(168,244)} C${q(194,235)} ${q(211,216)} ${q(214,193)}`,
    flow:`M${q(132,269)} C${q(154,250)} ${q(198,249)} ${q(217,213)} C${q(237,178)} ${q(214,151)} ${q(190,144)}`,
    flowGradient:[p(gradientSamples[0]!),p(gradientSamples[1]!)],
    glow:.18+intensity*(.07+.06*Math.sin(t*1.7)),
    flowOpacity:.13+intensity*(.10+.07*Math.sin(t*1.7-.7)),
    currents:[0,.5].map(offset=>{const u=((t/3.2+offset)%1+1)%1;return {position:q(143+72*Math.sin(u*Math.PI*.72),280-132*u),opacity:intensity*Math.sin(u*Math.PI)**2*.27};}),
  };
}
export const headOutline=flameHeadGeometry().outline;
export const capeOutline='M322 552 C278 585 238 672 211 745 C186 815 154 861 151 904 Q178 873 211 882 Q252 884 281 910 Q312 934 344 917 Q378 906 403 933 Q427 912 464 928 Q503 947 535 918 Q569 884 605 887 Q635 882 658 908 C648 861 616 811 594 744 C564 664 526 586 476 552Z';
export const capeHem='M151 904 Q178 873 211 882 Q252 884 281 910 Q312 934 344 917 Q378 906 403 933 Q427 912 464 928 Q503 947 535 918 Q569 884 605 887 Q635 882 658 908 L652 929 Q624 907 604 910 Q566 909 548 937 Q508 970 463 951 Q433 938 404 956 Q378 934 349 941 Q306 956 270 932 Q242 908 211 907 Q176 898 151 925Z';
export const starOutline='M0 -55 L14 -15 L48 0 L14 15 L0 55 L-14 15 L-48 0 L-14 -15Z';
export const torsoOutline='M346 549 C312 553 284 581 278 628 C269 685 266 760 262 821 C258 869 282 898 326 904 C370 911 430 911 474 904 C518 898 542 869 538 821 C534 760 531 685 522 628 C516 581 488 553 454 549Z';
export const armOutline='M-22 -14 C-45 -8 -56 20 -68 55 C-87 109 -108 177 -115 217 C-120 241 -105 258 -86 252 C-66 246 -62 226 -54 202 L-8 86 C7 46 22 13 9 -6 C1 -18 -10 -20 -22 -14Z';
export const handOutline=flameHandGeometry().outline;
export const clamp=(n:number,a:number,b:number)=>Math.max(a,Math.min(b,Number.isFinite(n)?n:0));
export const smooth=(a:number,b:number,n:number)=>{const t=clamp((n-a)/(b-a),0,1);return t*t*(3-2*t);};
export interface FlameFace extends Record<FlamePerformanceName,number>{open:number;grin:number;joy:number;mouth:number;round:number;smile:number;brow:number;tilt:number;heat:number;love:number;tear:number;question:number;sleep:number;excited:number;thinking:number;worry:number}
const base:FlameFace={...Object.fromEntries(flamePerformanceNames.map(name=>[name,0])) as Record<FlamePerformanceName,number>,open:1,grin:0,joy:0,mouth:0,round:0,smile:.65,brow:0,tilt:0,heat:0,love:0,tear:0,question:0,sleep:0,excited:0,thinking:0,worry:0};
export const facePoses:Record<FlameExpression,FlameFace>={
  ...Object.fromEntries(flamePerformanceNames.map(name=>[name,{...base,...flamePerformances[name].face,[name]:1}])) as Record<FlamePerformanceName,FlameFace>,
  neutral:{...base},grin:{...base,open:0,joy:1,mouth:.68,smile:1,grin:1},happy:{...base,open:0,joy:1,mouth:.77},excited:{...base,open:1.08,mouth:.86,excited:1,tilt:-2},laugh:{...base,open:0,joy:1,mouth:.95,tilt:4,excited:.4},
  love:{...base,open:1.03,mouth:.45,love:1,tilt:-4},surprised:{...base,open:1.1,mouth:.8,round:1,brow:-7,excited:.7},curious:{...base,open:1.02,mouth:.36,round:1,tilt:-7,question:1,brow:-5},
  thinking:{...base,open:.96,mouth:0,smile:.08,brow:0,tilt:3,thinking:1},proud:{...base,open:0,joy:1,mouth:0,smile:1,tilt:-3,excited:.22},
  sad:{...base,open:.73,mouth:0,smile:-1,brow:-10,tilt:5,tear:1},worried:{...base,open:.96,mouth:.5,round:.8,smile:-.8,brow:-8,tilt:-3,worry:1},
  grumpy:{...base,open:.73,mouth:0,smile:-1,brow:13,heat:1,tilt:-3},sleepy:{...base,open:0,mouth:0,round:1,smile:.2,tilt:7,sleep:1},
};
/** Repeating tear performance on the existing shared clock, with no timer. */
export function flameTearPose(time:number,right=false,reduced=false){
  if(reduced)return {y:72,opacity:1,scale:.9};
  const phase=(((Number.isFinite(time)?time:0)/1.85+(right?.42:0))%1+1)%1;
  const fall=clamp((phase-.12)/.88,0,1);
  return {y:72+72*fall*fall,opacity:smooth(0,.12,phase)*(1-smooth(.65,1,phase)),scale:.7+.3*smooth(0,.15,phase)};
}
export function projectFace(angle:number){const rad=angle*Math.PI/180,c=Math.cos(rad),s=Math.sin(rad);return {cos:c,sin:s,visibility:smooth(-.4,-.04,c),x:400+s*148,spread:98*c,eyeWidth:1-.57*Math.abs(s),nearEyeWidth:1-.57*Math.abs(s)**3,farEyeWidth:1-.9*Math.abs(s)**.8,leftVisibility:1-smooth(.82,.995,-s),rightVisibility:1-smooth(.82,.995,s),bodyWidth:.67+.33*Math.abs(c),headWidth:.82+.18*Math.abs(c)};}
