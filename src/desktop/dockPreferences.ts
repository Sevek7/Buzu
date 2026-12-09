import { isDockAppKey, parseDockSuggestionPreferences, type DockSuggestionPreferences } from './dockSuggestions';
import { parseDockModePreferences, type DockModePreferences } from './dockModes';

export const dockThemes = [
  { id: 'glass', label: 'Smoked Glass', swatches: ['#546275', '#1b232d', '#e4ccff'] },
  { id: 'aurora', label: 'Aurora', swatches: ['#2a6764', '#1e2545', '#b7f4d5'] },
  { id: 'frost', label: 'Frosted Light', swatches: ['#eef5fb', '#bbcddb', '#23558b'] },
  { id: 'paper', label: 'Warm Paper', swatches: ['#fbecce', '#d8bb91', '#88462a'] },
  { id: 'oled', label: 'OLED Black', swatches: ['#2b2d32', '#08090b', '#ffffff'] },
  { id: 'terminal', label: 'Terminal', swatches: ['#244137', '#0a1611', '#9bef8d'] },
  { id: 'copper', label: 'Copper', swatches: ['#64443a', '#291c1a', '#ffbb86'] },
  { id: 'contrast', label: 'High Contrast', swatches: ['#454545', '#000000', '#fff467'] },
] as const;

export type DockTheme = typeof dockThemes[number]['id'];
export interface DockFolder { id: string; name: string; members: string[] }
export interface DockDivider {
  id: string;
  anchor: string;
  side: 'before' | 'after';
  setId?: string;
}
export interface DockPreferences {
  theme: DockTheme;
  pins: string[];
  folders: DockFolder[];
  dividers: DockDivider[];
  contextControls: boolean;
  keepOpenAppsInModes: boolean;
  magnifyIcons: boolean;
  suggestions: DockSuggestionPreferences;
  modes: DockModePreferences;
  /** How the taskbar was first set up. Null only for a brand-new taskbar that hasn't asked yet. */
  setupChoice: DockSetupChoice | null;
}
export type DockSetupChoice = 'windows' | 'fresh' | 'existing';
const setupChoices: readonly DockSetupChoice[] = ['windows', 'fresh', 'existing'];
export const dockStorageKey = 'buzu.taskbar.v1';
export const dockFolderNameLimit = 48;
const validFolderId = /^folder:[a-f0-9-]{36}$/;
const dividerId = /^divider:(?:[a-f0-9-]{36}|(?:app|exe):[a-f0-9]{64})$/;
const maxPins = 128;

export function parseDockPreferences(value: unknown): DockPreferences {
  const stored = typeof value === 'object' && value !== null ? value as Partial<DockPreferences> : {};
  const theme = dockThemes.find(candidate => candidate.id === stored.theme)?.id ?? 'glass';
  const pins = Array.isArray(stored.pins)
    ? [...new Set(stored.pins.filter(isDockAppKey))].slice(0, maxPins)
    : [];
  const folders: DockFolder[] = [];
  const claimed = new Set<string>();
  const ids = new Set<string>();
  for (const folder of Array.isArray(stored.folders) ? stored.folders : []) {
    if (!folder || typeof folder.id !== 'string' || !validFolderId.test(folder.id)
      || ids.has(folder.id) || !Array.isArray(folder.members)) continue;
    const candidates = new Set(folder.members);
    const members = pins.filter(key => candidates.has(key) && !claimed.has(key));
    if (members.length < 2) continue;
    const name = typeof folder.name === 'string'
      ? folder.name.replace(/[\x00-\x1f\x7f]/g, '').trim().slice(0, dockFolderNameLimit)
      : '';
    folders.push({ id: folder.id, name: name || 'App group', members });
    ids.add(folder.id);
    for (const key of members) claimed.add(key);
  }
  const modes = parseDockModePreferences(stored.modes);
  const dividers: DockDivider[] = [];
  const dividerIds = new Set<string>();
  const setIds = new Set(modes.sets.map(set => set.id));
  for (const divider of Array.isArray(stored.dividers) ? stored.dividers : []) {
    if (dividers.length >= maxPins) break;
    if (!divider || typeof divider.id !== 'string' || !dividerId.test(divider.id) || dividerIds.has(divider.id)
      || !(isDockAppKey(divider.anchor) || ids.has(divider.anchor))
      || (divider.side !== 'before' && divider.side !== 'after')
      || (divider.setId !== undefined && !setIds.has(divider.setId))) continue;
    const { id, anchor, side, setId } = divider;
    dividers.push({ id, anchor, side, ...(setId && { setId }) });
    dividerIds.add(id);
  }
  return {
    theme, pins, folders, dividers, contextControls: stored.contextControls !== false,
    keepOpenAppsInModes: stored.keepOpenAppsInModes !== false,
    magnifyIcons: stored.magnifyIcons !== false,
    suggestions: parseDockSuggestionPreferences(stored.suggestions), modes,
    // Saved taskbars from before this question count as already set up, so nobody is asked twice.
    setupChoice: setupChoices.find(choice => choice === stored.setupChoice)
      ?? (value === null || value === undefined || 'setupChoice' in stored ? null : 'existing'),
  };
}

