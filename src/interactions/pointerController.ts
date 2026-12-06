import type { AnimationController } from '../animation/AnimationController';
/** Coordinates always originate in the SVG's local viewBox, including responsive letterboxing. */
export function attachPointerController(area: HTMLElement, svg: SVGSVGElement, controller: AnimationController,voices?:{lift:()=>void;land:()=>void;cancel:()=>void}): () => void {
  let active: number | null = null, startX = 0, startY = 0, moved = false, originX = 0, originY = 0;
  const point = (e: PointerEvent) => {
    const matrix = svg.getScreenCTM();
    return matrix ? new DOMPoint(e.clientX, e.clientY).matrixTransform(matrix.inverse()) : new DOMPoint(350, 350);
  };
  const move = (e: PointerEvent) => {
    const p = point(e);
    controller.pointAt(p.x,p.y);
    const target = e.target instanceof Element ? e.target : null;
    controller.hoverEar(target?.closest('[data-rig="EarLeftBase"]') ? 'left' : target?.closest('[data-rig="EarRightBase"]') ? 'right' : null);
    if (active !== e.pointerId) return;
    const dx = p.x - startX, dy = p.y - startY;
    if (!moved&&Math.hypot(dx, dy) > 5) {moved = true;voices?.lift();}
    if (moved) controller.dragTo(originX + dx, originY + dy);
  };
  const down = (e: PointerEvent) => {
    if (controller.paused || active !== null || e.button !== 0 || !(e.target instanceof Element) || !e.target.closest('[data-rig="BuzuRoot"]')) return;
    const p = point(e); active = e.pointerId; startX = p.x; startY = p.y; moved = false;
    originX = controller.state.rootX; originY = controller.state.rootY;
    area.setPointerCapture(e.pointerId); controller.beginDrag(); e.preventDefault();
  };
  const finish = (e: PointerEvent) => {
    if (active !== e.pointerId) return;
    const pointer = active; active = null; controller.endDrag();
    if (area.hasPointerCapture(pointer)) area.releasePointerCapture(pointer);
    if (e.type === 'pointerup' && !moved) controller.play('happyBounce');
    else if(e.type==='pointerup')voices?.land();else voices?.cancel();
  };
  const leave = () => { if (active === null) { controller.pointerLeft(); controller.hoverEar(null); } };
  const key = (e: KeyboardEvent) => { if ((e.key === 'Enter' || e.key === ' ') && e.target === area) { e.preventDefault(); controller.play('happyBounce'); } };
  area.addEventListener('pointermove', move); area.addEventListener('pointerdown', down);
  area.addEventListener('pointerup', finish); area.addEventListener('pointercancel', finish); area.addEventListener('lostpointercapture', finish);
  area.addEventListener('pointerleave', leave); area.addEventListener('keydown', key);
  return () => {
    if (active !== null) { const id = active; active = null; if (area.hasPointerCapture(id)) area.releasePointerCapture(id); controller.endDrag(); }
    area.removeEventListener('pointermove', move); area.removeEventListener('pointerdown', down);
    area.removeEventListener('pointerup', finish); area.removeEventListener('pointercancel', finish); area.removeEventListener('lostpointercapture', finish);
    area.removeEventListener('pointerleave', leave); area.removeEventListener('keydown', key);
  };
}
