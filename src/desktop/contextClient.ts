import { onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface Notice {
  id: number;
  title: string;
  detail: string;
  source: string;
  createdAt: number;
  read: boolean;
  reminder: boolean;
}
export type NoticeBanner = Pick<Notice, 'id' | 'title' | 'source'> & { expiresAt: number; detail?: string; reminder?: boolean };
export interface Inbox { items: Notice[]; unread: number; attention: boolean; banner: NoticeBanner | null; error: string | null }
export interface ContextPreferences {
  heartbeat: boolean;
  intervalMinutes: number;
  quiet: boolean;
  respectWindows: boolean;
  localSummary: boolean;
  useSourceInLocalChat: boolean;
}
export interface ClockPreferences {
  enabled: boolean;
  sound: boolean;
  face: ClockFace;
  quietHours: { start: number; end: number } | null;
}
export type ClockFace = 'orbit' | 'flip' | 'pulse';
export interface Resource { name: string; uri: string }
export type Source = { name: string; resource: Resource | null; connection:
  { transport: 'http'; endpoint: string } | { transport: 'stdio'; executable: string; args: string[] } };
export interface Reminder { id: number; title: string; dueAt: number; focus: boolean; onScreen: boolean }
export interface MemoryNote { id: number; text: string }
export interface ContextSettings {
  preferences: ContextPreferences;
  clock: ClockPreferences;
  reminders: Reminder[];
  heartbeat: { nextCheckAt: number | null; lastCheckAt: number | null; checking: boolean; result: string | null };
  source: Source | null;
  memoryEnabled: boolean;
  notes: MemoryNote[];
  error: string | null;
}
type Change =
  | { action: 'preferences'; preferences: ContextPreferences }
  | { action: 'clock'; preferences: ClockPreferences }
  | { action: 'schedule'; title: string; minutes: number; focus: boolean; onScreen: boolean }
  | { action: 'cancelReminder' | 'read' | 'dismiss' | 'snooze' | 'deleteNote'; id: number }
  | { action: 'readAll' | 'clearAll' }
  | { action: 'source'; source: Source | null }
  | { action: 'memoryEnabled'; enabled: boolean }
  | { action: 'saveNote'; id: number | null; text: string };

export const updateContext = (change: Change) => invoke<void>('context_change', { change });
export const previewClock = (face: ClockFace, sound: boolean) => invoke<void>('context_clock_preview', { face, sound });
export const contextDate = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });

export function useContext<T extends Inbox | ContextSettings>(command: 'context_inbox' | 'context_settings', active: () => boolean) {
  const data = ref<T>(), error = ref('');
  let generation = 0;
  let off: UnlistenFn | undefined;
  let mounted = false;
  async function refresh() {
    const token = ++generation;
    if (!active() || !isTauri()) {
      data.value = undefined;
      error.value = '';
      return;
    }
    try {
      const value = await invoke<T>(command);
      if (mounted && active() && token === generation) {
        data.value = value;
        error.value = value.error ?? '';
      }
    } catch (cause) {
      if (mounted && active() && token === generation) error.value = String(cause);
    }
  }
  onMounted(async () => {
    mounted = true;
    if (isTauri()) {
      try {
        const stop = await listen('buzu-context-changed', () => { if (active()) void refresh(); });
        if (!mounted) { stop(); return; }
        off = stop;
      } catch (cause) { if (mounted) error.value = String(cause); }
    }
    if (mounted) await refresh();
  });
  watch(active, () => { if (mounted) void refresh(); });
  onBeforeUnmount(() => { mounted = false; generation++; off?.(); });
  return { data, error, refresh };
}
