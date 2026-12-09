import { describe, expect, it } from 'vitest';
import { DEFAULT_VOICE, voiceGroups, voiceLabel, voiceName, voiceStatus } from '../desktop/buzuVoice';

const model = { downloadSize: 1000 };

describe('Buzu’s voice settings', () => {
  it('names Heart as Buzu’s default voice', () => {
    expect(DEFAULT_VOICE).toBe('af_heart');
    expect(voiceLabel('af_heart')).toBe('Heart (default)');
    expect(voiceLabel('bm_george')).toBe('George · British English · male');
    expect(voiceName('am_puck')).toBe('Puck');
  });

  it('groups the optional voices by accent', () => {
    const groups = voiceGroups(['bm_lewis', 'af_sky', 'af_heart', 'am_adam']);
    expect(groups.map(group => group.voices)).toEqual([['af_heart', 'af_sky'], ['am_adam'], ['bm_lewis']]);
  });

  it('says nothing once the voice is ready and shows progress while it is prepared', () => {
    expect(voiceStatus({ voice: { state: 'ready' }, downloadReceived: 0, model })).toBe('');
    expect(voiceStatus({ voice: { state: 'preparing' }, downloadReceived: 425, model })).toBe('Preparing Buzu’s voice… 42%');
    expect(voiceStatus({ voice: { state: 'checking' }, downloadReceived: 0, model })).toContain('Getting');
  });

  it('explains a failure and that Buzu retries by himself', () => {
    const text = voiceStatus({ voice: { state: 'failed', message: 'No internet connection.' }, downloadReceived: 0, model });
    expect(text).toContain('No internet connection.');
    expect(text).toContain('try again by himself');
  });
});
