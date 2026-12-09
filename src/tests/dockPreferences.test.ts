import { describe, expect, it } from 'vitest';
import { everydaySetup, dividerPosition, dockGroups, dockRailItems, dockThemes, groupPinnedApp, isFolder, matchDockWindows, parseDockPreferences, splitWindowsPins, type DockApp, type DockWindow } from '../desktop/dockPreferences';
import { windowsPinGroups } from '../desktop/dockModes';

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
  it('keeps an imported Explorer pin in place and shows its running windows on that tile', () => {
    const explorerPath = `exe:${'d'.repeat(64)}`;
    const imported = { id: 3, name: 'File Explorer', key: c, shell_executable_key: explorerPath };
    const explorer = { id: 4, name: 'File Explorer', key: explorerPath };
    const catalog = [...installed, imported, explorer];
    const open = [
      { ...windowRow('Home', explorerPath), active: true },
      windowRow('Documents', explorerPath),
    ];
    const order = [c, a];
    const matched = matchDockWindows(open, catalog, order);
    const legacyLane = windowsPinGroups(dockGroups(matched, catalog, []), catalog, order, true);
    expect(legacyLane.map(group => [group.key, group.windows.length])).toEqual([[c, 2], [a, 0]]);
    expect(legacyLane[0].windows.map(window => [window.id, window.active])).toEqual([
      ['Home', true], ['Documents', false],
    ]);
    expect(matchDockWindows(open, catalog, [explorerPath])).toEqual(open);
    const unrelated = { ...windowRow('Hosted app', b), executable_key: explorerPath };
    expect(matchDockWindows([unrelated], catalog, order)).toEqual([unrelated]);
  });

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

  it('joins windows to imported Windows pins by app ID without merging different apps', () => {
    // Shape of one real Windows taskbar: two Chrome profile shortcuts, WhatsApp and
    // WhatsApp Beta packages, and a Teams work-account shortcut.
    const key = (prefix: 'app' | 'exe', letter: string) => `${prefix}:${letter.repeat(64)}`;
    const chrome = key('exe', '1');
    const [profile4, profile10, profile1] = [key('app', '2'), key('app', '3'), key('app', '4')];
    const [chromePin4, chromePin10] = [key('app', '5'), key('app', '6')];
    const [whatsApp, whatsAppBeta] = [key('app', '7'), key('app', '8')];
    const [teams, teamsWork, teamsWorkPin] = [key('app', '9'), key('app', 'a'), key('app', 'f')];
    const catalog: DockApp[] = [
      { id: 1, name: 'Google Chrome', key: chrome },
      { id: 2, name: 'WhatsApp', key: whatsApp },
      { id: 3, name: 'WhatsApp Beta', key: whatsAppBeta },
      { id: 4, name: 'Microsoft Teams', key: teams },
      { id: 5, name: 'Me - Chrome', key: chromePin4, registered_keys: [profile4] },
      { id: 6, name: 'Me (Work) - Chrome', key: chromePin10, registered_keys: [profile10] },
      { id: 7, name: 'Microsoft Teams - Work', key: teamsWorkPin, registered_keys: [teamsWork] },
    ];
    const order = [chromePin4, whatsApp, whatsAppBeta, teamsWorkPin, chromePin10];
    const rows: DockWindow[] = [
      { ...windowRow('Chrome profile 4', chrome), registered_key: profile4 },
      { ...windowRow('Chrome profile 10', chrome), registered_key: profile10 },
      { ...windowRow('Unpinned Chrome profile', chrome), registered_key: profile1 },
      windowRow('WhatsApp Beta', whatsAppBeta),
      { ...windowRow('Teams work chat', teamsWork), process_key: teams },
    ];
    const lane = windowsPinGroups(dockGroups(matchDockWindows(rows, catalog, order), catalog, []), catalog, order, true);
    expect(lane.map(group => [group.key, group.windows.map(window => window.id)])).toEqual([
      [chromePin4, ['Chrome profile 4']],
      [whatsApp, []],
      [whatsAppBeta, ['WhatsApp Beta']],
      [teamsWorkPin, ['Teams work chat']],
      [chromePin10, ['Chrome profile 10']],
      [chrome, ['Unpinned Chrome profile']],
    ]);
    // Without the work shortcut, the Teams window joins the Teams app it runs in.
    const plain = catalog.filter(app => app.key !== teamsWorkPin);
    expect(matchDockWindows([rows[4]!], plain, [teams]).map(row => row.app_key)).toEqual([teams]);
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
    expect(parseDockPreferences({ theme: 'copper', pins: [a, a, 1, b, 'C:\\tool.exe'] })).toEqual({ theme: 'copper', pins: [a, b], folders: [], dividers: [], suggestions, modes, contextControls: true, keepOpenAppsInModes: true, magnifyIcons: true, setupChoice: 'existing' });
    expect(parseDockPreferences({ theme: 'removed', pins: 'invalid', contextControls: false, keepOpenAppsInModes: false, magnifyIcons: false })).toEqual({ theme: 'glass', pins: [], folders: [], dividers: [], suggestions, modes, contextControls: false, keepOpenAppsInModes: false, magnifyIcons: false, setupChoice: 'existing' });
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
    expect(parseDockPreferences({ ...prefs, pins: [a] })).toEqual({ theme: 'glass', pins: [a], folders: [], dividers: [], suggestions, modes, contextControls: true, keepOpenAppsInModes: true, magnifyIcons: true, setupChoice: 'existing' });
  });
});

describe('first taskbar setup', () => {
  const sep = `exe:${'9'.repeat(64)}`;
  const set = 'set:12345678-1234-1234-1234-123456789abc';
  it('asks only a brand-new taskbar, never a saved one', () => {
    expect(parseDockPreferences(null).setupChoice).toBeNull();
    expect(parseDockPreferences({ pins: [a] }).setupChoice).toBe('existing');
    expect(parseDockPreferences({ setupChoice: null }).setupChoice).toBeNull();
    expect(parseDockPreferences({ setupChoice: 'fresh' }).setupChoice).toBe('fresh');
    expect(parseDockPreferences({ setupChoice: 'bogus' }).setupChoice).toBeNull();
  });
  it('copies Windows pins into Everyday in order, keeping working sets', () => {
    const before = parseDockPreferences({
      pins: [b], dividers: [{ id: `divider:${sep}`, anchor: a, side: 'before', setId: set }],
      modes: { active: 'focus', activeSet: set, sets: [{ id: set, name: 'Legacy Lane', apps: [a], context: null, source: 'windows-taskbar' }] },
    });
    const after = parseDockPreferences({ ...before, ...everydaySetup(before, 'windows', { keys: [b, sep, a], dividerKeys: [sep] }) });
    expect(after.pins).toEqual([b, a]);
    expect(after.modes.active).toBe('everyday');
    expect(after.modes.activeSet).toBeNull();
    expect(after.modes.sets).toHaveLength(1);
    expect(after.dividers).toEqual(expect.arrayContaining([{ id: `divider:${sep}`, anchor: a, side: 'before', setId: set }]));
    expect(after.dividers.some(divider => !divider.setId && divider.anchor === a)).toBe(true);
    expect(after.setupChoice).toBe('windows');
  });
  it('starts fresh with no pins so only open apps show', () => {
    const before = parseDockPreferences({ pins: [a, b] });
    const after = parseDockPreferences({ ...before, ...everydaySetup(before, 'fresh') });
    expect(after.pins).toEqual([]);
    expect(after.setupChoice).toBe('fresh');
  });
});
