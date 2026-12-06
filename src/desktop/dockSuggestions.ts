import type { DockApp, DockWindow } from './dockPreferences';

export const workContexts = { development: 'Development', design: 'Design', study: 'Study' } as const;
export type WorkContext = keyof typeof workContexts;
const sites = { github: 'GitHub', slack: 'Slack', deviantArt: 'DeviantArt', behance: 'Behance' } as const;
export type DockSite = keyof typeof sites;
const contextKeys = Object.keys(workContexts) as WorkContext[];
const appKey = /^(app|exe):[a-f0-9]{64}$/;
export const isDockAppKey = (value: unknown): value is string => typeof value === 'string' && appKey.test(value);
const isContext = (value: unknown): value is WorkContext => typeof value === 'string'
  && Object.prototype.hasOwnProperty.call(workContexts, value);
const isSite = (value: unknown): value is DockSite => typeof value === 'string'
  && Object.prototype.hasOwnProperty.call(sites, value);

export interface DockSuggestionPreferences {
  enabled: boolean;
  disabled: WorkContext[];
  hidden: string[];
  sitePins: DockSite[];
  mappings: Record<string, WorkContext>;
}

export function parseDockSuggestionPreferences(value: unknown): DockSuggestionPreferences {
  const stored = value && typeof value === 'object' ? value as Partial<DockSuggestionPreferences> : {};
  const list = (value: unknown): unknown[] => Array.isArray(value) ? value : [];
  const mappings: Record<string, WorkContext> = {};
  if (stored.mappings && typeof stored.mappings === 'object') {
    for (const [key, context] of Object.entries(stored.mappings).slice(0, 128)) {
      if (isDockAppKey(key) && isContext(context)) mappings[key] = context;
    }
  }
  const hidden = list(stored.hidden).filter((entry): entry is string => {
    if (typeof entry !== 'string') return false;
    const [context, key, extra] = entry.split('/');
    return isContext(context) && !!key && extra === undefined
      && (appKey.test(key) || key.startsWith('site:') && isSite(key.slice(5)));
  });
  return {
    enabled: stored.enabled !== false,
    disabled: [...new Set(list(stored.disabled).filter(isContext))],
    hidden: [...new Set(hidden)].slice(0, 128),
    sitePins: [...new Set(list(stored.sitePins).filter(isSite))],
    mappings,
  };
}

const editors = ['code', 'code - insiders', 'codium', 'devenv', 'idea64', 'webstorm64', 'pycharm64'];
const designers = ['photoshop', 'illustrator', 'designer', 'affinitydesigner', 'photo', 'affinityphoto', 'krita'];
const readers = ['acrord32', 'acrobat', 'sumatrapdf', 'foxitpdfreader', 'foxitreader', 'pdfgear'];
const notes = ['onenote', 'obsidian', 'notepad', 'microsoft.notes'];
const studyChoices = [
  ['pdfgear', 'sumatrapdf', 'adobe acrobat reader', 'foxit pdf reader', 'adobe acrobat'],
  ['onenote', 'obsidian', 'sticky notes', 'notepad'],
  ['microsoft edge', 'google chrome', 'firefox', 'brave'],
];
const studyNames = new Set(studyChoices.flat());
const studyExecutables = new Set([...readers, ...notes, 'msedge', 'chrome', 'firefox', 'brave']);

export function isStudyApp(name: string, app?: string): boolean {
  return studyNames.has(name.toLowerCase()) || studyExecutables.has(app?.toLowerCase() ?? '');
}
const executable = (window: DockWindow) => window.app.toLowerCase();

export interface DockContext {
  work: WorkContext;
  appKey: string;
}

export function dockContext(windows: DockWindow[], active: string | null, settings: DockSuggestionPreferences): DockContext | null {
  const activeWindow = windows.find(window => window.id === active);
  if (!activeWindow) return null;
  const name = executable(activeWindow);
  const studying = readers.includes(name) || notes.includes(name) && windows.some(window => readers.includes(executable(window)));
  const work = settings.mappings[activeWindow.app_key]
    ?? (editors.includes(name) ? 'development' : designers.includes(name) ? 'design' : studying ? 'study' : null);
  return work ? { work, appKey: activeWindow.app_key } : null;
}

interface SiteSuggestion { key: string; label: string; site: DockSite }
export type DockSuggestion = SiteSuggestion | { key: string; label: string; app: DockApp };

export function siteSuggestion(site: DockSite): SiteSuggestion {
  return { key: `site:${site}`, label: sites[site], site };
}

export const suggestionContexts = contextKeys;

export function dockSuggestions(
  context: DockContext | null, apps: DockApp[], pins: string[], settings: DockSuggestionPreferences,
): DockSuggestion[] {
  if (!settings.enabled || !context || settings.disabled.includes(context.work)) return [];
  const { work, appKey } = context;
  const byName = new Map(apps.map(app => [app.name.toLowerCase(), app]));
  const choices: Record<WorkContext, (DockSite | string[])[]> = {
    development: ['github', 'slack', ['terminal', 'windows terminal']],
    design: ['deviantArt', 'behance', ['pureref']],
    study: studyChoices,
  };
  const unavailable = new Set([...pins, appKey, ...settings.sitePins.map(site => `site:${site}`)]);
  const visible = (key: string) => !unavailable.has(key) && !settings.hidden.includes(`${work}/${key}`);
  return choices[work].flatMap<DockSuggestion>(choice => {
    if (typeof choice === 'string') {
      const item = siteSuggestion(choice);
      return visible(item.key) ? [item] : [];
    }
    for (const name of choice) {
      const app = byName.get(name);
      if (app && visible(app.key)) return [{ key: app.key, label: app.name, app }];
    }
    return [];
  });
}
