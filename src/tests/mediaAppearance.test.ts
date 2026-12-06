import { describe, expect, it } from 'vitest';
import { isSystemAudio, listeningAccessory, playbackScene } from '../desktop/mediaClient';

describe('contextual media headphones', () => {
  it('uses temporary headphones when an outfit supports them and restores the default', () => {
    expect(listeningAccessory('scholar', 'default', true)).toBe('headphones');
    expect(listeningAccessory('scholar', 'default', false)).toBe('default');
  });

  it('honors the assigned headwear and keeps complete outfits intact', () => {
    expect(listeningAccessory('business', 'glasses', true)).toBe('glasses');
    expect(listeningAccessory('business', 'none', true)).toBe('none');
    expect(listeningAccessory('winter', undefined, true)).toBeUndefined();
  });
});

describe('media scenes', () => {
  it('switches between listening and cinema without holding a paused pose', () => {
    expect(playbackScene({playing:true,spectrum:'idle',kind:'music',cinema:false})).toBe('music');
    expect(playbackScene({playing:true,spectrum:'idle',kind:'video',cinema:false})).toBe('cinema');
    expect(playbackScene({playing:true,spectrum:'idle',kind:'unknown',cinema:false})).toBe('music');
    expect(playbackScene({playing:true,spectrum:'idle',kind:'music',cinema:true})).toBe('cinema');
    expect(playbackScene({playing:false,spectrum:'idle',kind:'video',cinema:true})).toBe('idle');
  });

  it('keeps the system audio scene available when playback has no media session', () => {
    const output = {playing:false,spectrum:'live',kind:'unknown',cinema:false} as const;
    expect(isSystemAudio(output)).toBe(true);
    expect(playbackScene(output)).toBe('music');
    expect(playbackScene({...output,kind:'video'})).toBe('music');
    expect(playbackScene({...output,cinema:true})).toBe('cinema');
    expect(playbackScene({...output,spectrum:'idle'})).toBe('idle');
    expect(isSystemAudio({...output,playing:true})).toBe(false);
  });
});
