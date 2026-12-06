import { describe, expect, it } from 'vitest';
import { summarizeActivity, type ActivityReport } from '../desktop/activity';
import { activityModeHold, mayApplyActivityMode, parseDockModePreferences } from '../desktop/dockModes';

describe('local activity', () => {
  it('clips time at the local day boundary and applies a corrected category', () => {
    const midnight = new Date(2026, 11, 4).getTime();
    const app = { key: 'reader', name: 'PDF reader', kind: 'reader' } as const;
    const report: ActivityReport = {
      preferences: { enabled: true, automatic: false, idleMinutes: 2, retentionDays: 30,
        excluded: {}, categories: { reader: 'general' } },
      collecting: true, idle: false, current: null, suggestions: [],
      schedule: { availableSource: null, connected: false, checked: null, error: null, current: null, upcoming: [] },
      usage: [{ app, start: midnight - 90_000, end: midnight + 60_000 }],
      focus: [{ start: midnight, end: midnight + 110_000 }],
    };
    const today = summarizeActivity(report, 'today', midnight + 90_000);
    expect(today.total).toBe(60_000);
    expect(today.categories).toMatchObject({ general: 60_000, study: 0 });
    expect(today.focusTime).toBe(90_000);
    expect(today.timeline[0].pieces[0]).toMatchObject({ left: 0, start: midnight });
    expect(summarizeActivity(report, 'week', midnight + 90_000).total).toBe(150_000);
  });

  it('keeps a working set, manual mode or recent Everyday selection ahead of automation', () => {
    const now = Date.now();
    expect(mayApplyActivityMode(parseDockModePreferences(null), now)).toBe(true);
    expect(mayApplyActivityMode(parseDockModePreferences({ active: 'study' }), now)).toBe(false);
    const holding = parseDockModePreferences({ activity: { manualUntil: now + activityModeHold } });
    expect(mayApplyActivityMode(holding, now)).toBe(false);
    expect(mayApplyActivityMode(holding, now + activityModeHold)).toBe(true);
    expect(parseDockModePreferences({ active: 'study', activity: { automaticMode: 'study' } }).activity)
      .toEqual({ automaticMode: 'study' });
    expect(parseDockModePreferences({ active: 'gaming', activity: { automaticMode: 'study' } }).activity)
      .toBeUndefined();
  });
});
