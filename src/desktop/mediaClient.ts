import { invoke } from '@tauri-apps/api/core';
import type { AccessoryChoice } from '../flame/flameAccessories';
import { accessoryOutfits } from '../flame/flameAccessories';
import type { FlameOutfit } from '../flame/flameOutfit';
import type { MediaState } from './mediaState';

export { useMediaState } from './mediaState';
export type { MediaState } from './mediaState';

export type SpectrumStyle = 'bars' | 'wave' | 'ribbon';
export interface MediaPreferences { enabled: boolean; spectrum: boolean; headphones: boolean; style: SpectrumStyle }
export type MediaAction = 'previous' | 'toggle' | 'next';
export const mediaDefaults = (): MediaPreferences => ({ enabled: false, spectrum: true, headphones: true, style: 'bars' });
export const spectrumStyles = [{ id:'bars',label:'Bars' }, { id:'wave',label:'Wave' }, { id:'ribbon',label:'Ribbon' }];
export const mediaTransport = (action: MediaAction) => invoke<void>('media_transport', { action });
export const setMediaCinema = (media: MediaState) => invoke<void>('media_cinema', {
  title: media.title, artist: media.artist, systemAudio: isSystemAudio(media), watching: !media.cinema,
});

export function isSystemAudio(media: Pick<MediaState, 'playing' | 'spectrum'> | undefined) {
  return media?.spectrum === 'live' && !media.playing;
}

export function playbackScene(media: Pick<MediaState, 'playing' | 'spectrum' | 'kind' | 'cinema'> | undefined) {
  if (!media || (!media.playing && !isSystemAudio(media))) return 'idle';
  return media.cinema || (media.playing && media.kind === 'video') ? 'cinema' : 'music';
}

export function listeningAccessory(outfit: FlameOutfit, userChoice: AccessoryChoice | undefined, listening: boolean): AccessoryChoice | undefined {
  return listening && (userChoice === undefined || userChoice === 'default') && accessoryOutfits.includes(outfit)
    ? 'headphones'
    : userChoice;
}
