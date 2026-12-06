import {describe,expect,it} from 'vitest';
import {desktopDefaults,desktopPointerClient,shouldPauseDesktop} from '../desktop/desktopState';
import expressionCatalog from '../desktop/expressionCatalog.json';
import {flameExpressions,expressionLabels} from '../flame/flameDesign';
describe('native desktop lifecycle projection',()=>{
 it('projects desktop client pixels across mixed DPI and preserves off-window/negative positions',()=>{
  expect(desktopPointerClient({x:-3000,y:1800},1.5)).toEqual({x:-2000,y:1200});
  expect(desktopPointerClient({x:500,y:-250},1.25)).toEqual({x:400,y:-200});
  expect(desktopPointerClient({x:20,y:30},0)).toEqual({x:20,y:30});
  expect(desktopPointerClient({x:NaN,y:0},1)).toBe(null);
  expect(desktopDefaults().settings.island.tracking).toBe('head');
 });
 it('keeps every native menu expression and label identical to the studio registry',()=>{
  expect(expressionCatalog).toEqual(flameExpressions.map(id=>({id,label:expressionLabels[id]})));
  expect(new Set(expressionCatalog.map(entry=>entry.id)).size).toBe(flameExpressions.length);
 });
 it('uses a separate small head-only 30 FPS baseline',()=>{
  expect(desktopDefaults().settings).toMatchObject({width:220,headOnly:true,fps:30});
 });
 it('freezes hidden/suspended work without erasing manual pause on restore',()=>{
  const state=desktopDefaults();expect(shouldPauseDesktop(state)).toBe(false);
  state.visible=false;expect(shouldPauseDesktop(state)).toBe(true);
  state.paused=true;state.visible=true;expect(shouldPauseDesktop(state)).toBe(true);
  state.paused=false;state.suspended=true;expect(shouldPauseDesktop(state)).toBe(true);
  state.suspended=false;expect(shouldPauseDesktop(state)).toBe(false);
 });
});
