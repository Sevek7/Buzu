import type {FlameOutfit} from './flameOutfit';

export const outfitBaseColors:Record<FlameOutfit,string>={cape:'#7936d4',bare:'#7936d4',casual:'#613980',sports:'#d63b91',chef:'#eee3f2',magician:'#783bd0',detective:'#ae744c',scholar:'#e8e2ed',ninja:'#42304f',winter:'#a562cd',explorer:'#4c694d',business:'#35384f'};
export const outfitColorPresets=[{label:'أسود',color:'#24262c'},{label:'أبيض',color:'#e1ded8'},{label:'أحمر',color:'#b83b49'},{label:'أزرق',color:'#3566ae'},{label:'أخضر',color:'#416c53'},{label:'بنفسجي',color:'#8352b5'},{label:'وردي',color:'#d172a2'},{label:'بني',color:'#96664b'}];
export type OutfitColors=Partial<Record<FlameOutfit,string>>;
export const validOutfitColor=(value:unknown):value is string=>typeof value==='string'&&/^#[\da-f]{6}$/i.test(value);

function hsl(hex:string){
 const [r,g,b]=[1,3,5].map(i=>parseInt(hex.slice(i,i+2),16)/255) as [number,number,number];
 const max=Math.max(r,g,b),min=Math.min(r,g,b),d=max-min,l=(max+min)/2;
 return {h:d===0?0:((max===r?(g-b)/d+(g<b?6:0):max===g?(b-r)/d+2:(r-g)/d+4)*60),s:d===0?0:d/(1-Math.abs(2*l-1)),l};
}
function hex(h:number,s:number,l:number){
 const a=s*Math.min(l,1-l),f=(n:number)=>{const k=(n+h/30)%12;return Math.round(255*(l-a*Math.max(-1,Math.min(k-3,9-k,1)))).toString(16).padStart(2,'0');};
 return `#${f(0)}${f(8)}${f(4)}`;
}
/** Derive light, mid and shadow cloth tones from the original paint, never from
 * a previous tint. Near-black retains distinct folds instead of flattening. */
export function tintClothPaint(original:string,base:string){
 const source=hsl(original),target=hsl(base);
 const l=source.l<.5?target.l*(.25+source.l*1.5):target.l+(1-target.l)*(source.l-.5)*.7;
 return hex(target.h,target.s*(.7+.3*source.s),Math.min(.97,Math.max(.025,l)));
}

type MaterialRule={gradients:string[];surfaces:string;exclude?:string;family:'violet'|'sports'|'brown'|'green'};
const parts=(...names:string[])=>names.map(name=>`[data-flame-part^="${name}"]`).join(',');
/** Explicit garment regions: props, skin, shared gold and glass are outside
 * these materials. White stripes/linings and metal badges are intentional. */
export const outfitMaterialRules:Partial<Record<FlameOutfit,MaterialRule>>={
 cape:{gradients:['f-cape','f-collar','f-collar-fold'],surfaces:'#f-cape-art,#f-collar-neck,[data-flame-part="collar"]',family:'violet'},
 casual:{gradients:['f-hoodie','f-hood-fold','f-knit','f-headphone','f-headphone-band','f-headphone-face'],surfaces:`#f-casual-sleeve-art,#f-casual-earcup,${parts('casualTorso','casualHead')}`,family:'violet'},
 sports:{gradients:['f-sports-jersey','f-sports-trim'],surfaces:`#f-sports-sleeve-art,${parts('sportsTorso','sportsShorts')}`,family:'sports'},
 chef:{gradients:['f-chef-white','f-chef-puff','f-chef-puff-seam','f-chef-purple','f-chef-pants'],surfaces:`#f-chef-sleeve-art,${parts('chefTorso','chefHat','chefPants')}`,family:'violet'},
 magician:{gradients:['f-mage-violet','f-mage-cape','f-mage-brim','f-mage-hat-brim'],surfaces:`#f-mage-sleeve,#f-mage-cape-art,${parts('magicianTorso','magicianPants','magicianBoot','magicianHat')}`,family:'violet'},
 detective:{gradients:['f-detective-coat','f-detective-lapel','f-detective-brown','f-detective-cap'],surfaces:parts('detectiveTorso','detectivePants','detectiveShoe','detectiveSleeve','detectiveForearm','detectiveCuff','detectiveHat'),family:'brown'},
 scholar:{gradients:['f-scholar-shirt','f-scholar-fold'],surfaces:parts('scholarShirt','scholarSleeve','scholarForearm','scholarCuff','scholarPants','scholarWaist'),family:'violet'},
 ninja:{gradients:['f-ninja-cloth','f-ninja-violet'],surfaces:`#f-ninja-shoulder-art,#f-ninja-knot-art,${parts('ninja')}`,exclude:parts('ninjaHeadPlate'),family:'violet'},
 winter:{gradients:['f-winter-coat','f-winter-knit','f-winter-violet'],surfaces:parts('winter'),family:'violet'},
 business:{gradients:['f-business-suit','f-business-lapel','f-business-shoe'],surfaces:parts('businessTorso','businessPants','businessShoe','businessSleeve','businessForearm'),exclude:parts('businessTie'),family:'violet'},
 explorer:{gradients:['f-explorer-green'],surfaces:`#f-explorer-sleeve,${parts('explorerTorso','explorerShorts','explorerShoe')}`,family:'green'},
};
function isFabricPaint(color:string,family:MaterialRule['family']){
 const {h,s,l}=hsl(color);
 if(l>.94)return false; // Specular glints and white embroidery remain white.
 if(family==='green')return h>=65&&h<=175;
 if(family==='brown')return h<35||h>330||(h>=230&&h<=330);
 return h>=225&&h<=(family==='sports'?350:330)||(s<.12&&l<.9);
}
type PaintSlot={element:SVGElement;property:string;original:string;style:string;priority:string};
export class FlameOutfitColors{
 private slots=new Map<FlameOutfit,PaintSlot[]>();
 private applied=new Map<FlameOutfit,string|null>();
 constructor(svg:SVGSVGElement){
  const painted=[...svg.querySelectorAll<SVGElement>('[fill],[stroke],[stop-color]')];
  for(const [outfit,rule] of Object.entries(outfitMaterialRules) as [FlameOutfit,MaterialRule][]){
   const gradientSelector=rule.gradients.map(id=>`#${id}`).join(','),slots:PaintSlot[]=[];
   for(const element of painted){
    const gradient=Boolean(element.closest(gradientSelector));
    if(!gradient&&(!element.closest(rule.surfaces)||(rule.exclude&&element.closest(rule.exclude))))continue;
    for(const property of ['fill','stroke','stop-color']){
     const original=element.getAttribute(property);
     if(!validOutfitColor(original)||(!gradient&&!isFabricPaint(original,rule.family)))continue;
     slots.push({element,property,original,style:element.style.getPropertyValue(property),priority:element.style.getPropertyPriority(property)});
    }
   }
   this.slots.set(outfit,slots);
  }
 }
 set(outfit:FlameOutfit,color:string|null){
  const normalized=validOutfitColor(color)?color.toLowerCase():null;
  if(this.applied.has(outfit)&&this.applied.get(outfit)===normalized)return;
  for(const slot of this.slots.get(outfit)??[]){
   if(validOutfitColor(color))slot.element.style.setProperty(slot.property,tintClothPaint(slot.original,color));
   else if(slot.style)slot.element.style.setProperty(slot.property,slot.style,slot.priority);
   else slot.element.style.removeProperty(slot.property);
  }
  this.applied.set(outfit,normalized);
 }
}
