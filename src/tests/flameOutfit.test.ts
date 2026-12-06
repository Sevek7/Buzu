import {describe,expect,it} from 'vitest';
import {createSSRApp} from 'vue';
import {renderToString} from 'vue/server-renderer';
import FlameRenderer from '../flame/FlameRenderer.vue';
import {flameHeadphoneBand,flameHeadphonePose} from '../flame/flameOutfit';

describe('casual outfit attachment and standalone SVG',()=>{
 it('keeps the front and back fits symmetric with matching outward swivel',()=>{
  const frontLeft=flameHeadphonePose(0,'Left'),frontRight=flameHeadphonePose(0,'Right');
  const backLeft=flameHeadphonePose(180,'Left'),backRight=flameHeadphonePose(180,'Right');
  expect(frontLeft.x+frontRight.x).toBe(800);expect(backLeft.x+backRight.x).toBeCloseTo(800);
  expect(backRight.x).toBeCloseTo(frontLeft.x);expect(backLeft.x).toBeCloseTo(frontRight.x);
  expect(backRight.y).toBe(frontLeft.y);expect(backRight.scaleX).toBeCloseTo(frontLeft.scaleX);
  expect(backRight.tilt).toBe(-frontLeft.tilt);expect(frontLeft.mountY).toBe(frontRight.mountY);
  // Ordinary head tracking in either primary view must not make a cup ghostly.
  for(const view of [0,180])for(const yaw of [-18,0,18])for(const side of ['Left','Right'] as const)expect(flameHeadphonePose(view+yaw,side).front).toBe(1);
 });
 it('keeps the band connected to the cups through a complete head turn',()=>{
  for(let angle=-180;angle<=180;angle+=5){
   const left=flameHeadphonePose(angle,'Left'),right=flameHeadphonePose(angle,'Right');
   const coords=flameHeadphoneBand(angle).match(/-?\d+(?:\.\d+)?/g)!.map(Number);
   expect(coords[0]).toBeCloseTo(left.x,1);expect(coords[1]).toBe(left.mountY);
   expect(coords.at(-2)).toBeCloseTo(right.x,1);expect(coords.at(-1)).toBe(right.mountY);
   expect(left.front+right.front).toBeGreaterThanOrEqual(1);
  }
  expect(flameHeadphonePose(90,'Left').faceWidth).toBeGreaterThan(flameHeadphonePose(0,'Left').faceWidth);
 });
 it('shows the thickness of circular cups in Front and Back, without a face-on badge',()=>{
  for(const angle of [0,180]){
   const cup=flameHeadphonePose(angle,'Left');
   expect(cup.faceWidth).toBeCloseTo(.045);expect(cup.cushionWidth).toBeCloseTo(.16);expect(cup.emblem).toBeCloseTo(0);expect(Math.abs(cup.depth)).toBeCloseTo(1);
  }
  expect(flameHeadphonePose(0,'Left').depth).toBe(-flameHeadphonePose(180,'Left').depth);
  expect(flameHeadphonePose(90,'Left').faceWidth).toBe(1);
 });
 it('renders self-contained garment and headset references with unique rig attachments',async()=>{
  const svg=await renderToString(createSSRApp(FlameRenderer));
  const ids=[...svg.matchAll(/\bid="([^"]+)"/g)].map(m=>m[1]);
  const refs=[...svg.matchAll(/(?:href="#|url\(#)([^"\)]+)/g)].map(m=>m[1]);
  expect(new Set(ids).size).toBe(ids.length);
  for(const ref of refs)expect(ids).toContain(ref);
  const parts=[...svg.matchAll(/data-flame-part="([^"]+)"/g)].map(m=>m[1]);
  expect(parts).toContain('scholarShirt');expect(parts).not.toContain('scholarCollar');expect(svg).not.toContain('f-scholar-cape-art');
  for(const side of ['Left','Right']){
   expect(svg.indexOf(`data-flame-part="businessCase${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="hand${side}"`));expect(svg.indexOf(`data-flame-part="businessCase${side}"`)).toBeLessThan(svg.indexOf(`data-flame-part="handShape${side}"`));
   expect(svg.indexOf(`data-flame-part="businessPants${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="leg${side}"`));expect(svg.indexOf(`data-flame-part="businessShoe${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="foot${side}"`));
   expect(svg.indexOf(`data-flame-part="explorerShorts${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="leg${side}"`));expect(svg.indexOf(`data-flame-part="explorerShoe${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="foot${side}"`));
   expect(svg.indexOf(`data-flame-part="winterPants${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="leg${side}"`));expect(svg.indexOf(`data-flame-part="winterPants${side}"`)).toBeLessThan(svg.indexOf(`data-flame-part="foot${side}"`));
   expect(svg.indexOf(`data-flame-part="winterCuff${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="hand${side}"`));expect(svg.indexOf(`data-flame-part="winterCuff${side}"`)).toBeLessThan(svg.indexOf(`data-flame-part="handShape${side}"`));
   expect(svg).toMatch(new RegExp(`data-flame-part="scholarBookOutside${side}" href="#f-scholar-book-outside-art"`));
   expect(svg).toMatch(new RegExp(`data-flame-part="scholarBookInside${side}" href="#f-scholar-book-pages-art"`));
  }
  expect(svg).toMatch(/data-flame-part="scholarTemples" clip-path="url\(#f-head-clip\)"[^>]*><g data-flame-part="scholarTempleSurface"/);
  expect(new Set(parts).size).toBe(parts.length);
  for(const part of ['casualTorso','casualSideDetails','casualHeadBack','casualHeadFront','casualSleeveBaseLeft','casualSleeveRight'])expect(parts).toContain(part);
  for(const side of ['Left','Right']){
   expect(svg.indexOf(`data-flame-part="ninjaPants${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="leg${side}"`));
   expect(svg.indexOf(`data-flame-part="ninjaPants${side}"`)).toBeLessThan(svg.indexOf(`data-flame-part="foot${side}"`));
   expect(svg.indexOf(`data-flame-part="ninjaCuff${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="hand${side}"`));
   expect(svg.indexOf(`data-flame-part="ninjaCuff${side}"`)).toBeLessThan(svg.indexOf(`data-flame-part="handShape${side}"`));
   expect(svg.indexOf(`data-flame-part="scholarPants${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="leg${side}"`));
   expect(svg.indexOf(`data-flame-part="scholarPants${side}"`)).toBeLessThan(svg.indexOf(`data-flame-part="foot${side}"`));
   const leg=svg.indexOf(`data-flame-part="leg${side}"`),shorts=svg.indexOf(`data-flame-part="sportsShorts${side}"`),foot=svg.indexOf(`data-flame-part="foot${side}"`);
   expect(shorts).toBeGreaterThan(leg);expect(shorts).toBeLessThan(foot);
  }
  expect(parts).toContain('sportsBall');expect(parts).toContain('sportsBackDetails');
  expect(svg.indexOf('data-flame-part="sportsBall"')).toBeLessThan(svg.indexOf('data-flame-part="root"')); // A ground prop must not jump with Buzu.
  for(const side of ['Left','Right']){
   expect(svg.indexOf(`data-flame-part="scholarBook${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="hand${side}"`));
   expect(svg.indexOf(`data-flame-part="scholarBook${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="handShine${side}"`)); // The covers naturally occlude the holding palm.
   expect(svg.indexOf(`data-flame-part="detectiveMagnifier${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="hand${side}"`));
   expect(svg.indexOf(`data-flame-part="detectiveMagnifier${side}"`)).toBeLessThan(svg.indexOf(`data-flame-part="handShape${side}"`));
   expect(svg.indexOf(`data-flame-part="detectivePants${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="leg${side}"`));
   expect(svg.indexOf(`data-flame-part="detectivePants${side}"`)).toBeLessThan(svg.indexOf(`data-flame-part="foot${side}"`));
   expect(svg.indexOf(`data-flame-part="chefUtensil${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="hand${side}"`));
   expect(svg.indexOf(`data-flame-part="chefUtensil${side}"`)).toBeLessThan(svg.indexOf(`data-flame-part="handShape${side}"`));
   expect(svg.indexOf(`data-flame-part="chefPants${side}"`)).toBeGreaterThan(svg.indexOf(`data-flame-part="leg${side}"`));
   expect(svg.indexOf(`data-flame-part="chefPants${side}"`)).toBeLessThan(svg.indexOf(`data-flame-part="foot${side}"`));
  }
  expect(svg.indexOf('data-flame-part="chefHat"')).toBeGreaterThan(svg.indexOf('data-flame-part="headAccessories"'));expect(svg.indexOf('data-flame-part="chefHat"')).toBeLessThan(svg.indexOf('data-flame-part="faceHandOverlay"'));
 });
});
