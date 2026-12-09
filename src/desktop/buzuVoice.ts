// Settings types and voice naming for Buzu's spoken answers (native tts).
export interface VoiceConfig { voiceReplies: boolean; chatReplies: boolean; voice: string; speed: number }
export type VoiceState =
  | { state: 'checking' | 'ready' | 'preparing' }
  | { state: 'failed'; message: string };
export interface VoiceSettings {
  config: VoiceConfig;
  revision: number;
  error: string | null;
  workerError: string | null;
  voices: string[];
  model: { name: string; license: string; source: string; downloadSize: number; installedSize: number; installed: boolean };
  voice: VoiceState;
  downloadReceived: number;
  timing: { requestMs: number; sentenceMs: number; loadMs: number } | null;
}

/** Buzu's own voice. Every other voice is an optional change. */
export const DEFAULT_VOICE = 'af_heart';

const ACCENTS: Record<string, string> = {
  af: 'American English · female',
  am: 'American English · male',
  bf: 'British English · female',
  bm: 'British English · male',
};

/** "af_heart" → "Heart". */
export function voiceName(id: string): string {
  const name = id.slice(3);
  return name.charAt(0).toUpperCase() + name.slice(1);
}

/** "Heart (default)", or the chosen voice with its accent. */
export function voiceLabel(id: string): string {
  if (id === DEFAULT_VOICE) return `${voiceName(id)} (default)`;
  const accent = ACCENTS[id.slice(0, 2)];
  return accent ? `${voiceName(id)} · ${accent}` : voiceName(id);
}

/** Voices grouped by accent, in a stable order, each group alphabetical. */
export function voiceGroups(voices: readonly string[]): { label: string; voices: string[] }[] {
  return Object.entries(ACCENTS)
    .map(([prefix, label]) => ({ label, voices: voices.filter(v => v.startsWith(`${prefix}_`)).sort() }))
    .filter(group => group.voices.length > 0);
}

/** One short line about whether Buzu's voice is ready. Empty when it is. */
export function voiceStatus(settings: { voice: VoiceState; downloadReceived: number; model: { downloadSize: number } }): string {
  const { voice } = settings;
  if (voice.state === 'ready') return '';
  if (voice.state === 'checking') return 'Getting Buzu’s voice ready…';
  if (voice.state === 'failed') return `Buzu’s voice isn’t ready yet: ${voice.message} He’ll try again by himself.`;
  const total = settings.model.downloadSize;
  const percent = total > 0 ? Math.min(100, Math.floor((settings.downloadReceived / total) * 100)) : 0;
  return `Preparing Buzu’s voice… ${percent}%`;
}
