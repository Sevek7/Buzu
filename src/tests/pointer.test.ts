import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { attachPointerController } from '../interactions/pointerController';
import { AnimationController } from '../animation/AnimationController';
class TestElement extends EventTarget {
  onCharacter = true; ear: 'left' | 'right' | null = null; captures = new Set<number>();
  closest(selector: string) {
    if (this.ear === 'left' && selector === '[data-rig="EarLeftBase"]') return this;
    if (this.ear === 'right' && selector === '[data-rig="EarRightBase"]') return this;
    return this.onCharacter && selector === '[data-rig="BuzuRoot"]' ? this : null;
  }
  setPointerCapture(id:number) { this.captures.add(id); }
  hasPointerCapture(id:number) { return this.captures.has(id); }
  releasePointerCapture(id:number) { this.captures.delete(id); this.dispatchEvent(pointer('lostpointercapture',0,0,id)); }
}
function pointer(type:string, x=350, y=350, id=1) {
  return Object.assign(new Event(type,{cancelable:true}),{clientX:x,clientY:y,pointerId:id,button:0});
}
beforeEach(() => {
  vi.stubGlobal('Element',TestElement);
  vi.stubGlobal('DOMPoint',class { constructor(public x:number,public y:number) {} matrixTransform() { return this; } });
});
afterEach(() => vi.unstubAllGlobals());
describe('pointer interactions', () => {
  function setup() {
    const area=new TestElement(), controller=new AnimationController(() => {});
    const svg={getScreenCTM:()=>({inverse:()=>({})})} as unknown as SVGSVGElement;
    const detach=attachPointerController(area as unknown as HTMLElement,svg,controller);
    return {area,controller,detach};
  }
  it('taps once despite reentrant lost capture', () => {
    const {area,controller,detach}=setup();
    area.dispatchEvent(pointer('pointerdown')); area.dispatchEvent(pointer('pointerup'));
    expect(controller.machine.current).toBe('happyBounce'); expect(controller.isDragging).toBe(false); expect(area.captures.size).toBe(0); detach();
  });
  it('keeps a held emotion through actual pointer taps, dragging and release without replacing the pointer controller',()=>{
    const {area,controller,detach}=setup();controller.setEmotion('love');
    for(let n=0;n<90;n++)controller.step(1/60);
    area.dispatchEvent(pointer('pointerdown'));area.dispatchEvent(pointer('pointerup'));
    expect(controller.machine.current).toBe('happyBounce');
    for(let n=0;n<240;n++)controller.step(1/60);expect(controller.state.emoteLove).toBeGreaterThan(.8);
    area.dispatchEvent(pointer('pointerdown'));area.dispatchEvent(pointer('pointermove',440,270));
    for(let n=0;n<60;n++)controller.step(1/60);
    expect(controller.state.rootX).toBeGreaterThan(80);expect(controller.state.emoteLove).toBeLessThan(.01);
    area.dispatchEvent(pointer('pointerup',440,270));
    for(let n=0;n<180;n++)controller.step(1/60);
    expect(controller.state.rootX).toBeCloseTo(0,2);expect(controller.state.emoteLove).toBeGreaterThan(.8);detach();
  });
  it.each(['pointercancel','lostpointercapture'])('%s recovers without a click reaction', event => {
    const {area,controller,detach}=setup(); area.dispatchEvent(pointer('pointerdown'));
    for(let i=0;i<35;i++)controller.step(1/60);
    expect(Math.abs(controller.state.wingLeft)).toBeGreaterThan(1);area.dispatchEvent(pointer(event));
    for(let i=0;i<120;i++)controller.step(1/60);
    expect(controller.isDragging).toBe(false); expect(controller.machine.current).toBe('idle');expect(controller.state.wingLeft).toBeCloseTo(0,4); detach();
  });
  it('drags, excludes another pointer and springs home after release', () => {
    const {area,controller,detach}=setup(); area.dispatchEvent(pointer('pointerdown'));
    area.dispatchEvent(pointer('pointermove',480,260,2)); controller.step(1/60); expect(controller.state.rootX).toBe(0);
    area.dispatchEvent(pointer('pointermove',440,270)); for(let i=0;i<60;i++) controller.step(1/60);
    expect(controller.state.rootX).toBeGreaterThan(80); area.dispatchEvent(pointer('pointerup',440,270));
    for(let i=0;i<180;i++) controller.step(1/60);
    expect(controller.state.rootX).toBeCloseTo(0,2); expect(controller.machine.current).toBe('idle'); detach();
  });
  it('ignores empty stage and removes event listeners', () => {
    const {area,controller,detach}=setup(); area.onCharacter=false; area.dispatchEvent(pointer('pointerdown'));
    expect(controller.isDragging).toBe(false); area.onCharacter=true; detach(); area.dispatchEvent(pointer('pointerdown'));
    expect(controller.isDragging).toBe(false);
  });
  it('reacts to the hovered ear and relaxes when the pointer leaves', () => {
    const {area,controller,detach}=setup(); area.ear='left'; area.dispatchEvent(pointer('pointermove'));
    for(let i=0;i<90;i++) controller.step(1/60); expect(controller.state.earTipLeft).toBeLessThan(-7);
    area.dispatchEvent(new Event('pointerleave')); for(let i=0;i<120;i++) controller.step(1/60);
    expect(controller.state.earTipLeft).toBeCloseTo(0,3); detach();
  });
  it('leaving returns gaze to neutral and keyboard Enter reacts', () => {
    const {area,controller,detach}=setup(); area.dispatchEvent(pointer('pointermove',600,200));
    for(let i=0;i<90;i++) controller.step(1/60); expect(controller.state.gazeX).toBeGreaterThan(.9);
    area.dispatchEvent(new Event('pointerleave')); for(let i=0;i<120;i++) controller.step(1/60);
    expect(controller.state.gazeX).toBeCloseTo(0,3);
    area.dispatchEvent(Object.assign(new Event('keydown',{cancelable:true}),{key:'Enter'})); expect(controller.machine.current).toBe('happyBounce'); detach();
  });
  it('tracks relative to the character after walking away from center', () => {
    const {area,controller,detach}=setup(); controller.play('walk');
    for(let i=0;i<120;i++) controller.step(1/60);
    controller.idlePose(); for(let i=0;i<120;i++) controller.step(1/60);
    const root=controller.state.rootX;
    area.dispatchEvent(pointer('pointermove',350,340)); for(let i=0;i<120;i++) controller.step(1/60);
    // The current head/body orientation now contributes to the local pointer ray.
    expect(Math.abs(controller.state.gazeX+root/240)).toBeLessThan(.03); expect(controller.state.gazeX).toBeGreaterThan(.1); detach();
  });
});
