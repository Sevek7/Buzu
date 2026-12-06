import { afterEach,describe,expect,it,vi } from 'vitest';
import { BuzuRig } from '../character/BuzuRig';
import { makeRestState } from '../character/BuzuConfig';
import { behaviorNames } from '../character/characterTypes';
import { applySpecial } from '../animation/specialAnimations';
import {emotionNames} from '../character/characterTypes';
import {emotionalEffectParts} from '../character/emotionalEffectsRig';

class SvgNode {
  namespaceURI='http://www.w3.org/2000/svg';dataset:{part?:string}={};textContent='';
  values=new Map<string,string>();children:SvgNode[]=[];
  get attributes(){return Array.from(this.values,([name,value])=>({name,value}));}
  setAttribute(name:string,value:string){this.values.set(name,value);}
  getAttribute(name:string){return this.values.get(name)??null;}
  removeAttribute(name:string){this.values.delete(name);}
  append(...nodes:SvgNode[]){this.children.push(...nodes);}
  querySelectorAll(_selector:string):SvgNode[]{return [];}
}
const original='M350 215 C269 208 210 249 195 312 Q185 371 199 369 L350 470Z';
function fixture(){
  const names='root debug shadow body torso head eyeLeft eyeRight earLeft earRight earTipLeft earTipRight wingLeft wingRight tail tailShape tailShine armLeft armRight footLeft footRight legLeft legRight armLinkLeft armLinkRight irisLeft irisRight lidLeft lidRight eyeSurfaceLeft eyeSurfaceRight lashLeft lashRight brows blush mouthOpen tongue smile headBase headHighlight muzzle browLeft browRight nose mouth cheekLeft cheekRight forelock headDebug'.split(' ');
  names.push('armShapeLeft','armShapeRight','armOutlineLeft','armOutlineRight','armHighlightLeft','armHighlightRight','armPaintLeft','armPaintRight','pawPadsLeft','pawPadsRight','pawBackLeft','pawBackRight','armContactLeft','armContactRight','glovePaint','gloveDetailLeft','gloveDetailRight','softPawPaint','softPadPaint','limbDebug');
  names.push(...emotionalEffectParts);
  const nodes=new Map<string,SvgNode>();for(const name of names){const node=new SvgNode();node.dataset.part=name;nodes.set(name,node);}
  for(const name of ['moodLidLeft','moodLidRight','emoteTear','emoteGrumpy','emoteSigh']){const node=new SvgNode();node.dataset.part=name;nodes.set(name,node);}
  for(const name of ['emoteHappy','emoteQuestion','emoteSleep','restHearts','sleepZ1','sleepZ2','sleepZ3']){const node=new SvgNode();node.dataset.part=name;nodes.set(name,node);}
  nodes.get('glovePaint')!.setAttribute('id','glove-paint');nodes.get('armShapeLeft')!.setAttribute('fill','url(#paw-left)');nodes.get('armShapeRight')!.setAttribute('fill','url(#paw-right)');
  nodes.get('softPawPaint')!.setAttribute('id','soft-paw-paint');nodes.get('softPadPaint')!.setAttribute('id','soft-pad-paint');
  nodes.get('headBase')!.setAttribute('d',original);nodes.get('headHighlight')!.setAttribute('d','M205 350 C193 364 195 376 181 378');
  nodes.get('eyeSurfaceLeft')!.setAttribute('clip-path','url(#left-eye)');nodes.get('eyeSurfaceRight')!.setAttribute('clip-path','url(#right-eye)');
  nodes.get('debug')!.setAttribute('opacity','0');nodes.get('headDebug')!.setAttribute('opacity','0');
  const root=new SvgNode();root.querySelectorAll=selector=>selector==='[id]'?[]:Array.from(nodes.values());
  vi.stubGlobal('document',{createElementNS:()=>new SvgNode()});
  return {rig:new BuzuRig(root as unknown as SVGSVGElement),nodes};
}
afterEach(()=>vi.unstubAllGlobals());
describe('head projection through the SVG adapter',()=>{
  it('renders traveling kiss/wish/sneeze props, hides them with Emotes and freezes their reduced-motion positions',()=>{
    const {rig,nodes}=fixture();
    for(const [name,part,p] of [['blowKiss','emotionKiss',.6],['magicWish','emotionWish',.5],['sneeze','emotionAchoo',.47]] as const){
      const s=makeRestState();applySpecial(s,name,p,false);rig.render(s);expect(Number(nodes.get(part)!.getAttribute('opacity'))).toBeGreaterThan(.9);
      const before=nodes.get(part)!.getAttribute('transform');Object.assign(s,makeRestState());applySpecial(s,name,p+.025,false);rig.render(s);expect(nodes.get(part)!.getAttribute('transform')).not.toBe(before);
      s.emotesEnabled=false;rig.render(s);expect(nodes.get(part)!.getAttribute('opacity')).toBe('0');
      s.reducedMotion=true;rig.render(s);const frozen=nodes.get(part)!.getAttribute('transform');s.kissTravel=s.wishRise=s.sneezeTravel=1;s.fxPhase+=5;rig.render(s);expect(nodes.get(part)!.getAttribute('transform')).toBe(frozen);
    }
    rig.render(makeRestState());for(const part of ['emotionKiss','emotionWish','emotionAchoo'])expect(nodes.get(part)!.getAttribute('opacity')).toBe('0');
  });
  it('renders angry eyelids and projected heat, spins clipped dizzy pupils and hides external symbols independently',()=>{
    const {rig,nodes}=fixture(),s=makeRestState();applySpecial(s,'grumpy',.45,false);s.headYaw=17;rig.render(s);
    expect(nodes.get('faceHeatWash')!.getAttribute('d')).toBe(nodes.get('headBase')!.getAttribute('d'));
    expect(Number(nodes.get('faceHeatWash')!.getAttribute('opacity'))).toBeGreaterThan(.9);
    expect(nodes.get('lidLeft')!.getAttribute('d')).not.toBe(nodes.get('lidRight')!.getAttribute('d'));
    expect(nodes.get('emotionSteam')!.getAttribute('opacity')).toBe('1');
    const puff=nodes.get('steamPuff0')!.getAttribute('transform');s.fxPhase+=.1;rig.render(s);expect(nodes.get('steamPuff0')!.getAttribute('transform')).not.toBe(puff);
    Object.assign(s,makeRestState());applySpecial(s,'dizzy',.45,false);rig.render(s);
    expect(nodes.get('irisLeft')!.getAttribute('opacity')).toBe('0');expect(nodes.get('eyeSpiralLeft')!.getAttribute('opacity')).toBe('1');
    const orbit=nodes.get('dizzyStar0')!.getAttribute('transform');s.fxPhase+=.2;rig.render(s);expect(nodes.get('dizzyStar0')!.getAttribute('transform')).not.toBe(orbit);
    s.emotesEnabled=false;rig.render(s);expect(nodes.get('emotionOrbit')!.getAttribute('opacity')).toBe('0');expect(nodes.get('eyeSpiralLeft')!.getAttribute('opacity')).toBe('1');
    s.reducedMotion=true;rig.render(s);const frozen=nodes.get('dizzyStar0')!.getAttribute('transform');s.fxPhase+=12;rig.render(s);expect(nodes.get('dizzyStar0')!.getAttribute('transform')).toBe(frozen);
    rig.render(makeRestState());for(const part of ['faceHeatWash','faceCoolWash','eyeSpiralLeft','eyeHeartLeft','eyeStarLeft','emotionSteam','emotionOrbit','emotionSparkle','emotionSweat','emotionCloud','emotionResolve','emotionDots','emotionBubble','emotionQuestions'])expect(nodes.get(part)!.getAttribute('opacity')).toBe('0');
    expect(nodes.get('irisLeft')!.getAttribute('opacity')).toBe('1');
    Object.assign(s,makeRestState());applySpecial(s,'sneaky',.45,false);rig.render(s);
    expect(nodes.get('eyeSurfaceLeft')!.getAttribute('opacity')).toBe('1');expect(nodes.get('eyeSurfaceRight')!.getAttribute('opacity')).toBe('0');
    expect(nodes.get('lashRight')!.getAttribute('opacity')).toBe('1');expect(nodes.get('lashRight')!.getAttribute('d')).toContain('-32');
  });
  it('renders all emotions through the same projected face, hides effects, and restores neutral artwork exactly',()=>{
    const {rig,nodes}=fixture();rig.setHandStyle('paws-only');rig.render(makeRestState());
    const before=new Map([...nodes].map(([name,node])=>[name,new Map(node.values)]));
    for(const name of emotionNames)for(const yaw of [-20,20]){
      const s=makeRestState();applySpecial(s,name,.45,false);s.headYaw=yaw;s.headPitch=6;rig.render(s);
      for(const node of nodes.values())for(const value of node.values.values())expect(value).not.toMatch(/NaN|Infinity|undefined/);
      expect(nodes.get('mouth')!.getAttribute('transform')).not.toBeNull();
      const backSides=name==='bashful'?['Left']:name==='sneaky'?['Right']:name==='impatient'?['Left','Right']:[];
      for(const side of ['Left','Right'])expect(nodes.get(`arm${side}`)!.getAttribute('data-paw-facing')).toBe(name==='determined'?'turning':backSides.includes(side)?'back':'front');
      s.emotesEnabled=false;rig.render(s);
      for(const part of ['restHearts','emoteTear','emoteGrumpy','emoteSigh','emoteHappy','emoteQuestion'])expect(nodes.get(part)!.getAttribute('opacity')).toBe('0');
    }
    const blink=makeRestState();blink.eyeUpperLid=.8;blink.eyeOpen=0;rig.render(blink);
    expect(nodes.get('moodLidLeft')!.getAttribute('opacity')).toBe('0');expect(nodes.get('eyeSurfaceLeft')!.getAttribute('opacity')).toBe('0');
    rig.render(makeRestState());
    for(const part of ['headBase','headHighlight','mouth','muzzle','smile','browLeft','browRight','lidLeft','lidRight','armShapeLeft','armShapeRight','restHearts','emoteTear','emoteGrumpy','emoteSigh'])expect(nodes.get(part)!.values).toEqual(before.get(part));
  });
  it('stages three sleeping glyphs and restores the subtle asymmetric brow without cumulative transforms',()=>{
    const {rig,nodes}=fixture();
    for(const [p,count] of [[.17,1],[.30,2],[.5,3]] as const){
      const s=makeRestState();applySpecial(s,'sleepy',p,false);rig.render(s);
      expect(['sleepZ1','sleepZ2','sleepZ3'].filter(part=>Number(nodes.get(part)!.getAttribute('opacity'))>0)).toHaveLength(count);
    }
    const curious=makeRestState();applySpecial(curious,'curious',.45,false);rig.render(curious);
    const lifted=nodes.get('browLeft')!.getAttribute('transform');rig.render(curious);
    expect(nodes.get('browLeft')!.getAttribute('transform')).toBe(lifted);expect(lifted).toContain('translate(0 -1.8)');
    const quiet=makeRestState();applySpecial(quiet,'sleepy',.45,true);quiet.reducedMotion=true;rig.render(quiet);
    for(const part of ['sleepZ1','sleepZ2','sleepZ3'])expect(nodes.get(part)!.getAttribute('transform')).toBe('translate(0 0)');
    rig.render(makeRestState());expect(nodes.get('browLeft')!.getAttribute('transform')).toBeNull();
    for(const part of ['sleepZ1','sleepZ2','sleepZ3'])expect(nodes.get(part)!.getAttribute('opacity')).toBe('0');
  });
  it('tucks the body and feet, lowers the head and rests the original paw backs in front',()=>{
    const {rig,nodes}=fixture();rig.setHandStyle('paws-only');
    rig.render(makeRestState());const before=new Map([...nodes].map(([key,node])=>[key,new Map(node.values)]));
    for(const name of ['restHappy','restCurious','restSleepy'] as const){
      const s=makeRestState();applySpecial(s,name,.45,false);rig.render(s);
      expect(nodes.get('head')!.getAttribute('transform')).toContain(`translate(${s.headX} ${s.headY+145})`);
      for(const side of ['Left','Right']){
        const y=Number(nodes.get(`arm${side}`)!.getAttribute('data-hand-y'));
        expect(y).toBeGreaterThan(555);expect(y).toBeLessThan(620);
        expect(nodes.get(`arm${side}`)!.getAttribute('data-paw-facing')).toBe('back');
        expect(nodes.get(`pawPads${side}`)!.getAttribute('opacity')).toBe('0');
        expect(nodes.get(`foot${side}`)!.getAttribute('transform')).toContain('translate(0 -58)');
      }
      expect(nodes.get('body')!.getAttribute('transform')).not.toBe(before.get('body')!.get('transform'));
      expect(nodes.get('restHearts')!.getAttribute('opacity')).toBe(name==='restHappy'?'1':'0');
    }
    rig.render(makeRestState());
    for(const part of ['head','body','tail','wingLeft','wingRight','footLeft','footRight','armLeft','armRight','armShapeLeft','armShapeRight','pawPadsLeft','pawBackLeft','restHearts','lidLeft','lidRight']){
      expect(nodes.get(part)!.values).toEqual(before.get(part));
    }
  });
  it('renders expression arcs and emote lifecycle without changing the underlying eye artwork',()=>{
    const {rig,nodes}=fixture();rig.setHandStyle('paws-only');
    for(const [name,active] of [['happy','emoteHappy'],['curious','emoteQuestion'],['sleepy','emoteSleep']] as const){
      const s=makeRestState();applySpecial(s,name,.45,false);rig.render(s);
      for(const part of ['emoteHappy','emoteQuestion','emoteSleep']){
        expect(nodes.get(part)!.getAttribute('opacity')).toBe(part===active?'1':'0');
        expect(nodes.get(part)!.getAttribute('transform')).not.toMatch(/NaN|Infinity|undefined/);
      }
      expect(nodes.get('lashLeft')!.getAttribute('d')).toBe(name==='happy'?'M-49 5 Q0 -40 49 5':'M-49 5 Q0 40 49 5');
      s.emotesEnabled=false;rig.render(s);expect(nodes.get(active)!.getAttribute('opacity')).toBe('0');
    }
    rig.render(makeRestState());for(const part of ['emoteHappy','emoteQuestion','emoteSleep'])expect(nodes.get(part)!.getAttribute('opacity')).toBe('0');
  });
  it('shows the backs of both standalone paws during peekaboo and restores the palms afterward',()=>{
    const {rig,nodes}=fixture();rig.setHandStyle('paws-only');
    const hidden=makeRestState();applySpecial(hidden,'peekaboo',.45,false);rig.render(hidden);
    for(const side of ['Left','Right']){
      expect(nodes.get(`pawPads${side}`)!.getAttribute('opacity')).toBe('0');
      expect(nodes.get(`pawBack${side}`)!.getAttribute('opacity')).toBe('1');
      expect(nodes.get(`arm${side}`)!.getAttribute('data-paw-facing')).toBe('back');
    }
    rig.render(makeRestState());
    for(const side of ['Left','Right']){
      expect(Number(nodes.get(`pawPads${side}`)!.getAttribute('opacity'))).toBeGreaterThan(0);
      expect(nodes.get(`pawBack${side}`)!.getAttribute('opacity')).toBe('0');
      expect(nodes.get(`arm${side}`)!.getAttribute('data-paw-facing')).toBe('front');
    }
  });
  it('switches all three hand designs on a frozen frame and restores each paint/detail layer',()=>{
    const {rig,nodes}=fixture(),s=makeRestState();applySpecial(s,'peekaboo',.45,false);
    rig.render(s);const short=nodes.get('armShapeLeft')!.getAttribute('d');
    expect(nodes.get('root')!.getAttribute('data-hands')).toBe('short-arms');
    rig.setHandStyle('paws-only');rig.render(s);const paws=nodes.get('armShapeLeft')!.getAttribute('d');expect(paws).not.toBe(short);expect(paws).not.toMatch(/A13 /);
    expect(nodes.get('armShapeLeft')!.getAttribute('fill')).toBe(`url(#${nodes.get('softPawPaint')!.getAttribute('id')})`);
    expect(nodes.get('pawPadsLeft')!.getAttribute('fill')).toBe(`url(#${nodes.get('softPadPaint')!.getAttribute('id')})`);
    expect(nodes.get('armHighlightLeft')!.getAttribute('d')).not.toBe('');
    rig.setHandStyle('toon-gloves');rig.render(s);expect(nodes.get('pawPadsLeft')!.getAttribute('opacity')).toBe('0');expect(nodes.get('gloveDetailLeft')!.getAttribute('opacity')).toBe('1');expect(nodes.get('armShapeLeft')!.getAttribute('fill')).toBe(`url(#${nodes.get('glovePaint')!.getAttribute('id')})`);
    rig.setHandStyle('short-arms');rig.render(s);expect(nodes.get('armShapeLeft')!.getAttribute('d')).toBe(short);expect(nodes.get('armShapeLeft')!.getAttribute('fill')).toBe('url(#paw-left)');expect(nodes.get('gloveDetailLeft')!.getAttribute('opacity')).toBe('0');
    expect(s.animationProgress).toBe(0);
  });
  it('updates limb pivot guides without enabling unrelated debug layers',()=>{
    const {rig,nodes}=fixture(),s=makeRestState();s.armReachLeft=1;s.footRightY=-20;rig.setDebug(false);rig.setLimbDebug(true);rig.render(s);
    const guides=nodes.get('limbDebug')!;expect(guides.getAttribute('opacity')).toBe('1');expect(nodes.get('debug')!.getAttribute('opacity')).toBe('0');
    expect(Number(guides.children[0].children[1].getAttribute('cy'))).toBeLessThan(430);
    expect(Number(guides.children[3].getAttribute('cy'))).toBe(587);
    rig.setLimbDebug(false);expect(guides.getAttribute('opacity')).toBe('0');
  });
  it('settles subpixel foot landing tails onto the contact plane',()=>{
    const {rig,nodes}=fixture(),s=makeRestState();s.footLeftY=-.24;s.footRightY=-12;rig.render(s);
    expect(nodes.get('footLeft')!.getAttribute('data-foot-lift')).toBe('0.00');expect(nodes.get('footRight')!.getAttribute('data-foot-lift')).toBe('12.00');
  });
  it('leaves the approved neutral geometry and original eye transforms intact',()=>{
    const {rig,nodes}=fixture();rig.render(makeRestState());
    expect(nodes.get('headBase')!.getAttribute('d')).toBe(original);
    expect(nodes.get('eyeLeft')!.getAttribute('transform')).toBe('translate(278 348) rotate(-6)');
    expect(nodes.get('eyeRight')!.getAttribute('transform')).toBe('translate(422 348) rotate(6)');
    for(const part of ['nose','mouth','forelock','cheekLeft','browLeft'])expect(nodes.get(part)!.getAttribute('transform')).toBeNull();
  });
  it('moves complete clipped eyes and keeps nose/mouth aligned through the combined turn',()=>{
    const {rig,nodes}=fixture(),s=makeRestState();rig.render(s);const lid=nodes.get('lidLeft')!.getAttribute('d');
    s.headYaw=25;s.headPitch=12;rig.render(s);
    expect(nodes.get('headBase')!.getAttribute('d')).not.toBe(original);
    expect(nodes.get('eyeLeft')!.getAttribute('transform')).toContain('scale(1.02');
    expect(nodes.get('eyeRight')!.getAttribute('transform')).toContain('scale(0.86');
    expect(nodes.get('eyeSurfaceLeft')!.getAttribute('clip-path')).toBe('url(#left-eye)');
    expect(nodes.get('eyeSurfaceRight')!.getAttribute('clip-path')).toBe('url(#right-eye)');
    expect(nodes.get('lidLeft')!.getAttribute('d')).toBe(lid);
    const noseX=nodes.get('nose')!.getAttribute('transform')!.match(/^translate\((\S+)/)![1];
    const mouthX=nodes.get('mouth')!.getAttribute('transform')!.match(/^translate\((\S+)/)![1];expect(noseX).toBe(mouthX);
  });
  it('keeps blinking and mouth expressions independent of the perspective transforms',()=>{
    const {rig,nodes}=fixture(),s=makeRestState();s.headYaw=-25;s.headPitch=-12;rig.render(s);
    const eye=nodes.get('eyeLeft')!.getAttribute('transform'),mouth=nodes.get('mouth')!.getAttribute('transform');
    s.eyeOpen=0;s.mouthOpen=.9;s.mouthRound=1;rig.render(s);
    expect(nodes.get('eyeLeft')!.getAttribute('transform')).toBe(eye);expect(nodes.get('eyeSurfaceLeft')!.getAttribute('opacity')).toBe('0');
    expect(nodes.get('lashLeft')!.getAttribute('opacity')).toBe('1');expect(nodes.get('mouth')!.getAttribute('transform')).toBe(mouth);
    expect(nodes.get('mouthOpen')!.getAttribute('opacity')).toBe('1');
    s.eyeOpen=1;rig.render(s);expect(nodes.get('eyeSurfaceLeft')!.getAttribute('opacity')).toBe('1');
  });
  it('restores exact neutral paths and respects the independent total roll limit',()=>{
    const {rig,nodes}=fixture(),s=makeRestState();s.headYaw=25;s.headPitch=12;rig.render(s);
    Object.assign(s,makeRestState(),{headAngle:13,headRoll:8});rig.render(s);
    expect(nodes.get('headBase')!.getAttribute('d')).toBe(original);expect(nodes.get('mouth')!.getAttribute('transform')).toBeNull();
    expect(nodes.get('head')!.getAttribute('data-head-roll')).toBe('15.00');
  });
  it('updates live head pivot guides independently of the full rig guides',()=>{
    const {rig,nodes}=fixture();rig.setDebug(false);rig.setHeadDebug(true);
    const s=makeRestState();s.headYaw=25;rig.render(s);
    expect(nodes.get('headDebug')!.getAttribute('opacity')).toBe('1');expect(nodes.get('debug')!.getAttribute('opacity')).toBe('0');
    expect(Number(nodes.get('headDebug')!.children[0].getAttribute('cx'))).toBeGreaterThan(278);
  });
  it.each(behaviorNames)('renders %s at combined extremes without invalid transforms or paths',name=>{
    const {rig,nodes}=fixture();
    for(const yaw of [-25,25])for(const pitch of [-12,12])for(const p of [0,.25,.5,.75,1]){
      const s=makeRestState();s.headYaw=yaw;s.headPitch=pitch;applySpecial(s,name,p,false);rig.render(s);
      for(const node of nodes.values())for(const attr of node.attributes)expect(attr.value).not.toMatch(/NaN|Infinity|undefined/);
    }
  });
});
