import { describe, expect, it } from 'vitest';
import { SpokenQueue, decodePcm, envelope } from '../desktop/spokenReply';
import { voiceGroups, voiceName } from '../desktop/buzuVoice';

function pcm(values: number[]): string {
  const bytes = new Uint8Array(values.length * 2);
  const view = new DataView(bytes.buffer);
  values.forEach((v, i) => view.setInt16(i * 2, v, true));
  return btoa(String.fromCharCode(...bytes));
}

describe('spoken answers', () => {
  it('plays sentences in order even when they arrive out of order', () => {
    const q = new SpokenQueue();
    expect(q.accept({ kind: 'start', generation: 2 })).toBe(true);
    q.accept({ kind: 'audio', generation: 2, seq: 1, rate: 24000, pcm: pcm([100]) });
    expect(q.take()).toEqual([]);
    q.accept({ kind: 'audio', generation: 2, seq: 0, rate: 24000, pcm: pcm([200]) });
    expect(q.take().map(s => Math.round(s.samples[0] * 32768))).toEqual([200, 100]);
    expect(q.active).toBe(true);
    q.accept({ kind: 'skip', generation: 2, seq: 2 });
    q.accept({ kind: 'end', generation: 2, total: 3 });
    expect(q.take()).toEqual([]);
    expect(q.complete).toBe(true);
  });
  it('forgets an older answer when a newer one starts', () => {
    const q = new SpokenQueue();
    q.accept({ kind: 'audio', generation: 3, seq: 1, rate: 24000, pcm: pcm([1]) });
    q.accept({ kind: 'start', generation: 4 });
    expect(q.accept({ kind: 'audio', generation: 3, seq: 0, rate: 24000, pcm: pcm([1]) })).toBe(false);
    q.accept({ kind: 'audio', generation: 4, seq: 0, rate: 24000, pcm: pcm([5]) });
    expect(q.take()).toHaveLength(1);
  });
  it('decodes 16-bit audio and shapes a mouth level from loudness', () => {
    expect(Array.from(decodePcm(pcm([0, 16384, -32768])))).toEqual([0, 0.5, -1]);
    const quiet = new Float32Array(480), loud = new Float32Array(480).fill(0.3);
    const levels = envelope(new Float32Array([...quiet, ...loud]), 24000);
    expect(levels[0]).toBe(0);
    expect(levels[1]).toBe(1);
  });
  it('groups the English voices by accent with readable names', () => {
    expect(voiceName('af_heart')).toBe('Heart');
    const groups = voiceGroups(['bm_lewis', 'af_sky', 'af_heart', 'am_puck', 'zf_xiaobei']);
    expect(groups.map(g => g.label)).toEqual(['American English · female', 'American English · male', 'British English · male']);
    expect(groups[0].voices).toEqual(['af_heart', 'af_sky']);
  });
});
