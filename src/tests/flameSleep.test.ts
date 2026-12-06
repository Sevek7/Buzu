import {describe,it,expect} from 'vitest';
import {flameSleepPose} from '../flame/flameSleep';

describe('sequential rising sleep letters',()=>{
  it('rises diagonally, fades at the top and respawns invisibly at the bottom',()=>{
    const early=flameSleepPose(3.3*.2,0),late=flameSleepPose(3.3*.85,0);
    expect(late.y).toBeLessThan(early.y-75);expect(late.x).toBeGreaterThan(early.x);expect(late.opacity).toBeLessThan(early.opacity);
    expect(flameSleepPose(3.3*.999,0).opacity).toBeLessThan(.001);
    expect(flameSleepPose(3.3,0)).toEqual(flameSleepPose(0,0));expect(flameSleepPose(3.3,0).opacity).toBe(0);
    expect(flameSleepPose(3.3,0).y).toBe(290);
    expect(flameSleepPose(4.4,0).y).toBeCloseTo(flameSleepPose(0,1).y,8);
  });
  it('staggers all three letters and keeps recycling fades continuous',()=>{
    expect(new Set([0,1,2].map(i=>flameSleepPose(.2,i).y)).size).toBe(3);
    for(let i=0;i<3;i++){
      let previous=flameSleepPose(0,i);
      for(let frame=1;frame<=840;frame++){
        const next=flameSleepPose(frame/120,i);expect(Math.abs(next.opacity-previous.opacity)).toBeLessThan(.03);
        if(next.y>previous.y+100){expect(previous.opacity).toBeLessThan(.001);expect(next.opacity).toBeLessThan(.001);}
        previous=next;
      }
      expect(flameSleepPose(0,i,true)).toEqual(flameSleepPose(100,i,true));expect(flameSleepPose(0,i,true).opacity).toBe(1);
    }
    expect(flameSleepPose(NaN,0)).toEqual(flameSleepPose(0,0));
  });
});
