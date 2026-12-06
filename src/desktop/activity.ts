export const activityCategories = {
  general: 'General', study: 'Study', development: 'Development', design: 'Design',
} as const;
export type ActivityCategory = keyof typeof activityCategories;
type AppKind = 'general' | 'reader' | 'notes' | 'development' | 'design';
export type ActivityPeriod = 'today' | 'week';
export interface ActivityApp { key: string; name: string; kind: AppKind }
export interface ActivityUsage { app: ActivityApp; start: number; end: number }
export interface ActivityFocus { start: number; end: number }
export interface ActivitySuggestion { id: number; mode: 'study' | 'focus'; reason: string; applied: boolean }
export interface ScheduledBlock { mode: ActivitySuggestion['mode']; startAt: number; endAt: number }
export interface ActivitySchedule {
  availableSource: string | null; connected: boolean; checked: number | null; error: string | null;
  current: ScheduledBlock | null; upcoming: ScheduledBlock[];
}
export interface ActivityAdvice { current: ActivitySuggestion | null; automatic: boolean; scheduled: ScheduledBlock | null }
export interface ActivitySettings {
  enabled: boolean; automatic: boolean; idleMinutes: number; retentionDays: number;
  excluded: Record<string, string>; categories: Record<string, ActivityCategory>;
}
export interface ActivityReport {
  preferences: ActivitySettings; collecting: boolean; idle: boolean;
  usage: ActivityUsage[]; focus: ActivityFocus[]; suggestions: ActivitySuggestion[];
  current: ActivitySuggestion | null;
  schedule: ActivitySchedule;
}
export type ActivityEdit = {kind: 'enabled' | 'automatic'; value: boolean}
  | {kind: 'idle'; minutes: number} | {kind: 'retention'; days: number}
  | {kind: 'exclusion'; key: string; excluded: boolean}
  | {kind: 'category'; key: string; category: ActivityCategory | null} | {kind: 'clearHistory'}
  | {kind: 'schedule'; enabled: boolean};

const dayLabel = new Intl.DateTimeFormat(undefined, { weekday: 'short' });
export const activityTime = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' });
export const activityDate = new Intl.DateTimeFormat(undefined, { weekday: 'short', month: 'short', day: 'numeric' });

export function activityCategory(app: ActivityApp, settings: ActivitySettings): ActivityCategory {
  return settings.categories[app.key] ?? estimatedActivityCategory(app);
}

export function estimatedActivityCategory(app: ActivityApp): ActivityCategory {
  return app.kind === 'reader' || app.kind === 'notes' ? 'study' : app.kind;
}

export function activityDays(period: ActivityPeriod, now: number) {
  const first = new Date(now);
  first.setHours(0, 0, 0, 0);
  if (period === 'week') first.setDate(first.getDate() - (first.getDay() + 6) % 7);
  const days = [];
  for (const date = new Date(first); date.getTime() <= now;) {
    const start = date.getTime();
    const label = period === 'today' ? 'Today' : dayLabel.format(date);
    date.setDate(date.getDate() + 1);
    days.push({ start, end: date.getTime(), label });
  }
  return days;
}

export function summarizeActivity(report: ActivityReport, period: ActivityPeriod, now: number) {
  const days = activityDays(period, now);
  const from = days[0]?.start ?? now;
  const apps = new Map<string, { app: ActivityApp; elapsed: number }>();
  const categories: Record<ActivityCategory, number> = { general: 0, study: 0, development: 0, design: 0 };
  const elapsed = (row: ActivityFocus) => Math.max(0, Math.min(row.end, now) - Math.max(row.start, from));
  const usage = report.usage.filter(row => elapsed(row) > 0);
  let total = 0;
  for (const row of usage) {
    const duration = elapsed(row);
    total += duration;
    categories[activityCategory(row.app, report.preferences)] += duration;
    const existing = apps.get(row.app.key);
    if (existing) existing.elapsed += duration;
    else apps.set(row.app.key, { app: row.app, elapsed: duration });
  }
  const focus = report.focus.filter(row => elapsed(row) > 0).reverse();
  return { total, categories, focus, focusTime: focus.reduce((sum, row) => sum + elapsed(row), 0),
    suggestions: report.suggestions.filter(row => row.id >= from && row.id <= now).reverse(),
    apps: [...apps.values()].sort((a, b) => b.elapsed - a.elapsed || a.app.name.localeCompare(b.app.name)),
    timeline: days.map(day => ({
      ...day, pieces: usage.flatMap(row => {
        const start = Math.max(row.start, day.start);
        const end = Math.min(row.end, day.end, now);
        if (start >= end) return [];
        return [{ start, end, app: row.app, category: activityCategory(row.app, report.preferences),
          left: 100 * (start - day.start) / (day.end - day.start),
          width: 100 * (end - start) / (day.end - day.start) }];
      }),
    })),
  };
}

export function formatActivityTime(milliseconds: number): string {
  const seconds = Math.floor(milliseconds / 1000);
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  return hours ? `${hours}h ${minutes % 60}m` : `${minutes}m`;
}
