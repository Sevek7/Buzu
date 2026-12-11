// Voice answers: short ones stay on the island, long or structured ones go to
// the chat. Same rules as native `chat::answer::fits_compact`, which decides
// when Buzu stops reading aloud and says the lead-in instead.
export const COMPACT_CHARS = 230;
export const COMPACT_SENTENCES = 3;
/** Answers this short show as a two-line bubble on the collapsed island. */
export const BUBBLE_CHARS = 110;

function sentences(text: string) {
  let count = 0;
  for (let i = 0; i < text.length; i++) {
    if (!'.!?؟'.includes(text[i])) continue;
    const next = text[i + 1];
    if ((next === undefined || /\s/.test(next)) && !(next && '.!?'.includes(next))) count++;
  }
  return Math.max(count, text ? 1 : 0);
}

export function fitsCompact(raw: string) {
  const text = raw.trim();
  if ([...text].length > COMPACT_CHARS || text.includes('```') || text.includes('$$')) return false;
  let lists = 0;
  for (const line of text.split('\n').map(l => l.trimStart())) {
    if (/^[|#>]/.test(line)) return false;
    if (/^([-*•] |\d{1,2}[.)] )/.test(line)) lists++;
  }
  return lists < 2 && sentences(text) <= COMPACT_SENTENCES;
}

export type VoiceReplyView = 'bubble' | 'card' | 'chat';
/** Where a finished (or still streaming) voice answer belongs. */
export function voiceReplyView(answer: string): VoiceReplyView {
  if (!fitsCompact(answer)) return 'chat';
  return [...answer.trim()].length <= BUBBLE_CHARS && !answer.includes('\n') ? 'bubble' : 'card';
}

/** How long a short answer stays up: long enough to read it twice, 6–20 s. */
export const voiceReplyMs = (answer: string) => Math.min(20_000, Math.max(6_000, answer.length * 70));

export interface VoiceReply { conversationId: string; question: string; answer: string; done: boolean; failed: boolean }
