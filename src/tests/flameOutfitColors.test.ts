import {describe,expect,it} from 'vitest';
import {createSSRApp} from 'vue';
import {renderToString} from 'vue/server-renderer';
import FlameRenderer from '../flame/FlameRenderer.vue';
import {FlameOutfitColors,outfitMaterialRules,tintClothPaint,validOutfitColor} from '../flame/flameOutfitColors';
import type {FlameOutfit} from '../flame/flameOutfit';

// Minimal paint surface: tests use the same id/part selectors as the real SVG.
class PaintNode{
 styles=new Map<string,string>();
 writes=0;
 style={getPropertyValue:(key:string)=>this.styles.get(key)??'',getPropertyPriority:()=>'',setProperty:(key:string,value:string)=>{this.writes++;this.styles.set(key,value);},removeProperty:(key:string)=>{this.writes++;this.styles.delete(key);}};
 constructor(public attrs:Record<string,string>,public parent?:PaintNode){}
 getAttribute(key:string){return this.attrs[key]??null;}
 closest(selectors:string):PaintNode|null{
  for(let node:PaintNode|undefined=this;node;node=node.parent){
   if(selectors.split(',').some(selector=>{
    if(selector.startsWith('#'))return node!.attrs.id===selector.slice(1);
    const match=selector.match(/^\[data-flame-part(\^?)="([^"]+)"\]$/);
    return match?match[1]?node!.attrs['data-flame-part']?.startsWith(match[2]!):node!.attrs['data-flame-part']===match[2]:false;
   }))return node;
  }return null;
 }
}
function fixture(){
 const nodes:PaintNode[]=[];
 const add=(attrs:Record<string,string>,parent?:PaintNode)=>{const node=new PaintNode(attrs,parent);nodes.push(node);return node;};
 const svg={querySelectorAll:()=>nodes.filter(node=>['fill','stroke','stop-color'].some(key=>key in node.attrs))} as unknown as SVGSVGElement;
 return {add,svg};
}

describe('outfit fabric palettes',()=>{
 it('does not rewrite the same palette or default styles repeatedly',()=>{
  const {add,svg}=fixture(),gradient=add({id:'f-ninja-cloth'}),surface=add({'stop-color':'#76508e'},gradient),paint=new FlameOutfitColors(svg);
  paint.set('ninja','#ABCDEF');const first=surface.styles.get('stop-color');expect(surface.writes).toBe(1);
  for(let i=0;i<10;i++)paint.set('ninja','#abcdef');expect(surface.writes).toBe(1);expect(surface.styles.get('stop-color')).toBe(first);
  paint.set('ninja',null);expect(surface.writes).toBe(2);paint.set('ninja',null);expect(surface.writes).toBe(2);
 });
 it('keeps readable shadow and highlight separation even for black or white cloth',()=>{
  const lightness=(hex:string)=>[1,3,5].map(i=>parseInt(hex.slice(i,i+2),16)).reduce((a,b)=>a+b,0);
  for(const base of ['#24262c','#e1ded8','#b83b49','#3566ae']){
   const shades=['#281b35','#76508e','#c77be6'].map(source=>tintClothPaint(source,base));
   expect(new Set(shades).size).toBe(3);expect(lightness(shades[0]!)).toBeLessThan(lightness(shades[1]!));expect(lightness(shades[1]!)).toBeLessThan(lightness(shades[2]!));
  }
  for(const invalid of ['red','#fff','url(#f-gold)','var(--color)',null])expect(validOutfitColor(invalid)).toBe(false);
 });
 it('tints Ninja cloth and masks while protecting gold, metal, skin and eye paint',()=>{
  const {add,svg}=fixture(),cloth=add({'data-flame-part':'ninjaTorso'}),mask=add({'data-flame-part':'ninjaMaskSurface'}),plate=add({'data-flame-part':'ninjaHeadPlate'});
  const surface=add({fill:'#34243f',stroke:'#79538c'},cloth),maskPaint=add({fill:'#9849bc'},mask),gold=add({stroke:'#d6af5a'},cloth),metal=add({fill:'#e9dbe5'},plate),skin=add({fill:'#fff5e0'}),eye=add({fill:'#6a2eff'});
  const paint=new FlameOutfitColors(svg);paint.set('ninja','#24262c');
  expect(surface.styles.get('fill')).toBe(tintClothPaint('#34243f','#24262c'));expect(maskPaint.styles.has('fill')).toBe(true);
  for(const node of [gold,metal,skin,eye])expect(node.styles.size).toBe(0);
 });
 it('always starts from original paint, resets exactly and isolates each outfit',()=>{
  const {add,svg}=fixture(),ninjaGradient=add({id:'f-ninja-cloth'}),sportsGradient=add({id:'f-sports-jersey'});
  const ninja=add({'stop-color':'#76508e'},ninjaGradient),sports=add({'stop-color':'#ed429b'},sportsGradient);
  ninja.styles.set('stop-color','#876599');
  const paint=new FlameOutfitColors(svg);paint.set('ninja','#24262c');paint.set('sports','#3566ae');const sportsColor=sports.styles.get('stop-color');
  paint.set('ninja','#b83b49');expect(ninja.styles.get('stop-color')).toBe(tintClothPaint('#76508e','#b83b49'));
  paint.set('ninja',null);expect(ninja.styles.get('stop-color')).toBe('#876599');expect(sports.styles.get('stop-color')).toBe(sportsColor);
  paint.set('sports',null);expect(sports.styles.size).toBe(0);expect(sports.getAttribute('stop-color')).toBe('#ed429b');
 });
 it('covers the real gradient materials in every existing clothed outfit, excluding shared gold and glass',async()=>{
  const source=await renderToString(createSSRApp(FlameRenderer)),{add,svg}=fixture();
  for(const [outfit,rule] of Object.entries(outfitMaterialRules))for(const id of rule.gradients){
   expect(source).toContain(`id="${id}"`);expect(id).not.toMatch(/gold|glass|lens|pages|skin|limb/);
   const gradient=add({id});add({'stop-color':'#84629c'},gradient);
  }
  const paints=new FlameOutfitColors(svg);
  for(const outfit of Object.keys(outfitMaterialRules) as FlameOutfit[]){paints.set(outfit,'#416c53');paints.set(outfit,null);}
 });
});
