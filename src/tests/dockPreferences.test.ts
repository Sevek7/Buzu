import { describe, expect, it } from 'vitest';
import { dividerPosition, dockGroups, dockRailItems, dockThemes, groupPinnedApp, isFolder, matchDockWindows, parseDockPreferences, splitWindowsPins, type DockApp, type DockWindow } from '../desktop/dockPreferences';

const a = `exe:${'a'.repeat(64)}`;
const b = `app:${'b'.repeat(64)}`;
const c = `app:${'c'.repeat(64)}`;
const folderId = 'folder:61e34eac-f072-4562-9388-4531475796ae';
const missing = `app:${'e'.repeat(64)}`;
const installed: DockApp[] = [{ id: 1, name: 'Editor', key: a }, { id: 2, name: 'Calculator', key: b }];
const windowRow = (id: string, app_key: string): DockWindow => ({ id, app_key, title: id, app: 'editor', active: false });
const suggestions = { enabled: true, disabled: [], hidden: [], sitePins: [], mappings: {} };
const modes = { active: 'everyday', activeSet: null, sets: [], apps: {}, focusUntil: null };

describe('daily-use taskbar', () => {
  it('joins launcher windows and alternate executable paths to their original pins', () => {
    const newPath = `exe:${'d'.repeat(64)}`;
    const catalog = [{ ...installed[0]!, registered_keys: [c] }, installed[1]!];
    const launched = { ...windowRow('Launcher', newPath), registered_key: c };
    const linked = { ...windowRow('Short path', newPath), executable_key: a };
    const pinned = dockGroups(matchDockWindows([launched, linked], catalog), catalog, [a]);
    expect(pinned.map(group => [group.key, group.pinned, group.windows.length])).toEqual([[a, true, 2]]);
    expect(pinned[0]!.windows.map(window => window.id)).toEqual(['Launcher', 'Short path']);
  });

  it('matches packages first and keeps same-name or ambiguously registered apps separate', () => {
    const other = `exe:${'d'.repeat(64)}`;
    const catalog = [
      { ...installed[0]!, registered_keys: [c] },
      installed[1]!,
      { id: 3, name: installed[0]!.name, key: other, registered_keys: [c] },
    ];
    const rows = [
      { ...windowRow('Package', b), executable_key: a },
      { ...windowRow('Alternate install', other), registered_key: c },
      { ...windowRow('Unknown launch target', missing), registered_key: c },
      { ...windowRow('Unlisted package with a known executable', c), executable_key: a },
    ];
    expect(matchDockWindows(rows, catalog).map(row => row.app_key)).toEqual([b, other, missing, a]);
  });

  it('keeps pins in their saved order and gives multiple windows one app entry', () => {
    const first = windowRow('Document 1', a);
    const second = windowRow('Document 2', a);
    const later = windowRow('Unregistered window', 'window:unknown');
    const groups = dockGroups([first, second, later], installed, [b, a, missing]);
    expect(groups.map(group => [group.key, group.pinned, group.windows.length])).toEqual([
      [b, true, 0], [a, true, 2], ['window:unknown', false, 1],
    ]);
    expect(groups[1].windows).toEqual([first, second]);
  });

  it('preserves valid preferences and ignores malformed IDs and unsupported themes', () => {
    expect(dockThemes).toHaveLength(8);
    expect(parseDockPreferences({ theme: 'copper', pins: [a, a, 1, b, 'C:\\tool.exe'] })).toEqual({ theme: 'copper', pins: [a, b], folders: [], dividers: [], suggestions, modes, contextControls: true, keepOpenAppsInModes: true, magnifyIcons: true });
    expect(parseDockPreferences({ theme: 'removed', pins: 'invalid', contextControls: false, keepOpenAppsInModes: false, magnifyIcons: false })).toEqual({ theme: 'glass', pins: [], folders: [], dividers: [], suggestions, modes, contextControls: false, keepOpenAppsInModes: false, magnifyIcons: false });
  });

  it('converts Windows separators to saved positions without reordering apps', () => {
    const setId = 'set:61e34eac-f072-4562-9388-4531475796ae';
    const separator = `exe:${'f'.repeat(64)}`;
    const { apps, dividers } = splitWindowsPins([a, separator, b, c, missing], [separator, missing], setId);
    expect(apps).toEqual([a, b, c]);
    expect(dividers).toEqual([
      { id: `divider:${separator}`, anchor: b, side: 'before', setId },
      { id: `divider:${missing}`, anchor: c, side: 'after', setId },
    ]);
    expect(dividers.map(divider => dividerPosition(apps, divider))).toEqual([1, 3]);
    expect(dividerPosition(apps, { anchor: a, side: 'after' })).toBe(1);
    expect(dividerPosition([a], dividers[0])).toBe(-1);
    const saved = parseDockPreferences({ modes: { sets: [{ id: setId, name: 'Legacy Lane', apps }] }, dividers });
    expect(parseDockPreferences(JSON.parse(JSON.stringify(saved))).dividers).toEqual(dividers);
    expect(parseDockPreferences({ dividers }).dividers).toEqual([]);
  });

  it('replaces grouped pins with a single rail entry and preserves their running windows', () => {
    const prefs = parseDockPreferences({ pins: [a, c, b] });
    const next = groupPinnedApp(prefs, a, b, 'Utilities', folderId)!;
    expect(next.pins).toEqual([c, b, a]);
    expect(next.folders).toEqual([{ id: folderId, name: 'Utilities', members: [b, a] }]);
    const open = windowRow('Editor window', a);
    const rail = dockRailItems(dockGroups([open], [...installed, { id: 3, name: 'Notes', key: c }], next.pins), next.folders);
    expect(rail.map(item => item.key)).toEqual([c, folderId]);
    expect(isFolder(rail[1]) && rail[1].members.map(member => member.name)).toEqual(['Calculator', 'Editor']);
    expect(rail[1].windows).toEqual([open]);
    const expanded = groupPinnedApp(next, c, folderId, 'Ignored', 'unused')!;
    expect(expanded.folders).toEqual([{ id: folderId, name: 'Utilities', members: [b, a, c] }]);
  });

  it('dissolves groups when only one member remains and ignores unpinned drop sources', () => {
    const prefs = parseDockPreferences({ pins: [a, b], folders: [{ id: folderId, name: 'Utilities', members: [a, a, b, missing] }] });
    expect(prefs.folders[0].members).toEqual([a, b]);
    expect(groupPinnedApp(prefs, missing, folderId, '', folderId)).toBeNull();
    expect(groupPinnedApp(prefs, a, folderId, '', folderId)).toBeNull();
    expect(parseDockPreferences({ ...prefs, pins: [a] })).toEqual({ theme: 'glass', pins: [a], folders: [], dividers: [], suggestions, modes, contextControls: true, keepOpenAppsInModes: true, magnifyIcons: true });
  });
});
