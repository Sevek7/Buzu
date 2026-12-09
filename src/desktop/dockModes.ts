import type { DockApp, DockGroup, DockWindow } from './dockPreferences';
import { isDockAppKey, isStudyApp, workContexts, type WorkContext } from './dockSuggestions';

export const dockModes = {
  everyday: { label: 'Everyday', description: 'Pins and open apps' },
  focus: { label: 'Focus', description: 'Your chosen shortcuts' },
  study: { label: 'Study', description: 'Reading, notes and browsers' },
  gaming: { label: 'Gaming', description: 'Launchers, chat and your games' },
} as const;

export type DockMode = keyof typeof dockModes;
export type FilteredDockMode = Exclude<DockMode, 'everyday'>;
const filteredModes = ['focus', 'study', 'gaming'] as const;
export const maxModeApps = 128;
export const focusMinutes = 25;
export const maxWorkingSets = 16;
export const maxWorkingSetName = 40;
export const windowsPinsSetName = 'Legacy Lane';
const workingSetId = /^set:[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/;

export interface DockWorkingSet {
  id: string;
  name: string;
  apps: string[];
  context: WorkContext | null;
  source?: 'windows-taskbar';
}

export function workingSetName(name: string): string {
  return name.replace(/[\x00-\x1f\x7f]/g, '').trim().slice(0, maxWorkingSetName);
}

export interface DockModePreferences {
  active: DockMode;
  activeSet: string | null;
  sets: DockWorkingSet[];
  apps: Partial<Record<FilteredDockMode, string[]>>;
  focusUntil: number | null;
  activity?: { manualUntil?: number; automaticMode?: 'study' | 'focus' };
}

export const activityModeHold = 30 * 60_000;

export function mayApplyActivityMode(modes: DockModePreferences, now = Date.now()) {
  return modes.active === 'everyday' && !modes.activeSet && !modes.focusUntil
    && (modes.activity?.manualUntil ?? 0) <= now;
}

export function parseDockModePreferences(value: unknown): DockModePreferences {
  const stored = value && typeof value === 'object' ? value as Partial<DockModePreferences> : {};
  const active = filteredModes.find(mode => mode === stored.active) ?? 'everyday';
  const sets: DockWorkingSet[] = [];
  for (const set of Array.isArray(stored.sets) ? stored.sets : []) {
    if (sets.length === maxWorkingSets) break;
    if (!set || typeof set.id !== 'string' || !workingSetId.test(set.id) || typeof set.name !== 'string' || !Array.isArray(set.apps)) continue;
    const name = workingSetName(set.name);
    if (!name || sets.some(item => item.id === set.id || item.name.toLowerCase() === name.toLowerCase())) continue;
    const context = Object.keys(workContexts).find(key => key === set.context) as WorkContext | undefined;
    sets.push({ id: set.id, name, apps: [...new Set(set.apps.filter(isDockAppKey))].slice(0, maxModeApps), context: context ?? null,
      ...(set.source === 'windows-taskbar' ? { source: set.source } : {}) });
  }
  const activeSet = sets.find(set => set.id === stored.activeSet)?.id ?? null;
  const apps: DockModePreferences['apps'] = {};
  for (const mode of filteredModes) {
    const keys = stored.apps?.[mode];
    if (Array.isArray(keys)) apps[mode] = [...new Set(keys.filter(isDockAppKey))].slice(0, maxModeApps);
  }
  const deadline = stored.focusUntil;
  const focusUntil = active === 'focus' && !activeSet && typeof deadline === 'number' && Number.isSafeInteger(deadline)
    && deadline > 0 && deadline <= Date.now() + focusMinutes * 60_000 ? deadline : null;
  const manualUntil = stored.activity?.manualUntil;
  const automaticMode = stored.activity?.automaticMode;
  const activity: DockModePreferences['activity'] = {};
  if (typeof manualUntil === 'number' && Number.isSafeInteger(manualUntil)
    && manualUntil > Date.now() && manualUntil <= Date.now() + activityModeHold) activity.manualUntil = manualUntil;
  if (!activeSet && (active === 'focus' || active === 'study') && automaticMode === active) activity.automaticMode = active;
  return { active, activeSet, sets, apps, focusUntil, ...(Object.keys(activity).length ? { activity } : {}) };
}

const gamingApps = new Set([
  'steam', 'epic games launcher', 'epicgameslauncher', 'xbox', 'gamingapp', 'gog galaxy',
  'galaxyclient', 'battle.net', 'discord', 'obs studio', 'obs64', 'ubisoft connect', 'upc',
]);

export interface ModeApp {
  key: string;
  name: string;
  executable?: string;
}

export function modeApps(apps: DockApp[], windows: DockWindow[]): ModeApp[] {
  const known = new Map(apps.map(app => [app.key, { key: app.key, name: app.name } as ModeApp]));
  for (const window of windows) {
    if (!isDockAppKey(window.app_key)) continue;
    const entry = known.get(window.app_key);
    if (entry?.executable) continue;
    known.set(window.app_key, { key: window.app_key, name: entry?.name ?? window.app, executable: window.app });
  }
  return [...known.values()].sort((first, second) => first.name.localeCompare(second.name));
}

export function defaultModeApps(mode: FilteredDockMode, apps: ModeApp[]): string[] {
  if (mode === 'focus') return [];
  return apps.filter(app => mode === 'study' ? isStudyApp(app.name, app.executable)
    : gamingApps.has(app.name.toLowerCase()) || gamingApps.has(app.executable?.toLowerCase() ?? ''))
    .map(app => app.key).slice(0, maxModeApps);
}

export function visibleModeGroups(groups: DockGroup[], apps: DockApp[], allowed: Set<string>, keepOpenApps: boolean): DockGroup[] {
  const running: DockGroup[] = [];
  const shortcuts: DockGroup[] = [];
  const present = new Set<string>();
  for (const group of groups) {
    if (keepOpenApps && group.windows.length) {
      running.push(group);
    } else if (allowed.has(group.key)) {
      shortcuts.push(group);
    } else {
      continue;
    }
    present.add(group.key);
  }
  for (const app of apps) {
    if (allowed.has(app.key) && !present.has(app.key)) {
      shortcuts.push({ key: app.key, name: app.name, app, windows: [], pinned: false });
      present.add(app.key);
    }
  }
  return [...running, ...shortcuts];
}

export function windowsPinGroups(groups: DockGroup[], apps: DockApp[], ordered: string[], keepOpenApps: boolean): DockGroup[] {
  const allowed = new Set(ordered);
  const visible = visibleModeGroups(groups, apps, allowed, keepOpenApps);
  const byKey = new Map(visible.map(group => [group.key, group]));
  const pinned = ordered.flatMap(key => {
    const group = byKey.get(key);
    return group ? [group] : [];
  });
  return [...pinned, ...visible.filter(group => !allowed.has(group.key))];
}

/**
 * Picks what fits on the rail. Apps with open windows come first, then idle
 * shortcuts, so a running app is never pushed into "More" by pins. The window
 * in front always gets a slot. Original order is kept among the chosen items.
 */
export function railWithinLimit<T extends { key: string; windows: readonly unknown[] }>(
  items: readonly T[], limit: number, isForeground: (item: T) => boolean = () => false,
): T[] {
  if (items.length <= limit) return [...items];
  const slots = Math.max(0, limit);
  const chosen = new Set<T>();
  const front = items.find(isForeground);
  if (front && slots) chosen.add(front);
  for (const item of items) if (chosen.size < slots && item.windows.length) chosen.add(item);
  for (const item of items) if (chosen.size < slots) chosen.add(item);
  return items.filter(item => chosen.has(item));
}
