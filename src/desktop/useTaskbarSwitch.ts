import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import type { useDesktopSession } from './settingsSession';

type Session = Pick<ReturnType<typeof useDesktopSession>, 'snapshot' | 'ready' | 'error' | 'native'>;

export function useTaskbarSwitch({ snapshot, ready, error, native }: Session) {
  const active = ref<boolean | null>(null);
  const busy = ref(false);
  const listening = ref(false);
  const enabled = computed(() => snapshot.value.settings.taskbar.enabled || active.value === true);
  const unavailable = computed(() => {
    if (!native) return 'Available in the Buzu Windows app.';
    if (snapshot.value.settings.companion.privacy) return 'Turn off Privacy Shield to use the taskbar.';
    if (snapshot.value.suspended) return 'The taskbar is paused while Buzu is suspended.';
    return '';
  });
  const disabled = computed(() => !ready.value || active.value === null || busy.value || (!enabled.value && !!unavailable.value));
  const status = computed(() => busy.value ? 'Switching…' : active.value ? 'On' : enabled.value ? 'Paused' : native && active.value === null ? 'Checking…' : 'Off');
  let disposed = false;
  let off: UnlistenFn | undefined;
  let eventVersion = 0;

  async function toggle() {
    if (disabled.value) return;
    busy.value = true;
    error.value = '';
    const version = eventVersion;
    try {
      const state = await invoke<boolean>('desktop_taskbar_replacement', { enabled: !enabled.value, closeDock: true });
      if (!disposed && version === eventVersion) active.value = state;
    } catch (cause) {
      if (!disposed) error.value = String(cause);
    } finally {
      busy.value = false;
    }
  }

  onMounted(async () => {
    if (!native) return;
    try {
      const stop = await listen<boolean>('dock-replacement-changed', ({ payload }) => {
        eventVersion++;
        if (!disposed) active.value = payload;
      });
      if (disposed) { stop(); return; }
      off = stop;
      listening.value = true;
    } catch (cause) {
      if (!disposed) error.value = String(cause);
    }
  });
  watch([ready, listening], async ([isReady, isListening]) => {
    if (!isReady || !isListening) return;
    try {
      const version = eventVersion;
      const state = await invoke<boolean>('desktop_taskbar_replacement');
      if (!disposed && version === eventVersion) active.value = state;
    } catch (cause) {
      if (!disposed) error.value = String(cause);
    }
  });
  onBeforeUnmount(() => { disposed = true; off?.(); });

  return { active, enabled, unavailable, disabled, status, toggle };
}
