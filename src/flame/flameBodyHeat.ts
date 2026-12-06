import {clamp} from './flameDesign';

const skin=['#fff6df','#ffecd7','#ffe0e9','#c6a0ee'];
const limb=['#dba9ef','#ffe4e8','#fff1d5','#ffe6d8','#e8b8e9'];
const hotSkin=['#ffa696','#ff7c79','#ed5a70','#b74870'];
const hotLimb=['#b34b73','#ff8a88','#ffa18e','#ff7875','#db5877'];
const mix=(from:string,to:string,t:number)=>'#'+[1,3,5].map(i=>Math.round(parseInt(from.slice(i,i+2),16)*(1-t)+parseInt(to.slice(i,i+2),16)*t).toString(16).padStart(2,'0')).join('');

/** A subdued warm flush across the body; the face remains the hottest area. */
export function flameBodyHeat(heat:number){
  const t=clamp(heat,0,1)*.40;
  return {Skin:skin.map((color,i)=>mix(color,hotSkin[i]!,t)),Limb:limb.map((color,i)=>mix(color,hotLimb[i]!,t))};
}
