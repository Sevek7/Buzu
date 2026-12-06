import type { CharacterState } from '../character/characterTypes';
import { config } from '../character/BuzuConfig';
import { clampFold } from '../character/earFoldGeometry';
import { spring, advanceSpring } from './spring';
const sides=['Left','Right'] as const;
const channels=()=>({fold:spring(),tip:spring()});
/** Fold springs share the existing controller clock; manual and automatic targets are resolved first. */
export class EarFoldMotion {
  private left=channels();private right=channels();
  reset():void {for(const ear of [this.left,this.right]){ear.fold.value=ear.tip.value=ear.fold.velocity=ear.tip.velocity=0;}}
  apply(s:CharacterState,dt:number):void {
    const c=config.earFold;
    for(const side of sides){
      const ear=side==='Left'?this.left:this.right;
      const target=clampFold(s[`earFold${side}`]),steps=Math.max(1,Math.ceil(dt/(1/120))),h=dt/steps;
      // Integrate the coupled pair together so the tip sees the same trajectory at every FPS.
      for(let i=0;i<steps;i++){
        advanceSpring(ear.fold,target,h,c.stiffness,s.reducedMotion?c.reducedDamping:c.damping);
        advanceSpring(ear.tip,clampFold(ear.fold.value),h,c.tipStiffness,s.reducedMotion?c.reducedDamping:c.tipDamping);
      }
      const fold=clampFold(ear.fold.value),tip=clampFold(ear.tip.value);
      s[`earFold${side}`]=fold;s[`earFoldTip${side}`]=tip;
      s[`ear${side}`]+=(side==='Left'?-1:1)*fold*c.baseReaction;
    }
  }
}
