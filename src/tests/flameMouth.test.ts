import {describe,it,expect} from 'vitest';
import {flameMouthGeometry} from '../flame/flameMouth';
import {facePoses} from '../flame/flameDesign';

const numbers=(path:string)=>path.match(/-?\d+(?:\.\d+)?/g)!.map(Number);
describe('continuous flame mouth closure',()=>{
  it('whistles through a small pursed aperture with no tongue and a continuous return to neutral',()=>{
    const whistle=flameMouthGeometry(facePoses.whistle,.25),p=numbers(whistle.outline);
    expect(whistle.tongue.opacity).toBe(0);expect(whistle.openVisible).toBe(true);
    const xs=p.filter((_,i)=>i%2===0),ys=p.filter((_,i)=>i%2===1);
    expect(Math.max(...xs)-Math.min(...xs)).toBeLessThan(30);expect(Math.max(...ys)-Math.min(...ys)).toBeLessThan(35);
    expect(whistle.outline).not.toBe(flameMouthGeometry(facePoses.kiss,.16).outline);
    let previous=numbers(flameMouthGeometry(facePoses.neutral,0).outline);
    for(let frame=1;frame<=240;frame++){
      const t=frame<=120?frame/120:(240-frame)/120,f={...facePoses.neutral,whistle:t,mouth:.25*t,round:t,smile:.65*(1-t)+.12*t};
      const shape=flameMouthGeometry(f,f.mouth),next=numbers(shape.outline);
      expect(Math.max(...next.map((v,i)=>Math.abs(v-previous[i]!)))).toBeLessThan(3);previous=next;
    }
  });
  it('forms a closed puckered kiss without a tongue or an open laughing cavity',()=>{
    const kiss=flameMouthGeometry(facePoses.kiss,.16),p=numbers(kiss.outline);
    expect(kiss.tongue.opacity).toBe(0);expect(kiss.strokeWidth).toBe(5.5);
    // Both halves of the outline retrace the same two lip curves.
    for(const [a,b] of [[0,12],[1,11],[2,10],[3,9],[4,8],[5,7]]){
      expect(p.slice(a!*2,a!*2+2)).toEqual(p.slice(b!*2,b!*2+2));
    }
    expect(kiss.outline).not.toBe(flameMouthGeometry({...facePoses.kiss,kiss:0},.16).outline);
    expect(flameMouthGeometry(facePoses.kiss,.16,1).outline).not.toBe(kiss.outline);
  });
  it('keeps pucker entry and recovery continuous on the existing single aperture',()=>{
    let previous=numbers(flameMouthGeometry(facePoses.neutral,0).outline);
    for(let frame=1;frame<=240;frame++){
      const t=frame<=120?frame/120:(240-frame)/120,f={...facePoses.neutral,kiss:t,mouth:.16*t,round:t,smile:.65*(1-t)};
      const next=numbers(flameMouthGeometry(f,f.mouth).outline);
      expect(Math.max(...next.map((v,i)=>Math.abs(v-previous[i]!)))).toBeLessThan(3);previous=next;
    }
    expect(flameMouthGeometry(facePoses.neutral,0).tongue.opacity).toBe(0);
  });
  it('contracts both edges onto the actual closed lip curve',()=>{
    for(const f of Object.values(facePoses)){
      const shape=flameMouthGeometry(f,0),p=numbers(shape.outline),lip=numbers(shape.closed);
      const q=(t:number,axis:number)=>(1-t)**2*lip[axis]!+2*(1-t)*t*lip[axis+2]!+t*t*lip[axis+4]!;
      const segment=(start:number,t:number,axis:number)=>(1-t)**3*p[start*2+axis]!+3*(1-t)**2*t*p[(start+1)*2+axis]!+3*(1-t)*t*t*p[(start+2)*2+axis]!+t**3*p[(start+3)*2+axis]!;
      for(let k=0;k<4;k++)for(let i=0;i<=20;i++)for(let axis=0;axis<2;axis++){
        const t=i/20,along=k<2?(k+t)/2:1-(k-2+t)/2;
        expect(Math.abs(segment(k*3,t,axis)-q(along,axis))).toBeLessThan(.015);
      }
      expect(shape.openVisible).toBe(false);expect(shape.tongue.opacity).toBe(0);
      expect(shape.stroke).toBe('#4d2035');expect(shape.strokeWidth).toBe(shape.lipStroke);
    }
  });
  it('morphs continuously near closure and removes the tongue before the lip handover',()=>{
    for(const f of Object.values(facePoses)){
      let previous=numbers(flameMouthGeometry(f,0).outline);
      for(let frame=1;frame<=240;frame++){
        const amount=frame/240,shape=flameMouthGeometry(f,amount),next=numbers(shape.outline);
        expect(Math.max(...next.map((v,i)=>Math.abs(v-previous[i]!)))).toBeLessThan(3);
        expect(shape.outline).not.toMatch(/NaN|Infinity/);expect(shape.openVisible).toBe(true);
        if(amount<=.055)expect(shape.tongue.opacity).toBe(0);
        previous=next;
      }
    }
  });
});
