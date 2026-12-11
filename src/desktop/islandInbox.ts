import type {Inbox, Notice} from './contextClient';

const startOfDay = (t: number) => { const d = new Date(t); return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime(); };

/** Today / Yesterday / Earlier, newest first, empty groups left out. */
export function inboxGroups(items: Notice[], now = Date.now()) {
  const today = startOfDay(now), yesterday = today - 86_400_000;
  const groups = [{label: 'Today', items: [] as Notice[]}, {label: 'Yesterday', items: [] as Notice[]}, {label: 'Earlier', items: [] as Notice[]}];
  for (const notice of [...items].sort((a, b) => b.createdAt - a.createdAt)) {
    groups[notice.createdAt >= today ? 0 : notice.createdAt >= yesterday ? 1 : 2].items.push(notice);
  }
  return groups.filter(group => group.items.length);
}

/** "now", "5m", "2h", then a clock time or a short date. */
export function noticeTime(at: number, now = Date.now()) {
  const minutes = Math.floor((now - at) / 60_000);
  if (minutes < 1) return 'now';
  if (minutes < 60) return `${minutes}m`;
  if (minutes < 6 * 60) return `${Math.floor(minutes / 60)}h`;
  if (startOfDay(at) === startOfDay(now)) return new Date(at).toLocaleTimeString([], {hour: 'numeric', minute: '2-digit'});
  return new Date(at).toLocaleDateString([], {month: 'short', day: 'numeric'});
}

/** The bell's badge in the open island: a number up to 9, then 9+. */
export const unreadBadge = (unread: number) => unread > 9 ? '9+' : String(unread);

/** How long a new notification's preview keeps the collapsed island wide. */
export const NOTICE_PREVIEW_MS = 2400;
/** After the pointer leaves a preview it was holding open. */
export const NOTICE_LINGER_MS = 1200;

/** The newest notification id in the list (0 when empty). */
export const newestNoticeId = (inbox: Pick<Inbox, 'items'> | null | undefined) =>
  inbox?.items.reduce((newest, notice) => Math.max(newest, notice.id), 0) ?? 0;

/**
 * The collapsed island glows softly while an unread notification arrived after
 * the bell panel was last opened. Never under Privacy Shield, and only when
 * notifications may get attention (Windows Do not disturb, Quiet).
 */
export function unseenGlow(inbox: Pick<Inbox, 'items' | 'attention'> | null | undefined, seenId: number, privacy: boolean) {
  return !privacy && inbox?.attention === true && inbox.items.some(notice => !notice.read && notice.id > seenId);
}

/** How long a preview stays: the short preview, never past native's own deadline. */
export const previewDelay = (expiresAt: number, now = Date.now()) => Math.max(0, Math.min(NOTICE_PREVIEW_MS, expiresAt - now));

const SEEN_KEY = 'buzu.island.seenNotice';
export function readSeenNotice(storage: Pick<Storage, 'getItem'> | undefined = globalThis.localStorage) {
  try { const value = Number(storage?.getItem(SEEN_KEY)); return Number.isSafeInteger(value) && value > 0 ? value : 0; } catch { return 0; }
}
export function writeSeenNotice(id: number, storage: Pick<Storage, 'setItem'> | undefined = globalThis.localStorage) {
  try { storage?.setItem(SEEN_KEY, String(id)); } catch { /* Private storage off: the glow just returns next launch. */ }
}
export const seenNoticeKey = SEEN_KEY;