export function splitWindowsPins(keys: string[], dividerKeys: string[], setId: string) {
  const separators = new Set(dividerKeys);
  const apps: string[] = [];
  const dividers: DockDivider[] = [];
  let pending: string | undefined;
  for (const key of keys) {
    if (separators.has(key)) {
      pending ??= key;
      continue;
    }
    if (pending) dividers.push({ id: `divider:${pending}`, anchor: key, side: 'before', setId });
    apps.push(key);
    pending = undefined;
  }
  const last = apps.at(-1);
  if (pending && last) dividers.push({ id: `divider:${pending}`, anchor: last, side: 'after', setId });
  return { apps, dividers };
}

/**
 * Everyday shows its pins plus whatever is open. "windows" copies the Windows
 * taskbar pins, in order and with their separators; "fresh" starts with no pins
 * so only open apps appear. Working sets, including Legacy Lane, are kept.
 */
export function everydaySetup(preferences: DockPreferences, choice: 'windows' | 'fresh',
  windowsPins: { keys: string[]; dividerKeys: string[] } = { keys: [], dividerKeys: [] }): Partial<DockPreferences> {
  const split = choice === 'windows' ? splitWindowsPins(windowsPins.keys, windowsPins.dividerKeys, '') : { apps: [], dividers: [] };
  const dividers: DockDivider[] = [
    ...preferences.dividers.filter(divider => divider.setId),
  ];
  // Legacy Lane may already use the separator's ID, so Everyday's copies get their own.
  for (const { id, anchor, side } of split.dividers) {
    dividers.push({ id: dividers.some(divider => divider.id === id) ? `divider:${crypto.randomUUID()}` : id, anchor, side });
  }
  return {
    pins: split.apps, folders: [], dividers, setupChoice: choice,
    modes: { ...preferences.modes, active: 'everyday', activeSet: null, focusUntil: null },
  };
}

export function dividerPosition(keys: string[], divider: Pick<DockDivider, 'anchor' | 'side'>) {
  const index = keys.indexOf(divider.anchor);
  return index < 0 ? -1 : index + Number(divider.side === 'after');
}

export function readDockPreferences(): DockPreferences {
  try { return parseDockPreferences(JSON.parse(localStorage.getItem(dockStorageKey) ?? 'null')); }
  catch { return parseDockPreferences(null); }
}

export function updateDockPreferences(patch: Partial<DockPreferences>): DockPreferences {
  const next = parseDockPreferences({ ...readDockPreferences(), ...patch });
  localStorage.setItem(dockStorageKey, JSON.stringify(next));
  return next;
}

export interface DockWindow {
  id: string;
  app_key: string;
  registered_key?: string;
  executable_key?: string;
  process_key?: string;
  title: string;
  app: string;
  active: boolean;
}
export interface DockApp {
  id: number;
  name: string;
  key: string;
  registered_keys?: string[];
  shell_executable_key?: string;
}

