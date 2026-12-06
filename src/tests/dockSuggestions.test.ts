import { describe, expect, it } from 'vitest';
import { dockContext, dockSuggestions, parseDockSuggestionPreferences } from '../desktop/dockSuggestions';
import type { DockApp, DockWindow } from '../desktop/dockPreferences';

const keys = ['a', 'b', 'c', 'd', 'e'].map(value => `exe:${value.repeat(64)}`);
const windowRow = (app: string, app_key: string): DockWindow => ({ id: app, app_key, app, title: 'Untitled', active: true });
const editor = windowRow('Code', keys[0]);
const designer = windowRow('Photoshop', keys[1]);
const reader = windowRow('PDFgear', keys[2]);
const notes = windowRow('Notepad', keys[3]);
const browser = windowRow('chrome', keys[4]);
const installed: DockApp[] = [
  { id: 1, name: 'Terminal', key: keys[1] },
  { id: 2, name: 'PDFgear', key: keys[2] },
  { id: 3, name: 'Notepad', key: keys[3] },
  { id: 4, name: 'Google Chrome', key: keys[4] },
];

describe('contextual dock suggestions', () => {
  it('uses the active application and only offers local apps that are installed', () => {
    const prefs = parseDockSuggestionPreferences(null);
    const windows = [editor, designer];
    const context = dockContext(windows, editor.id, prefs);
    expect(dockSuggestions(context, installed, [], prefs).map(item => item.label)).toEqual(['GitHub', 'Slack', 'Terminal']);
    expect(dockSuggestions(dockContext(windows, designer.id, prefs), installed, [], prefs).map(item => item.label)).toEqual(['DeviantArt', 'Behance']);
  });

  it('requires a reading signal for study and avoids the active app in the results', () => {
    const prefs = parseDockSuggestionPreferences(null);
    expect(dockContext([browser, reader], browser.id, prefs)).toBeNull();
    expect(dockContext([notes], notes.id, prefs)).toBeNull();
    const context = dockContext([notes, reader], notes.id, prefs);
    expect(dockSuggestions(context, installed, [], prefs).map(item => item.label)).toEqual(['PDFgear', 'Google Chrome']);
  });

  it('keeps saved shortcuts and disabled or dismissed suggestions out of the results', () => {
    const prefs = parseDockSuggestionPreferences({ sitePins: ['github', 'unknown'], hidden: ['development/site:slack', 'broken'] });
    expect(prefs.sitePins).toEqual(['github']);
    expect(prefs.hidden).toEqual(['development/site:slack']);
    const context = dockContext([editor], editor.id, prefs);
    expect(dockSuggestions(context, installed, [keys[1]], prefs)).toEqual([]);
    expect(dockSuggestions(context, installed, [], { ...prefs, disabled: ['development'] })).toEqual([]);
    expect(dockSuggestions(context, installed, [], { ...prefs, enabled: false })).toEqual([]);
  });

  it('reuses a saved category for an unfamiliar installed app', () => {
    const prefs = parseDockSuggestionPreferences({ mappings: { [browser.app_key]: 'design', 'path#bad': 'study' } });
    expect(prefs.mappings).toEqual({ [browser.app_key]: 'design' });
    expect(dockContext([browser], browser.id, prefs)).toEqual({ work: 'design', appKey: browser.app_key });
  });
});
