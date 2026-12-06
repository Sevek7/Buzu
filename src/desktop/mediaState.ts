import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { onBeforeUnmount, onMounted, shallowRef, watch } from 'vue';

export interface MediaState {
  revision: number;
  session: boolean;
  title: string;
  artist: string;
  playing: boolean;
  kind: 'unknown' | 'music' | 'video';
  cinema: boolean;
  canToggle: boolean;
  canNext: boolean;
  canPrevious: boolean;
  spectrum: 'idle' | 'live' | 'unavailable';
  unavailable: boolean;
}

export function useMediaState(active: () => boolean, command: 'media_state' | 'dock_media_state' = 'media_state') {
  const state = shallowRef<MediaState>();
  let disposed = false;
  let generation = 0;
  let unlisten: UnlistenFn | undefined;
  async function refresh() {
    const token = ++generation;
    if (disposed || !active() || !isTauri()) {
      state.value = undefined;
      return;
    }
    try {
      const result = await invoke<MediaState>(command);
      if (!disposed && token === generation && active()) state.value = result;
    } catch {
      if (!disposed && token === generation) state.value = undefined;
    }
  }
  onMounted(async () => {
    if (!isTauri()) return;
    const unsubscribe = await listen<MediaState>('buzu-media-state', event => {
      generation++;
      if (!disposed && active()) state.value = event.payload;
    });
    if (disposed) unsubscribe();
    else { unlisten = unsubscribe; await refresh(); }
  });
  watch(active, refresh);
  onBeforeUnmount(() => {
    disposed = true;
    generation++;
    unlisten?.();
  });
  return state;
}
