// Plays Buzu's spoken answer: sentences arrive from the native voice worker as
// 16-bit PCM, possibly while earlier ones still play, and are queued in order.
// Also offers a loudness level for the character's mouth. Nothing is kept.

export type SpokenEvent =
  | { kind: 'start'; generation: number }
  | { kind: 'audio'; generation: number; seq: number; rate: number; pcm: string }
  | { kind: 'skip'; generation: number; seq: number }
  | { kind: 'end'; generation: number; total: number };

const WINDOW = 0.02;

/** RMS loudness per 20 ms window, shaped into a 0–1 mouth level. */
export function envelope(samples: Float32Array, rate: number): Float32Array {
  const size = Math.max(1, Math.round(rate * WINDOW));
  const out = new Float32Array(Math.ceil(samples.length / size));
  for (let w = 0; w < out.length; w++) {
    let sum = 0;
    const end = Math.min(samples.length, (w + 1) * size);
    for (let i = w * size; i < end; i++) sum += samples[i] * samples[i];
    const rms = Math.sqrt(sum / Math.max(1, end - w * size));
    out[w] = Math.min(1, Math.max(0, (rms - 0.012) * 6));
  }
  return out;
}

export function decodePcm(base64: string): Float32Array {
  const bytes = Uint8Array.from(atob(base64), c => c.charCodeAt(0));
  const view = new DataView(bytes.buffer);
  const out = new Float32Array(bytes.length >> 1);
  for (let i = 0; i < out.length; i++) out[i] = view.getInt16(i * 2, true) / 32768;
  return out;
}

/** Decides what plays next; separate from Web Audio so it can be tested. */
export class SpokenQueue {
  generation = 0;
  private next = 0;
  private total: number | null = null;
  private waiting = new Map<number, Float32Array | null>();
  private rates = new Map<number, number>();
  /** Starts a new answer (an older one is forgotten). Returns false for stale events. */
  accept(event: SpokenEvent): boolean {
    if (event.generation < this.generation) return false;
    if (event.generation > this.generation) this.reset(event.generation);
    if (event.kind === 'audio') { this.waiting.set(event.seq, decodePcm(event.pcm)); this.rates.set(event.seq, event.rate); }
    else if (event.kind === 'skip') this.waiting.set(event.seq, null);
    else if (event.kind === 'end') this.total = event.total;
    return true;
  }
  /** Sentences ready to schedule, in order (skipped ones are passed over). */
  take(): { samples: Float32Array; rate: number }[] {
    const ready: { samples: Float32Array; rate: number }[] = [];
    while (this.waiting.has(this.next)) {
      const samples = this.waiting.get(this.next)!;
      const rate = this.rates.get(this.next) ?? 24000;
      this.waiting.delete(this.next); this.rates.delete(this.next); this.next++;
      if (samples?.length) ready.push({ samples, rate });
    }
    return ready;
  }
  /** Every sentence of the answer has been handed out. */
  get complete() { return this.total !== null && this.next >= this.total; }
  get active() { return this.generation > 0 && !this.complete; }
  reset(generation = this.generation) {
    this.generation = generation; this.next = 0; this.total = null; this.waiting.clear(); this.rates.clear();
  }
}

export class SpokenReply {
  private context: AudioContext | null = null;
  private gain: GainNode | null = null;
  private queue = new SpokenQueue();
  private sources: AudioBufferSourceNode[] = [];
  private shapes: { start: number; end: number; levels: Float32Array }[] = [];
  private until = 0;
  private volume = 1;
  private reported = 0;
  private started = false;
  private stoppedAt = 0;
  /** Called once when the whole answer has played. */
  onFinished: (generation: number) => void = () => {};
  /** Called when speaking starts or stops, for the island. */
  onActive: (active: boolean) => void = () => {};

  /** True from the first sentence until the last one finished playing. */
  get speaking() { return this.started; }

  private ctx() {
    if (!this.context) {
      this.context = new AudioContext({ latencyHint: 'interactive' });
      this.gain = this.context.createGain();
      this.gain.gain.value = this.volume;
      this.gain.connect(this.context.destination);
    }
    return this.context;
  }
  setVolume(value: number) {
    this.volume = Math.max(0, Math.min(1, value));
    if (this.gain && this.context) this.gain.gain.setTargetAtTime(this.volume, this.context.currentTime, 0.03);
  }
  accept(event: SpokenEvent) {
    if (event.generation <= this.stoppedAt) return;
    const fresh = event.generation > this.queue.generation;
    if (fresh) this.silence();
    if (!this.queue.accept(event)) return;
    if (!this.started) { this.started = true; this.onActive(true); }
    const context = this.ctx();
    if (context.state === 'suspended') void context.resume();
    for (const { samples, rate } of this.queue.take()) {
      const buffer = context.createBuffer(1, samples.length, rate);
      buffer.copyToChannel(samples as Float32Array<ArrayBuffer>, 0);
      const source = context.createBufferSource();
      source.buffer = buffer;
      source.connect(this.gain!);
      const start = Math.max(context.currentTime + 0.03, this.until);
      source.start(start);
      this.until = start + buffer.duration;
      this.shapes.push({ start, end: this.until, levels: envelope(samples, rate) });
      this.sources.push(source);
      source.onended = () => {
        this.sources = this.sources.filter(s => s !== source);
        this.check();
      };
    }
    this.check();
  }
  private check() {
    if (!this.queue.complete || this.sources.length || this.reported === this.queue.generation) return;
    this.reported = this.queue.generation;
    this.shapes = [];
    if (this.started) { this.started = false; this.onActive(false); }
    this.onFinished(this.queue.generation);
  }
  /** Mouth level now, or null while nothing is audible. */
  level(): number | null {
    if (!this.context || !this.shapes.length) return null;
    const t = this.context.currentTime;
    while (this.shapes.length && this.shapes[0].end < t) this.shapes.shift();
    const shape = this.shapes[0];
    if (!shape || t < shape.start) return null;
    return shape.levels[Math.min(shape.levels.length - 1, Math.floor((t - shape.start) / WINDOW))] ?? 0;
  }
  /** Stop at once; queued sentences are dropped. */
  stop() {
    this.silence();
    this.reported = this.stoppedAt = this.queue.generation;
    this.queue.reset();
  }
  private silence() {
    for (const source of this.sources) { source.onended = null; try { source.stop(); } catch { /* already ended */ } }
    this.sources = []; this.shapes = []; this.until = 0;
    if (this.started) { this.started = false; this.onActive(false); }
  }
  destroy() { this.stop(); void this.context?.close(); this.context = null; this.gain = null; }
}
