import {describe,it,expect,vi} from 'vitest';
import {FlameRig} from '../flame/FlameRig';
import {makeRestState} from '../character/BuzuConfig';
import * as arms from '../flame/flameArms';
import * as hands from '../flame/flameHands';

const sources=Object.values(import.meta.glob('../flame/*.vue',{query:'?raw',import:'default',eager:true})) as string[];
function instrumentedRig(){
 const names=sources.flatMap(source=>[...source.matchAll(/data-flame-part="([a-zA-Z0-9]+)"/g)].map(m=>m[1]!));
 for(const side of ['Left','Right'])for(const part of ['armBase','armBaseShape','arm','armFront','armShape','armShine','forearmShape','forearmShine','hand','handShape','handCrease','handShine','joints','jointLine','elbowJoint','wristJoint','eye','eyeClip','eyeNormal','pupil','eyeClosed','eyeHeart','brow','tear','winterSleeveBase','winterSleeve','winterSleeveShine','winterForearm','winterForearmShine','winterCuff','winterPants','winterBoot','ninjaPants','ninjaBoot','ninjaSleeveBase','ninjaSleeve','ninjaForearm','ninjaForearmShine','ninjaShoulder','ninjaCuff','scholarPants','scholarSleeveBase','scholarSleeve','scholarForearm','scholarCuff','scholarBook','scholarBookOutside','scholarBookInside','businessSleeveBase','businessSleeve','businessForearm','businessCuff','businessPants','businessShoe','businessCase','detectiveSleeveBase','detectiveSleeve','detectiveForearm','detectiveCuff','detectivePants','detectiveShoe','detectiveMagnifier','casualSleeveBase','casualSleeve','sportsSleeveBase','sportsSleeve','sportsShorts','chefSleeveBase','chefSleeve','chefPants','chefUtensil','magicianSleeveBase','magicianSleeve','magicianPants','magicianBoot','magicianStaff','explorerSleeveBase','explorerSleeve','explorerShorts','explorerShoe'])names.push(part+side);
 names.push('magicianCapeBehind','magicianCapeRear','explorerPackBehind','explorerPackRear');
 let writes=0,redundant=0;const root=new Map<string,string>();
 const node=(name:string)=>({dataset:{flamePart:name},values:new Map<string,string>(),setAttribute(key:string,value:string){writes++;if(this.values.get(key)===value)redundant++;this.values.set(key,value);}});
 const nodes=new Map(names.map(name=>[name,node(name)]));
 const svg={querySelectorAll:()=>[...nodes.values()],setAttribute(key:string,value:string){writes++;if(root.get(key)===value)redundant++;root.set(key,value);}};
 return{rig:new FlameRig(svg as unknown as SVGSVGElement),nodes,count:()=>({writes,redundant}),clear:()=>{writes=redundant=0;}};
}
describe('Flame SVG render workload',()=>{
 it('does not solve hidden arm/paw geometry and catches up on the first visible frame',()=>{
  const f=instrumentedRig(),state=makeRestState();f.rig.render(state);f.rig.setBodyVisible(false);
  const arm=vi.spyOn(arms,'flameArmGeometry'),hand=vi.spyOn(hands,'flameHandGeometry');
  try{
   f.rig.setExpression('excited',true);
   for(let i=1;i<=120;i++){state.fxPhase=i/60;state.armLeftAngle=i/10;state.pawOpenLeft=i/120;f.rig.render(state);}
   expect(arm.mock.calls.length).toBe(0);expect(hand.mock.calls.length).toBe(0);
   f.rig.setBodyVisible(true);expect(arm).toHaveBeenCalled();expect(hand).toHaveBeenCalled();
   expect(f.nodes.get('body')!.values.get('display')).toBe('inline');
  }finally{arm.mockRestore();hand.mockRestore();}
 });
 it('measures repeated and animated frame writes without browser/GPU timing assumptions',()=>{
  const f=instrumentedRig(),state=makeRestState();f.rig.setOutfit('business');f.rig.render(state);f.clear();
  f.rig.render(state);const repeated=f.count();f.clear();const start=performance.now();
  for(let i=1;i<=120;i++){state.fxPhase=i/60;state.headYaw=Math.sin(i/30)*12;f.rig.render(state);}
  const animated=f.count();console.log('FLAME_RENDER_WORKLOAD',JSON.stringify({repeated,animated,frames:120,cpuMs:Math.round(performance.now()-start)}));
  expect(repeated).toEqual({writes:0,redundant:0});
  expect(animated.redundant).toBe(0);expect(animated.writes).toBeGreaterThan(0);
  // Previous baseline: 59,880 writes over these same 120 animated frames.
  expect(animated.writes).toBeLessThan(59880*.25);
 });
 it('culls inactive layers while restoring selected clothes, effects and head-only visibility independently',()=>{
  const f=instrumentedRig(),state=makeRestState(),value=(part:string,key:string)=>f.nodes.get(part)!.values.get(key);
  f.rig.setOutfit('business');f.rig.render(state);
  expect(value('winterSleeveLeft','display')).toBe('none');expect(value('businessSleeveLeft','display')).toBe('inline');
  expect(value('sleep','display')).toBe('none');f.rig.setExpression('sleepy',true);
  expect(value('sleep','display')).toBe('inline');
  f.rig.setBodyVisible(false);expect(value('body','display')).toBe('none');expect(value('faceHandOverlay','display')).toBe('none');
  f.rig.setExpression('happy',true);expect(value('faceHandOverlay','display')).toBe('none');
  f.rig.setOutfit('winter'); // Hidden sleeves are refreshed lazily on reveal.
  f.rig.setBodyVisible(true);expect(value('winterSleeveLeft','display')).toBe('inline');expect(value('businessSleeveLeft','display')).toBe('none');expect(value('body','display')).toBe('inline');expect(value('faceHandOverlay','display')).toBe('inline');
  f.rig.setExpression('neutral',true);expect(value('sleep','display')).toBe('none');
 });
});
