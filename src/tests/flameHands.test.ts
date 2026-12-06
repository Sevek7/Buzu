import {describe,it,expect} from 'vitest';
import {flameHandGeometry} from '../flame/flameHands';

function outlines(path:string){
  const tokens=path.match(/[MLCZ]|-?\d+(?:\.\d+)?/g)!,loops:number[][][]=[],read=()=>Number(tokens[index++]!);let index=0,points:number[][]=[],x=0,y=0;
  while(index<tokens.length){
    const command=tokens[index++];
    if(command==='M'){points=[];x=read();y=read();points.push([x,y]);}
    else if(command==='L'){x=read();y=read();points.push([x,y]);}
    else if(command==='C'){
      const ax=read(),ay=read(),bx=read(),by=read(),cx=read(),cy=read(),sx=x,sy=y;
      for(let sample=1;sample<=12;sample++){const t=sample/12,u=1-t;points.push([u*u*u*sx+3*u*u*t*ax+3*u*t*t*bx+t*t*t*cx,u*u*u*sy+3*u*u*t*ay+3*u*t*t*by+t*t*t*cy]);}
      x=cx;y=cy;
    }else if(command==='Z'){loops.push(points);}
  }
  return loops;
}
describe('soft wrist-attached cartoon hands',()=>{
  it('unites palm and fingers with consistent winding so overlaps never cut holes in the palm',()=>{
    for(const open of [0,.5,1])for(const angle of [-180,-90,0,90,180]){
      const loops=outlines(flameHandGeometry(open,angle).outline),areas=loops.map(points=>points.reduce((sum,p,i)=>{const next=points[(i+1)%points.length]!;return sum+p[0]!*next[1]!-next[0]!*p[1]!;},0));
      expect(areas.every(area=>area<0)).toBe(true);
    }
  });
  it('keeps the hand compact and rolls the thumb continuously across a turn',()=>{
    for(const open of [0,1]){
      const points=outlines(flameHandGeometry(open,0).outline).flat(),xs=points.map(p=>p[0]!),ys=points.map(p=>p[1]!);
      expect(Math.max(...xs)-Math.min(...xs)).toBeLessThan(100);expect(Math.min(...ys)).toBeLessThan(0);expect(Math.max(...ys)).toBeGreaterThan(60);
      const a=flameHandGeometry(open,89.9).outline.match(/-?\d+(?:\.\d+)?/g)!.map(Number),b=flameHandGeometry(open,90.1).outline.match(/-?\d+(?:\.\d+)?/g)!.map(Number);
      expect(Math.max(...b.map((v,i)=>Math.abs(v-a[i]!)))).toBeLessThan(.3);
    }
    expect(flameHandGeometry(NaN,Infinity).outline).not.toMatch(/NaN|Infinity/);
  });
});