export function matchDockWindows(windows: DockWindow[], apps: DockApp[], preferredPins: readonly string[] = []): DockWindow[] {
  const installed = new Set(apps.map(app => app.key));
  const registrations = new Map<string, string | null>();
  const pinned = new Set(preferredPins);
  const shellPins = new Map<string, string | null>();
  for (const app of apps) {
    for (const id of app.registered_keys ?? []) {
      if (!registrations.has(id)) registrations.set(id, app.key);
      else if (registrations.get(id) !== app.key) registrations.set(id, null);
    }
    const executable = app.shell_executable_key;
    if (executable && pinned.has(app.key)) {
      if (!shellPins.has(executable)) shellPins.set(executable, app.key);
      else if (shellPins.get(executable) !== app.key) shellPins.set(executable, null);
    }
  }
  return windows.map(window => {
    const declared = window.registered_key && registrations.get(window.registered_key);
    if (declared) return { ...window, app_key: declared };
    // A pinned shortcut can declare a packaged ID that no installed app lists,
    // such as Teams' work account. Its windows belong on that pin.
    if (window.app_key.startsWith('app:') && !pinned.has(window.app_key)) {
      const owner = registrations.get(window.app_key);
      if (owner) return { ...window, app_key: owner };
    }
    // Otherwise fall back to the ID of the process that owns the window.
    if (window.process_key && !installed.has(window.app_key)) {
      const owner = installed.has(window.process_key) ? window.process_key : registrations.get(window.process_key);
      if (owner) return { ...window, app_key: owner };
    }
    if (!window.registered_key && window.app_key.startsWith('exe:')) {
      const executable = window.executable_key ?? window.app_key;
      const shellPin = shellPins.get(executable);
      if (shellPin && !pinned.has(window.app_key) && !pinned.has(executable)) {
        return { ...window, app_key: shellPin };
      }
    }
    if (installed.has(window.app_key) || !window.executable_key) return window;
    if (!window.app_key.startsWith('exe:') && !installed.has(window.executable_key)) return window;
    return { ...window, app_key: window.executable_key };
  });
}
export interface DockGroup {
  key: string;
  name: string;
  app?: DockApp;
  windows: DockWindow[];
  pinned: boolean;
}

export interface DockFolderTile extends DockGroup {
  folder: DockFolder;
  members: DockGroup[];
}

export type DockRailItem = DockGroup | DockFolderTile;

export function isFolder(item: DockRailItem): item is DockFolderTile {
  return 'folder' in item;
}

export function dockRailItems(groups: DockGroup[], folders: DockFolder[]): DockRailItem[] {
  const byKey = new Map(groups.map(group => [group.key, group]));
  const memberTiles = new Map<string, DockFolderTile>();
  for (const folder of folders) {
    const members = folder.members.flatMap(key => {
      const member = byKey.get(key);
      return member ? [member] : [];
    });
    if (members.length < 2) continue;
    const tile: DockFolderTile = {
      key: folder.id, name: folder.name, folder, members, pinned: true,
      windows: members.flatMap(member => member.windows),
    };
    for (const member of members) memberTiles.set(member.key, tile);
  }
  return [...new Set(groups.map(group => memberTiles.get(group.key) ?? group))];
}

export function groupPinnedApp(
  preferences: DockPreferences, source: string, target: string, name: string, newId: string,
): DockPreferences | null {
  const { pins, folders } = preferences;
  if (!pins.includes(source) || source === target) return null;
  const destination = folders.find(folder => folder.id === target || folder.members.includes(target));
  const members = destination?.members ?? (pins.includes(target) ? [target] : []);
  if (!members.length || members.includes(source)) return null;
  const id = destination?.id ?? newId;
  const nextFolders = folders.filter(folder => folder.id !== id).map(folder => ({
    ...folder, members: folder.members.filter(key => key !== source),
  }));
  nextFolders.push({ id, name: destination?.name ?? name, members: [...members, source] });
  const nextPins = pins.filter(key => key !== source);
  nextPins.splice(nextPins.indexOf(members[members.length - 1]) + 1, 0, source);
  return parseDockPreferences({ ...preferences, folders: nextFolders, pins: nextPins });
}

export function dockGroups(windows: DockWindow[], apps: DockApp[], pins: string[]): DockGroup[] {
  const installed = new Map(apps.map(app => [app.key, app]));
  const groups = new Map<string, DockGroup>();
  for (const key of pins) {
    const app = installed.get(key);
    if (app) groups.set(key, { key, app, name: app.name, windows: [], pinned: true });
  }
  for (const window of windows) {
    const key = window.app_key;
    let group = groups.get(key);
    if (!group) {
      const app = installed.get(key);
      group = { key, app, name: app?.name || window.app || window.title, windows: [], pinned: false };
      groups.set(key, group);
    }
    group.windows.push(window);
  }
  return [...groups.values()];
}
