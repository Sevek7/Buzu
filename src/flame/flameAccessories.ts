import type {FlameOutfit} from './flameOutfit';
export type AccessoryChoice='default'|'none'|'headphones'|'glasses';
export const accessoryOutfits:readonly FlameOutfit[]=['bare','cape','casual','sports','scholar','business'];
export function flameAccessories(outfit:FlameOutfit,choice:AccessoryChoice='default'){
 const compatible=accessoryOutfits.includes(outfit),selected=compatible?choice:'default';
 return {compatible,headphones:selected==='headphones'||selected==='default'&&outfit==='casual',glasses:selected==='glasses'||selected==='default'&&outfit==='scholar'};
}
