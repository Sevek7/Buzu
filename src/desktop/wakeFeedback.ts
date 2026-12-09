// "Hey Buzu" feedback in the island: a pure state machine, so the timing can be
// tested without a window. The companion feeds it native events and schedules
// one timer for `deadline()` (no polling).
export type WakePhase = 'idle' | 'listening' | 'heard' | 'thinking' | 'missed';
export interface WakeSpeech { id: number; phase: 'idle' | 'starting' | 'recording' | 'processing' | 'ready' | 'error'; wake?: boolean; sendRequested?: boolean }

export const wakeText: Record<WakePhase, string> = {
  idle: '',
  listening: 'I’m listening…',
  heard: 'Got it…',
  thinking: 'Thinking…',
  missed: 'I didn’t catch that',
};
/** How long "I didn't catch that" stays before the island collapses. */
export const MISSED_MS = 2400;
/** Detection without a wake recording starting (it was refused) clears after this. */
export const START_GRACE_MS = 3000;
/** The transcript was taken but no reply started (refused or cancelled). */
export const SEND_GRACE_MS = 5000;

export class WakeFeedback {
  phase: WakePhase = 'idle';
  private until = Infinity;
  private request = 0;
  constructor(private readonly now: () => number) {}

  private set(phase: WakePhase, hold = Infinity) {
    const changed = phase !== this.phase;
    this.phase = phase;
    this.until = hold === Infinity ? Infinity : this.now() + hold;
    return changed;
  }
  /** Buzu heard his name: show the pill at once, before the recorder reports. */
  detected() { this.request = 0; return this.set('listening', START_GRACE_MS); }
  /** Every native speech state. Only wake recordings drive the pill. */
  speech(state: WakeSpeech) {
    if (state.wake) {
      this.request = state.id;
      switch (state.phase) {
        case 'starting': case 'recording': return this.set('listening');
        case 'processing': case 'ready': return this.set('heard');
        case 'error': return this.set('idle');
        default: return false;
      }
    }
    // The transcript was claimed for chat (native resets to idle): reply next.
    if (state.phase === 'idle' && this.phase === 'heard' && this.request) return this.set('thinking', SEND_GRACE_MS);
    // Another recording (or a cancelled wake request) replaces the pill.
    if (state.phase !== 'idle' || this.phase === 'listening' && this.until === Infinity) return this.set('idle');
    return false;
  }
  /** The voice message was handed to chat and the reply is being prepared. */
  sending() { return this.phase === 'idle' ? false : this.set('thinking', SEND_GRACE_MS); }
  /** Chat busy flag or reply activity. Text arriving, completion or failure end the pill. */
  chat(activity: 'waiting' | 'responding' | 'complete' | 'error' | 'cancelled' | 'idle') {
    if (this.phase !== 'thinking') return false;
    if (activity === 'waiting') { this.until = Infinity; return false; }
    return this.set('idle');
  }
  /** The wake request ended without speech. */
  silent() { return this.set('missed', MISSED_MS); }
  /** Privacy Shield, hide, pause, suspension or teardown. */
  reset() { this.request = 0; return this.set('idle'); }
  /** When the companion should call `expire()`, in `now()` units; Infinity for never. */
  deadline() { return this.until; }
  /** Called at the deadline: returns true when the pill should collapse. */
  expire() {
    if (this.phase === 'idle' || this.now() < this.until) return false;
    this.request = 0;
    return this.set('idle');
  }
}

/** Microphone level (RMS of 16 kHz samples) mapped to a 0–1 bar with a soft floor. */
export function levelBar(rms: number) {
  if (!Number.isFinite(rms) || rms <= 0) return 0;
  const db = 20 * Math.log10(rms);
  return Math.min(1, Math.max(0, (db + 55) / 45));
}
