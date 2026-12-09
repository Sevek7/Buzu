import {describe,expect,it} from 'vitest';
import {fittedHomeHeight,ISLAND_MAX_HEIGHT,ISLAND_MIN_HEIGHT} from '../desktop/islandFit';
describe('open island height',()=>{
  it('fits Home content with no empty band',()=>{
    expect(fittedHomeHeight(150.2,96)).toBe(247);
    expect(fittedHomeHeight(240,96)).toBe(336);
  });
  it('stays within the native bounds',()=>{
    expect(fittedHomeHeight(10,20)).toBe(ISLAND_MIN_HEIGHT);
    expect(fittedHomeHeight(900,96)).toBe(ISLAND_MAX_HEIGHT);
    expect(fittedHomeHeight(Number.NaN,96)).toBe(ISLAND_MAX_HEIGHT);
  });
});
