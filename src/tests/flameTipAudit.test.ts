import {expect,it} from 'vitest';
import contour from '../flame/frontHeadContour.json';
import {flameHeadGeometry} from '../flame/flameDesign';
it('preserves the little curl tip angle and length throughout the wave in every preset',()=>{
 const target=[400+(161-225.5)*contour.scale,555+(219-480)*contour.scale];
 let tip=0;for(let i=1;i<contour.segments.length;i++)if(Math.hypot(contour.segments[i]![2]![0]!-target[0]!,contour.segments[i]![2]![1]!-target[1]!)<Math.hypot(contour.segments[tip]![2]![0]!-target[0]!,contour.segments[tip]![2]![1]!-target[1]!))tip=i;
 for(const angle of [0,14,40,90,180,270,320]){
  const angles:number[]=[],lengths:number[]=[];
  for(let i=0;i<300;i++){
   const coordinates=flameHeadGeometry(i/30,false,1.5,angle).outline.match(/-?\d+(?:\.\d+)?/g)!.map(Number);
   const point=(index:number)=>coordinates.slice(2+index*6+4,2+index*6+6),p=point(tip),a=point(tip-5),b=point(tip+5),u=[a[0]!-p[0]!,a[1]!-p[1]!],v=[b[0]!-p[0]!,b[1]!-p[1]!];
   angles.push(Math.acos(Math.max(-1,Math.min(1,(u[0]!*v[0]!+u[1]!*v[1]!)/(Math.hypot(...u)*Math.hypot(...v)))))*180/Math.PI);lengths.push(Math.min(Math.hypot(...u),Math.hypot(...v)));
  }
  expect(Math.max(...angles)-Math.min(...angles)).toBeLessThan(1);
  // Foreshortening may sharpen the corner; it must neither collapse nor flatten.
  expect(Math.max(...angles)).toBeLessThan(70);expect(Math.min(...angles)).toBeGreaterThan(10);
  expect(Math.min(...lengths)).toBeGreaterThan(20);expect(Math.max(...lengths)-Math.min(...lengths)).toBeLessThan(.05);
 }
});
