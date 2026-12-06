import {describe,it,expect} from 'vitest';
import {flameSteamPose} from '../flame/flameSteam';

describe('rising flame steam on the shared character phase',()=>{
  it('rises, fades away, and recycles only while invisible',()=>{
    const early=flameSteamPose(2.3*.2,0),late=flameSteamPose(2.3*.8,0);
    expect(late.y).toBeLessThan(early.y-60);expect(late.opacity).toBeLessThan(early.opacity);
    expect(flameSteamPose(2.3*.999,0).opacity).toBeLessThan(.001);
    expect(flameSteamPose(2.3,0).opacity).toBe(0);expect(flameSteamPose(2.3,0).y).toBe(280);
    expect(flameSteamPose(2.3*1.2,0).y).toBeCloseTo(early.y,8);
    expect(new Set([0,1,2,3].map(i=>flameSteamPose(.3,i).opacity)).size).toBe(4);
  });
  it('keeps fade changes smooth and has static readable reduced-motion wisps',()=>{
    for(let i=0;i<4;i++){
      let previous=flameSteamPose(0,i);
      for(let frame=1;frame<=600;frame++){
        const next=flameSteamPose(frame/120,i);
        expect(Math.abs(next.opacity-previous.opacity)).toBeLessThan(.04);
        if(next.y>previous.y+50){expect(previous.opacity).toBeLessThan(.002);expect(next.opacity).toBeLessThan(.002);}
        previous=next;
      }
      expect(flameSteamPose(0,i,true)).toEqual(flameSteamPose(200,i,true));
    }
    expect(flameSteamPose(0,0,true).opacity).toBeGreaterThan(0);expect(flameSteamPose(NaN,0)).toEqual(flameSteamPose(0,0));
  });
});
