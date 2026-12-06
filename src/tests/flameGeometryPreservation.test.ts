import {describe,it,expect} from 'vitest';
import {flameHeadGeometry} from '../flame/flameDesign';
// @ts-expect-error Test-only Node built-in.
import {createHash} from 'node:crypto';
// @ts-expect-error Test-only Node built-in.
import {readFileSync,writeFileSync} from 'node:fs';
// @ts-expect-error Test-only Node built-in.
import process from 'node:process';

const path='src/tests/fixtures/flame-geometry-baseline.json';
const samples:Array<{angle:number;time:number;strength:number;reduced:boolean;sha256:string}>=[];
for(const angle of [-180,-90,-40,-18,0,18,40,90,135,180,270])for(const time of [0,.01,.5,1,3.2,12.345])for(const strength of [0,.65,1,1.5])for(const reduced of [false,true]){
 const geometry=flameHeadGeometry(time,reduced,strength,angle),sha256=createHash('sha256').update(JSON.stringify(geometry)).digest('hex');samples.push({angle,time,strength,reduced,sha256});
}
if(process.env.BUZU_CAPTURE_GEOMETRY==='1')writeFileSync(path,JSON.stringify({checkpoint:'6a81ad1',samples},null,2)+'\n');
describe('approved flame geometry preservation',()=>{
 it('matches the exact pre-optimization geometry across 528 time/view/strength/reduced-motion samples',()=>{
  const expected=JSON.parse(readFileSync(path,'utf8'));expect(samples).toEqual(expected.samples);
 });
});
