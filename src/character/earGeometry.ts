import { config } from './BuzuConfig';
import { clamp, smoothstep } from '../animation/easing';
import { finiteAngle, type Point } from './headPerspective';
import { clampFold, deriveEarFoldPoint, mixEarFoldPoint } from './earFoldGeometry';

/** One smooth field for every ear layer, evaluated in the approved left master space. */
export function deformEarPoint(out: Point, x: number, y: number, upper: number, curl: number, stretch: number): Point {
  upper = finiteAngle(upper, config.ears.upperLimit); curl = finiteAngle(curl, config.ears.curlLimit);
  stretch = Number.isFinite(stretch) ? clamp(stretch, 1-config.ears.stretchLimit, 1+config.ears.stretchLimit) : 1;
  // The attachment zone is stationary. Flex increases smoothly toward the upper ear.
  const weight = smoothstep((265-y)/145), scale = 1+(stretch-1)*weight;
  const dx = (x-249)/Math.sqrt(scale), dy = (y-275)*scale;
  const a = upper*Math.PI/180*weight, cos = Math.cos(a), sin = Math.sin(a);
  let px = 249+dx*cos-dy*sin, py = 275+dx*sin+dy*cos;
  // Curl stays a continuous part of the same field; no separately rotated overlay seam.
  const tipWeight = smoothstep((210-y)/85)*smoothstep((235-x)/90);
  const r = curl*Math.PI/180*tipWeight, tc = Math.cos(r), ts = Math.sin(r);
  const tx = px-158, ty = py-153;
  out.x = 158+tx*tc-ty*ts; out.y = 153+tx*ts+ty*tc;
  return out;
}

export class EarPath {
  private tokens: string[]; private output: string[]; private point = {x:0,y:0};
  private soft:Float64Array; private deep:Float64Array;
  constructor(readonly original: string, inner=false) {
    this.tokens = original.match(/[MCQLZ]|[-+]?(?:\d*\.\d+|\d+)(?:e[-+]?\d+)?/gi) ?? [];
    this.output = this.tokens.slice();
    this.soft=new Float64Array(this.tokens.length);this.deep=new Float64Array(this.tokens.length);
    for(let i=0;i<this.tokens.length;i++) {
      if(/^[MCQLZ]$/i.test(this.tokens[i]))continue;
      const x=Number(this.tokens[i]),y=Number(this.tokens[i+1]);
      deriveEarFoldPoint(this.point,x,y,.5,inner);this.soft[i]=this.point.x;this.soft[i+1]=this.point.y;
      deriveEarFoldPoint(this.point,x,y,1,inner);this.deep[i]=this.point.x;this.deep[i+1]=this.point.y;i++;
    }
  }
  at(upper: number, curl: number, stretch: number, fold=0, tip=fold): string {
    fold=clampFold(fold);tip=clampFold(tip);
    if (upper===0 && curl===0 && stretch===1 && fold===0 && tip===0) return this.original;
    for (let i=0;i<this.tokens.length;i++) {
      if (/^[MCQLZ]$/i.test(this.tokens[i])) continue;
      mixEarFoldPoint(this.point,Number(this.tokens[i]),Number(this.tokens[i+1]),this.soft[i],this.soft[i+1],this.deep[i],this.deep[i+1],fold,tip);
      deformEarPoint(this.point, this.point.x, this.point.y, upper, curl, stretch);
      this.output[i]=this.point.x.toFixed(3); this.output[i+1]=this.point.y.toFixed(3); i++;
    }
    return this.output.join(' ');
  }
}

/** Parse once, cache pose, restore exact strings at rest. Right artwork stays reflected. */
export class EarGeometry {
  private paths: Array<{node:SVGElement;path:EarPath}>;
  private upper=NaN; private curl=NaN; private stretch=NaN;
  private fold=NaN;private tip=NaN;private foldSurface:SVGElement|null;
  constructor(root:SVGElement, private sign:1|-1) {
    this.paths = Array.from(root.querySelectorAll<SVGElement>('[data-ear-path]'), node=>({node,path:new EarPath(node.getAttribute('d')!,node.getAttribute('data-ear-path')==='inner')}));
    this.foldSurface=root.querySelector?.<SVGElement>('[data-ear-fold-surface]')??null;
    if(this.foldSurface)for(const node of root.querySelectorAll<SVGElement>('[data-ear-fold-path]'))this.paths.push({node,path:new EarPath(node.getAttribute('d')!)});
  }
  render(upper:number,curl:number,stretch:number,fold=0,tip=fold): void {
    upper=finiteAngle(upper,config.ears.upperLimit)*this.sign;
    curl=finiteAngle(curl,config.ears.curlLimit)*this.sign;
    stretch=Number.isFinite(stretch)?clamp(stretch,1-config.ears.stretchLimit,1+config.ears.stretchLimit):1;
    fold=clampFold(fold);tip=clampFold(tip);
    if(fold<.00005)fold=0;if(tip<.00005)tip=0;
    if(1-fold<.00005)fold=1;if(1-tip<.00005)tip=1;
    if(Math.abs(upper)<.005) upper=0; if(Math.abs(curl)<.005) curl=0; if(Math.abs(stretch-1)<.00005) stretch=1;
    const neutral=upper===0&&curl===0&&stretch===1&&fold===0&&tip===0;
    if(upper===this.upper&&curl===this.curl&&stretch===this.stretch&&fold===this.fold&&tip===this.tip) return;
    const boundary=(fold===0&&this.fold!==0)||(fold===.5&&this.fold!==.5)||(fold===1&&this.fold!==1)||(tip===0&&this.tip!==0)||(tip===1&&this.tip!==1);
    if(!neutral&&!boundary&&Math.abs(upper-this.upper)<.02&&Math.abs(curl-this.curl)<.02&&Math.abs(stretch-this.stretch)<.0001&&Math.abs(fold-this.fold)<.0003&&Math.abs(tip-this.tip)<.0003) return;
    this.upper=upper; this.curl=curl; this.stretch=stretch;this.fold=fold;this.tip=tip;
    for(const {node,path} of this.paths) node.setAttribute('d',path.at(upper,curl,stretch,fold,tip));
    this.foldSurface?.setAttribute('opacity',`${smoothstep(fold)*.8}`);
  }
}
