import {describe,it,expect} from 'vitest';
import offers from '../chat/localModels.json';
import {findSections} from '../desktop/dashboardSections';
// Catalog and privacy boundary are shared data contracts, not copies of the UI implementation.
describe('local model distribution and discovery',()=>{
 it('has distinct sizes, one balanced default, and only local registry tags',()=>{expect(offers.length).toBe(4);expect(new Set(offers.map(m=>m.id)).size).toBe(offers.length);expect(offers.filter(m=>m.recommended).map(m=>m.id)).toEqual(['qwen3.5:4b']);expect(offers.every(m=>m.approximateBytes>0&&!m.id.includes('cloud'))).toBe(true)});
 it('makes retention, model downloads and idle sleep discoverable',()=>{expect(findSections('retention').map(s=>s.id)).toContain('privacy');expect(findSections('download').map(s=>s.id)).toContain('models');expect(findSections('idle').map(s=>s.id)).toContain('performance')});
});
