import type { CharacterState } from './characterTypes';
import { config } from './BuzuConfig';
import { clamp,smootherstep } from '../animation/easing';
import { limbPath, footGroundOffset } from './limbGeometry';
import { EarGeometry } from './earGeometry';
import { resolvePaw,pawPoses,pawPadArtwork,plushPawPadArtwork } from './pawGeometry';
import {resolveStyleArm,handContour,parseHandStyle,type HandStyle} from './handStyles';
import { createHeadPerspective, updateHeadPerspective, featureTransform, HeadContourPath, finiteAngle, type FeaturePose } from './headPerspective';
import {EmotionalEffectsRig} from './emotionalEffectsRig';
let instance = 0;
/** SVG adapter only. All animation decisions live in AnimationController. */
export class BuzuRig {
  private parts = new Map<string, SVGElement>();
  private perspective = createHeadPerspective(); private lastYaw = NaN; private lastPitch = NaN;
  private headOutline: HeadContourPath; private headHighlights: HeadContourPath;
  private leftEar: EarGeometry; private rightEar: EarGeometry;
  private armContour={fill:'',outline:'',highlight:''};
  private armPose={shoulderX:0,shoulderY:0,handX:0,handY:0,handAngle:0,bend:0};
  private pawAppearance={...pawPoses.neutral};
  private handStyle:HandStyle='short-arms';
  private emotionalEffects=new EmotionalEffectsRig(this.parts);
  private handPaints={Left:'',Right:'',glove:'',soft:'',softPads:'',pads:''};
  private limbMarks=new Map<string,{group:SVGElement;shoulder:SVGElement;hand:SVGElement;foot:SVGElement}>();
  private headMarks: Array<{circle:Element;label:Element;key:'eyeLeft'|'eyeRight'|'nose'|'mouth'|'earLeft'|'earRight'|'forelock'|'pivot'}> = [];
  constructor(readonly svg: SVGSVGElement) {
    // Scope paint servers, clipping and accessible labels to this reusable instance.
    const prefix = `buzu-${++instance}-`;
    const ids = Array.from(svg.querySelectorAll('[id]'), el => el.id);
    for (const el of [svg, ...Array.from(svg.querySelectorAll('*'))]) {
      for (const attr of Array.from(el.attributes)) {
        let value = attr.value;
        if (attr.name === 'id') value = prefix + value;
        else if (attr.name === 'aria-labelledby') value = value.split(' ').map(id => prefix + id).join(' ');
        else for (const id of ids) value = value.replaceAll(`url(#${id})`, `url(#${prefix}${id})`);
        if (value !== attr.value) el.setAttribute(attr.name, value);
      }
    }
    svg.querySelectorAll<SVGElement>('[data-part]').forEach(el => this.parts.set(el.dataset.part!, el));
    this.handPaints.Left=this.part('armShapeLeft').getAttribute('fill')??'';
    this.handPaints.Right=this.part('armShapeRight').getAttribute('fill')??'';
    this.handPaints.glove=`url(#${this.part('glovePaint').getAttribute('id')})`;
    this.handPaints.soft=`url(#${this.part('softPawPaint').getAttribute('id')})`;
    this.handPaints.softPads=`url(#${this.part('softPadPaint').getAttribute('id')})`;
    this.handPaints.pads=this.part('pawPadsLeft').getAttribute('fill')??'';
    this.leftEar = new EarGeometry(this.part('earLeft'), 1);
    this.rightEar = new EarGeometry(this.part('earRight'), -1);
    this.headOutline = new HeadContourPath(this.part('headBase').getAttribute('d')!);
    this.headHighlights = new HeadContourPath(this.part('headHighlight').getAttribute('d')!);
    const debug = this.part('debug');
    for (const [label, [x, y]] of Object.entries(config.pivots)) {
      const g = document.createElementNS('http://www.w3.org/2000/svg', 'g');
      const circle = document.createElementNS(g.namespaceURI, 'circle');
      circle.setAttribute('cx', `${x}`); circle.setAttribute('cy', `${y}`); circle.setAttribute('r', '4');
      circle.setAttribute('fill', '#31a19a'); circle.setAttribute('stroke', 'white');
      const text = document.createElementNS(g.namespaceURI, 'text');
      text.setAttribute('x', `${x + 7}`); text.setAttribute('y', `${y - 7}`);
      text.setAttribute('fill', '#34706b'); text.setAttribute('font-size', '9'); text.textContent = label;
      g.append(circle, text); debug.append(g);
    }
    const headDebug=this.part('headDebug');
    for(const key of ['eyeLeft','eyeRight','nose','mouth','earLeft','earRight','forelock','pivot'] as const) {
      const circle=document.createElementNS(svg.namespaceURI,'circle'),label=document.createElementNS(svg.namespaceURI,'text');
      circle.setAttribute('r','3');circle.setAttribute('fill','#248a9b');circle.setAttribute('stroke','white');
      label.setAttribute('font-size','9');label.setAttribute('fill','#287586');label.textContent=key;
      headDebug.append(circle,label);this.headMarks.push({circle,label,key});
    }
    const limbDebug=this.parts.get('limbDebug');
    if(limbDebug)for(const side of ['Left','Right']){
      const group=document.createElementNS('http://www.w3.org/2000/svg','g'),circles=Array.from({length:3},()=>document.createElementNS('http://www.w3.org/2000/svg','circle'));
      for(const circle of circles){circle.setAttribute('r','3.5');circle.setAttribute('fill','#31a19a');circle.setAttribute('stroke','white');}
      group.append(circles[0],circles[1]);limbDebug.append(group,circles[2]);this.limbMarks.set(side,{group,shoulder:circles[0],hand:circles[1],foot:circles[2]});
    }
  }
  private part(name: string): SVGElement {
    const el = this.parts.get(name); if (!el) throw new Error(`Missing Buzu rig part: ${name}`); return el;
  }
  private attr(name: string, attr: string, value: string | number): void { this.part(name).setAttribute(attr, `${value}`); }
  private rotate(name: string, angle: number, pivot: readonly [number, number], limit: number, prefix = ''): void {
    this.attr(name, 'transform', `${prefix}rotate(${clamp(angle, -limit, limit)} ${pivot[0]} ${pivot[1]})`);
  }
  private leg(side: 'Left' | 'Right', s: CharacterState, cos: number, sin: number): void {
    const p = config.pivots, hip = p[`hip${side}`], foot = p[`foot${side}`];
    const rest=clamp(s.restPose),tuck=-58*rest;
    const x = clamp(s[`foot${side}X`], -24, 24), y = clamp(s[`foot${side}Y`], -30, 12);
    const angle = clamp(s[`foot${side}Angle`], -config.limits.foot, config.limits.foot);
    const scaleY = clamp(s[`foot${side}ScaleY`], .85, 1.15);
    // Finish subpixel landing tails on the floor instead of hovering through the contact squash.
    const lift=y>-.35?0:Math.min(0,y);
    const hx = p.torso[0] + (hip[0]-p.torso[0])*cos - (hip[1]-p.torso[1])*sin + s.bodyX;
    const hy = p.torso[1] + (hip[0]-p.torso[0])*sin + (hip[1]-p.torso[1])*cos + s.bodyY;
    const ground=footGroundOffset(side,angle,scaleY),sx=1+(1-scaleY)*.45;
    const hipX=350+(hx-350)*s.bodyScaleX*(1+.12*rest),hipY=600+(hy-600)*s.bodyScaleY*(1-.72*rest)-25*rest;
    this.attr(`leg${side}`, 'd', limbPath(hipX, hipY, foot[0]+x, foot[1]+lift+ground+tuck-5, 13));
    this.attr(`foot${side}`, 'transform', `translate(${x} ${lift+ground+tuck}) rotate(${angle} ${foot[0]} ${foot[1]}) translate(${foot[0]} ${foot[1]}) scale(${sx} ${scaleY}) translate(${-foot[0]} ${-foot[1]})`);
    this.attr(`foot${side}`,'data-foot-lift',(-lift).toFixed(2));
    const mark=this.limbMarks.get(side);mark?.foot.setAttribute('cx',`${foot[0]+x}`);mark?.foot.setAttribute('cy',`${foot[1]+lift+ground+tuck}`);
  }
  private arm(side: 'Left' | 'Right', s: CharacterState, posture: string): void {
    const pose=resolveStyleArm(this.armPose,s,side,this.handStyle);
    const rest=clamp(s.restPose);
    if(rest>0){
      // Resting gestures use the same hand channels around their low, grounded anchors.
      pose.handX+=((side==='Left'?317:383)+s[`arm${side}X`]-pose.handX)*rest;
      pose.handY+=(609+s[`arm${side}Y`]-pose.handY)*rest;
      pose.handAngle+=(s[`armHand${side}`]-pose.handAngle)*rest;
      pose.shoulderX+=((side==='Left'?322:378)-pose.shoulderX)*rest;
      pose.shoulderY+=(584-pose.shoulderY)*rest;
    }
    const paw=resolvePaw(this.pawAppearance,s,side);
    const contour=handContour(this.armContour,pose,paw,s,side,this.handStyle),glove=this.handStyle==='toon-gloves',soft=this.handStyle==='paws-only';
    this.attr(`arm${side}`,'transform',posture);
    this.attr(`armPaint${side}`,'gradientTransform',`translate(${pose.handX} ${pose.handY}) rotate(${pose.handAngle})`);
    this.attr(`armShape${side}`,'d',contour.fill);this.attr(`armOutline${side}`,'d',contour.outline);this.attr(`armHighlight${side}`,'d',contour.highlight);
    this.attr(`armShape${side}`,'fill',glove?this.handPaints.glove:soft?this.handPaints.soft:this.handPaints[side]);
    this.attr(`armOutline${side}`,'stroke',glove?'#d6c1da':soft?'#e9d6e1':'#e7d2e1');
    this.attr(`pawPads${side}`,'d',soft?plushPawPadArtwork:pawPadArtwork);
    this.attr(`pawPads${side}`,'fill',soft?this.handPaints.softPads:this.handPaints.pads);
    this.attr(`pawPads${side}`,'transform',`translate(${pose.handX} ${pose.handY}) rotate(${pose.handAngle}) scale(${paw.radiusX/28*paw.padScale} ${paw.radiusY/28*paw.padScale})`);
    this.attr(`pawPads${side}`,'opacity',glove?0:paw.padOpacity);
    this.attr(`pawBack${side}`,'opacity',soft?smootherstep((paw.turn-.4)/.6):0);
    this.attr(`pawBack${side}`,'transform',`translate(${pose.handX} ${pose.handY}) rotate(${pose.handAngle}) scale(${paw.radiusX/28} ${paw.radiusY/28})`);
    this.attr(`arm${side}`,'data-paw-facing',paw.turn>.65?'back':paw.turn>.2?'turning':'front');
    this.attr(`gloveDetail${side}`,'opacity',glove?1:0);
    this.attr(`gloveDetail${side}`,'transform',`translate(${pose.handX} ${pose.handY}) rotate(${pose.handAngle}) scale(${side==='Left'?1:-1} 1)`);
    this.attr(`armContact${side}`,'opacity',this.handStyle==='short-arms'?.55:0);
    this.attr(`arm${side}`,'data-paw-pose',paw.pose);
    this.attr(`arm${side}`,'data-hand-x',pose.handX.toFixed(2));this.attr(`arm${side}`,'data-hand-y',pose.handY.toFixed(2));
    const mark=this.limbMarks.get(side);if(mark){mark.group.setAttribute('transform',posture);mark.shoulder.setAttribute('cx',`${pose.shoulderX}`);mark.shoulder.setAttribute('cy',`${pose.shoulderY}`);mark.hand.setAttribute('cx',`${pose.handX}`);mark.hand.setAttribute('cy',`${pose.handY}`);}
  }
  setDebug(value: boolean): void { this.attr('debug', 'opacity', value ? 1 : 0); }
  setHandStyle(value:HandStyle):void{this.handStyle=parseHandStyle(value);}
  setHeadDebug(value:boolean): void { this.attr('headDebug','opacity',value?1:0); }
  setLimbDebug(value:boolean):void {this.parts.get('limbDebug')?.setAttribute('opacity',value?'1':'0');}
  private projectedPart(name:string,f:FeaturePose,x:number,y:number): void {
    if(this.perspective.neutral) this.part(name).removeAttribute('transform');
    else this.attr(name,'transform',featureTransform(f,x,y));
  }
  private updateFace(yaw:number,pitch:number): void {
    yaw=finiteAngle(yaw,config.headTracking.yawLimit);pitch=finiteAngle(pitch,config.headTracking.pitchLimit);
    if(Math.abs(yaw)<.005) yaw=0;if(Math.abs(pitch)<.005) pitch=0;
    if(yaw===this.lastYaw&&pitch===this.lastPitch) return;
    if((yaw!==0||this.lastYaw===0)&&(pitch!==0||this.lastPitch===0)&&Math.abs(yaw-this.lastYaw)<.01&&Math.abs(pitch-this.lastPitch)<.01) return;
    this.lastYaw=yaw;this.lastPitch=pitch;
    const pose=updateHeadPerspective(this.perspective,yaw,pitch);
    this.attr('headBase','d',this.headOutline.at(yaw,pitch));
    this.attr('headHighlight','d',this.headHighlights.at(yaw,pitch));
    this.attr('eyeLeft','transform',pose.neutral?'translate(278 348) rotate(-6)':`translate(${pose.eyeLeft.x} ${pose.eyeLeft.y}) rotate(-6) scale(${pose.eyeLeft.scaleX} ${pose.eyeLeft.scaleY})`);
    this.attr('eyeRight','transform',pose.neutral?'translate(422 348) rotate(6)':`translate(${pose.eyeRight.x} ${pose.eyeRight.y}) rotate(6) scale(${pose.eyeRight.scaleX} ${pose.eyeRight.scaleY})`);
    this.projectedPart('browLeft',pose.eyeLeft,278,348);this.projectedPart('browRight',pose.eyeRight,422,348);
    this.projectedPart('nose',pose.nose,350,388);this.projectedPart('mouth',pose.mouth,350,405);
    this.projectedPart('cheekLeft',pose.cheekLeft,232,407);this.projectedPart('cheekRight',pose.cheekRight,471,407);
    this.projectedPart('muzzle',pose.muzzle,350,408);this.projectedPart('forelock',pose.forelock,350,246);
    for(const mark of this.headMarks) {
      const f=mark.key==='pivot'?{x:350,y:427}:pose[mark.key];
      mark.circle.setAttribute('cx',`${f.x}`);mark.circle.setAttribute('cy',`${f.y}`);
      mark.label.setAttribute('x',`${f.x+5}`);mark.label.setAttribute('y',`${f.y-5}`);
    }
  }
  render(s: CharacterState): void {
    const p = config.pivots;
    const rest=clamp(s.restPose);
    const bodyAngle = clamp(s.bodyAngle+s.bodyFollow, -config.limits.body, config.limits.body);
    const posture = `translate(${s.bodyX} ${s.bodyY}) rotate(${bodyAngle} ${p.torso[0]} ${p.torso[1]}) `;
    const root = `translate(${s.rootX} ${s.rootY}) rotate(${s.rootRotation} 350 605)`;
    this.attr('root', 'transform', root); this.attr('debug', 'transform', root);
    this.attr('root','data-animation',s.animation);this.attr('root','data-progress',s.animationProgress.toFixed(3));this.attr('root','data-hands',this.handStyle);
    this.attr('root','data-effects-phase',s.fxPhase.toFixed(3));
    this.attr('shadow', 'transform', `translate(${s.rootX * 0.35} 0) translate(331 639) scale(${s.shadow} ${s.shadow}) translate(-331 -639)`);
    this.attr('shadow', 'opacity', clamp(s.shadow, 0.4, 1));
    this.attr('body', 'transform', `translate(350 ${600-25*rest}) scale(${s.bodyScaleX*(1+rest*.12)} ${s.bodyScaleY*(1-rest*.72)}) translate(-350 -600)`);
    this.attr('torso', 'transform', posture);
    const roll=clamp(s.headAngle+s.headRoll,-config.limits.head,config.limits.head);
    this.attr('head', 'transform', `${posture}translate(${s.headX} ${s.headY+rest*config.artwork.restingHeadDrop}) rotate(${roll} 350 427)`);
    this.attr('head','data-head-yaw',s.headYaw.toFixed(2));this.attr('head','data-head-pitch',s.headPitch.toFixed(2));this.attr('head','data-head-roll',roll.toFixed(2));
    this.updateFace(s.headYaw,s.headPitch);
    const face=this.perspective,yn=s.headYaw/config.headTracking.yawLimit;
    // Reset the projected brow frame before the optional local lift; cached head poses must not accumulate it.
    this.projectedPart('browLeft',face.eyeLeft,278,348);
    this.projectedPart('browRight',face.eyeRight,422,348);
    if(s.browAsymmetry)this.attr('browLeft','transform',`${this.part('browLeft').getAttribute('transform')??''} translate(0 ${-s.browAsymmetry})`);
    if(s.browTilt){
      this.attr('browLeft','transform',`${this.part('browLeft').getAttribute('transform')??''} rotate(${clamp(s.browTilt,-25,25)} 262 264)`);
      this.attr('browRight','transform',`${this.part('browRight').getAttribute('transform')??''} rotate(${-clamp(s.browTilt,-25,25)} 438 264)`);
    }
    this.attr('muzzle','rx',94*(1+clamp(s.cheekPuff)*.03));this.attr('muzzle','ry',46*(1+clamp(s.cheekPuff)*.05));
    const earLag=s.reducedMotion?0:yn-s.earFollow;
    this.rotate('earLeft', s.earLeft+earLag*1.5, p.earLeft, config.limits.ear,face.neutral?'':featureTransform(face.earLeft,...p.earLeft)+' ');
    this.rotate('earRight', s.earRight-earLag*1.5, p.earRight, config.limits.ear,face.neutral?'':featureTransform(face.earRight,...p.earRight)+' ');
    const pitch=s.headPitch/config.headTracking.pitchLimit, ec=config.ears;
    const upperLeft=s.earUpperLeft+yn*ec.yawBend+pitch*ec.pitchBend+earLag*.8;
    const upperRight=s.earUpperRight+yn*ec.yawBend-pitch*ec.pitchBend+earLag*.8;
    this.leftEar.render(upperLeft,s.earCurlLeft+yn*ec.yawCurl+earLag,s.earStretchLeft,s.earFoldLeft,s.earFoldTipLeft);
    this.rightEar.render(upperRight,s.earCurlRight+yn*ec.yawCurl+earLag,s.earStretchRight,s.earFoldRight,s.earFoldTipRight);
    // Old tip channels now feed the shared bend field via EarDynamics, avoiding rigid seams.
    this.rotate('earTipLeft',0,p.earTipLeft,config.limits.earTip);
    this.rotate('earTipRight',0,p.earTipRight,config.limits.earTip);
    this.attr('earLeft','data-ear-base',s.earLeft.toFixed(2)); this.attr('earRight','data-ear-base',s.earRight.toFixed(2));
    this.attr('earLeft','data-ear-upper',upperLeft.toFixed(2)); this.attr('earRight','data-ear-upper',upperRight.toFixed(2));
    this.attr('earLeft','data-ear-curl',s.earCurlLeft.toFixed(2)); this.attr('earRight','data-ear-curl',s.earCurlRight.toFixed(2));
    this.attr('earLeft','data-ear-fold',s.earFoldLeft.toFixed(3));this.attr('earRight','data-ear-fold',s.earFoldRight.toFixed(3));
    this.attr('earLeft','data-ear-fold-tip',s.earFoldTipLeft.toFixed(3));this.attr('earRight','data-ear-fold-tip',s.earFoldTipRight.toFixed(3));
    const restingWing=(x:number)=>rest>0?`translate(${x*rest} ${95*rest}) `:'';
    this.rotate('wingLeft', s.wingLeft, p.wingLeft, config.limits.wing, posture+restingWing(-34));
    this.rotate('wingRight', s.wingRight, p.wingRight, config.limits.wing, posture+restingWing(34));
    const tailFollow=s.reducedMotion?0:(yn-s.secondaryMotion)*4+s.secondaryMotion*.9;
    const restingTail=rest>0?`translate(${271+40*rest} 559) scale(${1-.45*rest}) translate(-271 -559) `:'';
    this.rotate('tail', s.tailBase+tailFollow, p.tailBase, config.limits.tail, posture+restingTail);
    // A continuous outline with two smoothly displaced control regions, no segment seams.
    const m = clamp(s.tailMiddle, -13, 13), t = clamp(s.tailTip, -13, 13);
    const tail = `M289 544 C254 566 ${192 + m} 541 ${165 + m} 508 C${143 + m} 481 ${138 + t} 452 ${148 + t} 434 C${157 + t} 417 ${180 + t} 413 ${191 + t} 426 C${205 + t} 443 ${187 + t} 458 ${178 + t} 447 C${174 + t} 443 ${176 + t} 438 ${179 + t} 437 C${168 + t} 432 ${159 + t} 445 ${168 + t} 457 C${182 + t} 479 ${216 + t} 460 ${212 + t} 434 C${209 + t} 402 ${176 + t} 382 ${143 + t} 388 C${91 + t} 396 ${62 + m} 447 ${65 + m} 496 C${68 + m} 565 ${123 + m} 614 ${195 + m} 609 C237 608 269 588 289 566Z`;
    this.attr('tailShape', 'd', tail); this.attr('tailShine', 'd', tail);
    this.arm('Left', s, posture); this.arm('Right', s, posture);
    const radians = bodyAngle*Math.PI/180;
    this.leg('Left', s, Math.cos(radians), Math.sin(radians));
    this.leg('Right', s, Math.cos(radians), Math.sin(radians));
    const gx = clamp(s.gazeX, -1, 1) * config.gazeLimit.x*(1-Math.abs(yn)*.25), gy = clamp(s.gazeY, -1, 1) * config.gazeLimit.y;
    this.attr('irisLeft', 'transform', `translate(${gx} ${gy})`); this.attr('irisRight', 'transform', `translate(${gx} ${gy})`);
    // Rest leaves a little upper-lid coverage, allowing surprise to open wider.
    const o = clamp(s.eyeOpen * .94, 0, 1),heavy=clamp(s.eyeUpperLid);
    const anger=clamp(s.eyeAnger);
    for(const side of ['Left','Right'] as const){
      const eye=side==='Right'?o*(1-clamp(s.eyeWink)):o,top=68*eye,bottom=64*eye;
      const upper=-top*(1-heavy)-6*heavy,outer=-top*.56*(1-heavy)-4*heavy;
      const rim=`M-55 2 C-57 ${outer} -33 ${upper} 0 ${upper} C33 ${upper} 57 ${outer} 55 2`;
      const a=side==='Left'?anger:0,b=side==='Right'?anger:0;
      const angryRim=anger?`M-55 ${2-44*a+5*b} C-57 ${outer-22*a+10*b} -33 ${upper-8*a+34*b} 0 ${upper+15*anger} C33 ${upper+34*a-8*b} 57 ${outer+10*a-22*b} 55 ${2+5*a-44*b}`:rim;
      this.attr(`lid${side}`,'d',`${angryRim} C54 ${bottom*.65} 33 ${bottom} 0 ${bottom} C-33 ${bottom} -54 ${bottom*.65} -55 2Z`);
      this.attr(`moodLid${side}`,'d',angryRim);
      this.attr(`moodLid${side}`,'opacity',Math.max(heavy,anger)*clamp((eye-.025)/.2));
      this.attr(`eyeSurface${side}`,'opacity',clamp((eye-.025)/.2));
      this.attr(`lash${side}`,'opacity',clamp((.25-eye)/.16));
    }
    const closedEye=`M-49 5 Q0 ${40-clamp(s.eyeJoy)*80} 49 5`;
    this.attr('lashLeft','d',closedEye);this.attr('lashRight','d',closedEye);
    this.attr('restHearts','opacity',s.emotesEnabled?Math.max(rest*clamp(s.emoteHappy),clamp(s.emoteLove)):0);
    this.attr('restHearts','transform',`translate(0 ${s.reducedMotion?0:-s.emoteFloat*.6})`);
    this.attr('emoteTear','opacity',s.emotesEnabled?clamp(s.emoteTear):0);
    for(const [part,alpha,x,y] of [['emoteGrumpy',s.emoteGrumpy,540,288],['emoteSigh',s.emoteSigh,391,418]] as const){
      this.attr(part,'opacity',s.emotesEnabled?clamp(alpha):0);
      this.attr(part,'transform',`translate(${x} ${y-(s.reducedMotion?0:s.emoteFloat*.5)})`);
    }
    for(const [index,part] of ['sleepZ1','sleepZ2','sleepZ3'].entries()){
      const alpha=clamp(s[part as 'sleepZ1'|'sleepZ2'|'sleepZ3']);
      this.attr(part,'opacity',alpha);
      this.attr(part,'transform',`translate(0 ${s.reducedMotion?0:-(1-rest)*alpha*(2+index*1.5)})`);
    }
    for(const [part,alpha,x,y] of [['emoteHappy',s.emoteHappy,157,342],['emoteQuestion',s.emoteQuestion,566,269],['emoteSleep',s.emoteSleep,540,265]] as const){
      const opacity=s.emotesEnabled?clamp(alpha):0,drift=s.reducedMotion?0:s.emoteFloat;
      this.attr(part,'opacity',opacity);
      const questionPop=part==='emoteQuestion'?1+(1-rest)*(-.16+.26*smootherstep(clamp(alpha))):1;
      this.attr(part,'transform',`translate(${x} ${y-drift}) scale(${s.reducedMotion?1:(.94+.06*clamp(alpha))*questionPop})`);
    }
    this.attr('brows', 'transform', `translate(0 ${-s.brow})`); this.attr('blush', 'opacity', clamp(s.blush));
    const open = clamp(s.mouthOpen), round = clamp(s.mouthRound), halfW = 17 - round * 7;
    const depth = 4 + open * 39;
    this.attr('mouthOpen', 'd', `M${350-halfW} 405 Q350 ${411-round*9} ${350+halfW} 405 C${350+halfW} ${405+depth*.72} ${357-round*3} ${405+depth} 350 ${405+depth} C${343+round*3} ${405+depth} ${350-halfW} ${405+depth*.72} ${350-halfW} 405Z`);
    this.attr('mouthOpen', 'opacity', clamp(open * 6));
    this.attr('tongue', 'transform', `translate(350 405) scale(${halfW/18} ${depth/45}) translate(-350 -405)`);
    this.attr('tongue', 'opacity', clamp((open-.2)*3));
    const sum=Math.max(1,clamp(s.mouthPout)+clamp(s.mouthFlat)),pout=clamp(s.mouthPout)/sum,flat=clamp(s.mouthFlat)/sum;
    this.attr('smile','d',pout||flat?`M${333+4*(pout+flat)} ${404+7*pout+4*flat} Q${341+3*pout+2*flat} ${414-13*pout-5*flat} 350 ${405-2*pout+3*flat} Q${359-3*pout-2*flat} ${414-13*pout-5*flat} ${367-4*(pout+flat)} ${404+7*pout+4*flat}`:'M333 404 Q341 414 350 405 Q359 414 367 404');
    this.attr('smile', 'opacity', (1 - clamp(open*4)) * s.smile);
    this.emotionalEffects.render(s,gx,gy);
  }
}
