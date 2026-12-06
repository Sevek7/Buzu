import contour from './frontHeadContour.json';
type Point=readonly number[];
const endpoints=[contour.first,...contour.segments.map(segment=>segment[2]!)];
const distances=[0];
for(let i=1;i<endpoints.length;i++)distances.push(distances[i-1]!+Math.hypot(endpoints[i]![0]!-endpoints[i-1]![0]!,endpoints[i]![1]!-endpoints[i-1]![1]!));
const total=distances.at(-1)!;
let top=0,bottom=0;
for(let i=1;i<endpoints.length-1;i++){
  if(endpoints[i]![1]!<endpoints[top]![1]!)top=i;
  if(endpoints[i]![1]!>endpoints[bottom]![1]!)bottom=i;
}
const bottomDistance=(distances[bottom]!-distances[top]!+total)%total;
function angleAt(index:number){const distance=(distances[index]!-distances[top]!+total)%total;return distance<=bottomDistance?distance/bottomDistance*Math.PI:Math.PI+(distance-bottomDistance)/(total-bottomDistance)*Math.PI;}
function profile(angle:number){const sin=Math.sin(angle),cos=Math.cos(angle),height=(1+cos)/2;return [400+200*sin-25*height*height,305-250*cos];}
function tangent(angle:number){return [200*Math.cos(angle)+25*(1+Math.cos(angle))/2*Math.sin(angle),250*Math.sin(angle)];}

/** Same path topology as Front, with a full oval side volume and a foreshortened curl. */
const profileContour={
  first:profile(angleAt(0)),
  segments:contour.segments.map((_segment,index)=>{
    const startAngle=angleAt(index);let endAngle=angleAt(index+1);if(endAngle<startAngle)endAngle+=Math.PI*2;
    const start=profile(startAngle),end=profile(endAngle),a=tangent(startAngle),b=tangent(endAngle),handle=(endAngle-startAngle)/3;
    return [[start[0]!+a[0]!*handle,start[1]!+a[1]!*handle],[end[0]!-b[0]!*handle,end[1]!-b[1]!*handle],end];
  }),
};

export const smallCurlTip=[400+(161-(contour.bounds.left+contour.bounds.right)/2)*contour.scale,555+(219-contour.bounds.bottom)*contour.scale];
let smallCurlIndex=0;
for(let i=1;i<contour.segments.length;i++){
  const point=contour.segments[i]![2]!,previous=contour.segments[smallCurlIndex]![2]!;
  if(Math.hypot(point[0]!-smallCurlTip[0]!,point[1]!-smallCurlTip[1]!)<Math.hypot(previous[0]!-smallCurlTip[0]!,previous[1]!-smallCurlTip[1]!))smallCurlIndex=i;
}
const sideAnchor=profileContour.segments[smallCurlIndex]![2]!;
export const sideCurlTip=[sideAnchor[0]!-15,sideAnchor[1]!-9];
export function curlRigidity(point:Point){const distance=Math.hypot(point[0]!-smallCurlTip[0]!,point[1]!-smallCurlTip[1]!),t=Math.max(0,Math.min(1,(distance-42)/43));return 1-t*t*(3-2*t);}
function preserveSideCurl(front:Point,profile:Point){
  const weight=curlRigidity(front),x=sideCurlTip[0]!+(front[1]!-smallCurlTip[1]!)*.8,y=sideCurlTip[1]!-(front[0]!-smallCurlTip[0]!)*.8;
  return [profile[0]!+(x-profile[0]!)*weight,profile[1]!+(y-profile[1]!)*weight];
}
/** Retain the little pointed tongue in profile instead of morphing it into the oval. */
export const sideFlameContour={
  first:preserveSideCurl(contour.first,profileContour.first),
  segments:profileContour.segments.map((segment,index)=>segment.map((point,control)=>preserveSideCurl(contour.segments[index]![control]!,point))),
};

export function flameViewProjection(angle:number){
  const radians=(Number.isFinite(angle)?angle:0)*Math.PI/180,c=Math.cos(radians),s=Math.sin(radians);
  return {front:c*Math.abs(c),side:s*Math.abs(s),sideBlend:s*s};
}

/** Preserve skull volume during small tracking turns. The signed front/profile
 * morph otherwise cancels their widths on one side of a selected view. */
export function flameTrackingVolume(viewAngle:number,yaw:number){
  const ratio=400/((contour.bounds.right-contour.bounds.left)*contour.scale);
  const volume=(angle:number)=>{
    const {front,side}=flameViewProjection(angle),expected=Math.abs(front)+ratio*Math.abs(side),projected=Math.abs(front+ratio*side);
    return Math.min(1.25,expected/Math.max(.1,projected));
  };
  return volume(viewAngle+yaw)/volume(viewAngle);
}

/** Paint uses a rounded surface depth; the outline uses the matching side contour. */
export function flameSurfaceDepth(point:Point){
  const x=point[0]!,y=point[1]!,height=Math.max(0,Math.min(1,(335-y)/280));
  const radius=225*Math.sqrt(Math.max(.04,1-((y-330)/290)**2));
  return [400+100*Math.sqrt(Math.max(0,1-((x-400)/radius)**2))-25*height*height,y];
}
