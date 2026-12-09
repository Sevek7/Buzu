import { describe, expect, it } from 'vitest';
import { railWithinLimit, defaultModeApps, modeApps, visibleModeGroups, windowsPinGroups } from '../desktop/dockModes';
import { dockGroups, parseDockPreferences, type DockApp, type DockWindow } from '../desktop/dockPreferences';

const [reader, browser, studio, steam, game] = ['a', 'b', 'c', 'd', 'e'].map(key => `exe:${key.repeat(64)}`);
const installed: DockApp[] = [
  { id: 1, name: 'PDFgear', key: reader },
  { id: 2, name: 'Firefox', key: browser },
  { id: 3, name: 'Blender', key: studio },
  { id: 4, name: 'Steam', key: steam },
];
const windows: DockWindow[] = [
  { id: 'a', app_key: game, title: 'The game', app: 'my-game', active: true },
  { id: 'b', app_key: 'window:temporary', title: 'Temporary', app: 'unknown', active: false },
];

describe('manual taskbar modes', () => {
  it('keeps Legacy Lane in Windows pin order ahead of other open apps', () => {
    const id = 'set:61e34eac-f072-4562-9388-4531475796ae';
    const prefs = parseDockPreferences({ pins: [studio], modes: { activeSet: id, sets: [
      { id, name: 'Legacy Lane', source: 'windows-taskbar', apps: [browser, reader, studio], context: null },
    ] } });
    const [set] = prefs.modes.sets;
    const groups = dockGroups(windows, installed, prefs.pins);
    expect(set.source).toBe('windows-taskbar');
    expect(windowsPinGroups(groups, installed, set.apps, true).map(group => group.key))
      .toEqual([browser, reader, studio, game, 'window:temporary']);
    expect(windowsPinGroups(groups, installed, set.apps, false).map(group => group.key)).toEqual([browser, reader, studio]);
    expect(prefs.pins).toEqual([studio]);
  });
  it('keeps mode app selections separate from regular pins when loading old or invalid settings', () => {
    const stored = parseDockPreferences({ pins: [studio, steam], modes: {
      active: 'invalid', apps: { focus: [studio, studio, 'window:temporary'], study: [], gaming: [game] },
      focusUntil: Date.now() + 10_000,
    } });
    expect(stored.pins).toEqual([studio, steam]);
    expect(stored.modes).toEqual({
      active: 'everyday', activeSet: null, sets: [], apps: { focus: [studio], study: [], gaming: [game] }, focusUntil: null,
    });
  });

  it('checks timer storage against the active mode and accepts a valid running timer', () => {
    const deadline = Date.now() + 20_000;
    expect(parseDockPreferences({ modes: { active: 'focus', focusUntil: deadline } }).modes.focusUntil).toBe(deadline);
    expect(parseDockPreferences({ modes: { active: 'study', focusUntil: deadline } }).modes.focusUntil).toBeNull();
    expect(parseDockPreferences({ modes: { active: 'focus', focusUntil: Infinity } }).modes.focusUntil).toBeNull();
  });

  it('round-trips an active working set with validated apps and context', () => {
    const id = 'set:61e34eac-f072-4562-9388-4531475796ae';
    const second = 'set:61e34eac-f072-4562-9388-4531475796af';
    const modes = parseDockPreferences({ modes: {
      active: 'focus', activeSet: id, focusUntil: Date.now() + 10_000, apps: { focus: [browser] },
      sets: [
        { id, name: ' Design ', apps: [studio, studio, 'window:temporary'], context: 'design' },
        { id: second, name: 'design', apps: [], context: 'study' },
        { id: 'invalid', name: 'Other', apps: [], context: 'development' },
      ],
    } }).modes;
    expect(modes).toEqual({
      active: 'focus', activeSet: id, focusUntil: null, apps: { focus: [browser] },
      sets: [{ id, name: 'Design', apps: [studio], context: 'design' }],
    });
    expect(parseDockPreferences({ modes: { ...modes, sets: [] } }).modes).toEqual({
      ...modes, activeSet: null, sets: [],
    });
  });

  it('gives Study and Gaming local defaults and makes a running game available for manual selection', () => {
    const catalog = modeApps(installed, windows);
    expect(defaultModeApps('study', catalog)).toEqual([browser, reader]);
    expect(defaultModeApps('gaming', catalog)).toEqual([steam]);
    expect(defaultModeApps('focus', catalog)).toEqual([]);
    expect(catalog.map(app => app.key)).toContain(game);
    expect(catalog.map(app => app.key)).not.toContain('window:temporary');
  });

  it('preserves selected open windows and shows selected installed apps without pinning them', () => {
    const groups = dockGroups(windows, installed, [studio, steam]);
    const projected = visibleModeGroups(groups, installed, new Set([steam, game, reader]), false);
    expect(projected.map(group => [group.key, group.pinned, group.windows.length])).toEqual([
      [steam, true, 0], [game, false, 1], [reader, false, 0],
    ]);
    expect(groups.map(group => group.key)).toEqual([studio, steam, game, 'window:temporary']);
  });

  it('keeps open apps first and drops an out-of-mode app once its last window closes', () => {
    const blender = { id: 'editor', app_key: studio, title: 'Scene', app: 'blender', active: false };
    const allowed = new Set([steam, game, reader]);
    const project = (live: DockWindow[]) => visibleModeGroups(dockGroups(live, installed, [studio, steam]), installed, allowed, true);
    const projected = project([blender, ...windows]);
    expect(projected.map(group => group.key)).toEqual([studio, game, 'window:temporary', steam, reader]);
    expect(projected[0].windows).toEqual([blender]);
    expect(project(windows).map(group => group.key)).toEqual([game, 'window:temporary', steam, reader]);
    expect(allowed).toEqual(new Set([steam, game, reader]));
  });
});

describe('rail space', () => {
  const item = (key: string, open = false) => ({ key, windows: open ? [{}] : [] });
  it('keeps open apps on the rail when pins fill it (Everyday with many pins)', () => {
    const pins = ['p1', 'p2', 'p3', 'p4', 'p5', 'p6', 'p7', 'p8'].map(key => item(key));
    const rail = [...pins, item('chrome-work', true), item('whatsapp', true)];
    expect(railWithinLimit(rail, 6).map(entry => entry.key)).toEqual(['p1', 'p2', 'p3', 'p4', 'chrome-work', 'whatsapp']);
  });
  it('always shows the window in front, then other open apps, keeping order', () => {
    const rail = [item('a'), item('b', true), item('c'), item('d', true), item('e', true)];
    expect(railWithinLimit(rail, 2, entry => entry.key === 'e').map(entry => entry.key)).toEqual(['b', 'e']);
    expect(railWithinLimit(rail, 9).map(entry => entry.key)).toEqual(['a', 'b', 'c', 'd', 'e']);
  });
});
