<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowReactive, shallowRef, watch, type Directive } from 'vue';
import { Channel, invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import DockAppIcon from './DockAppIcon.vue';
import DockCloseButton from './DockCloseButton.vue';
import DockModeIcon from './DockModeIcon.vue';
import DockModesPanel from './DockModesPanel.vue';
import DockSetupPanel from './DockSetupPanel.vue';
import { dragHoverAction, dragRaiseDelay, peekDelay, peekSwitchGrace } from './dockDragHover';
import DockSoundPanel from './DockSoundPanel.vue';
import DockTrayPanel from './DockTrayPanel.vue';
import DockRecentFiles from './DockRecentFiles.vue';
import DockPinIcon from './DockPinIcon.vue';
import DockQuickSettings from './DockQuickSettings.vue';
import DockReorderButtons from './DockReorderButtons.vue';
import DockWifiPanel from './DockWifiPanel.vue';
import { useMediaState } from './mediaState';
import type { DockQuickChange, TaskbarBehavior, TaskbarEdge } from './desktopState';
import {
  dividerPosition, dockFolderNameLimit, dockGroups, dockRailItems, dockStorageKey, groupPinnedApp, matchDockWindows,
  isFolder, readDockPreferences, splitWindowsPins, updateDockPreferences, everydaySetup,
  type DockApp, type DockDivider, type DockFolderTile, type DockGroup, type DockRailItem, type DockWindow,
} from './dockPreferences';
import {
  dockContext, dockSuggestions, isDockAppKey, siteSuggestion, suggestionContexts, workContexts,
  type DockContext, type DockSite, type DockSuggestion, type DockSuggestionPreferences, type WorkContext,
} from './dockSuggestions';
import { activityModeHold, railWithinLimit, defaultModeApps, dockModes, focusMinutes, maxModeApps, maxWorkingSets, mayApplyActivityMode, modeApps, visibleModeGroups, windowsPinGroups, windowsPinsSetName,
  type DockMode, type DockWorkingSet } from './dockModes';
import type { ActivityAdvice, ActivitySuggestion, ScheduledBlock } from './activity';

type SystemAnchor = 'sound' | 'wifi' | 'tray';
type Surface = 'apps' | 'windows' | 'group' | 'folder' | 'divider' | 'settings' | 'tools' | SystemAnchor | 'system-error' | 'file-error' | 'suggestions' | 'modes' | 'setup';
const anchorFor = (surface: Surface | null): SystemAnchor | null => surface === 'sound' || surface === 'wifi' || surface === 'tray' ? surface : null;
type NativeSlot = { x: number; y: number; width: number; height: number };
type FileDrag = { kind: 'clear' } | { kind: 'unsupported'; x: number; y: number }
  | { kind: 'drop'; id: number; x: number; y: number; extension: string };
type SystemFlyout = 'quickSettings' | 'soundOutput' | 'soundSettings' | 'locationSettings' | 'calendar' | 'powerUser';
interface SystemStatus {
  network: 'wifi' | 'ethernet' | 'disconnected' | 'unavailable';
  batteryPercent: number | null;
  charging: boolean;
}
type IconRequest = ({ kind: 'window'; id: string } | { kind: 'app'; id: number }) & {
  cacheKey?: string;
  rail?: boolean;
};

const windowRows = ref<DockWindow[]>([]);
const apps = ref<DockApp[]>([]);
const preferences = ref(readDockPreferences());
const surface = ref<Surface | null>(null);
const selectedGroup = ref('');
const selectedFolder = ref('');
const selectedDivider = ref('');
const groupTarget = ref('');
const folderName = ref('');
const renamingFolder = ref(false);
const draggingPin = ref('');
const dropTarget = ref('');
const fileTargets = shallowRef<Set<string>>();
const showPinsOnly = ref(false);
const showWindowsPinsOnly = ref(false);
const importingWindowsPins = ref(false);
const windowsPinsNotice = ref('');
const setupBusy = ref<'' | 'windows' | 'fresh'>('');
const setupNotice = ref('');
const filter = ref('');
const search = ref<HTMLInputElement>();
const error = ref('');
const loading = ref(false);
const scale = ref(80);
const edge = ref<TaskbarEdge>('bottom');
const floatOverWindows = ref(false);
const genieMinimize = ref(true);
const quickSaving = ref(false);
const smartHide = ref(false);
const windowBehavior = computed<TaskbarBehavior>(() => smartHide.value ? 'hide' : floatOverWindows.value ? 'float' : 'reserve');
const smartConcealed = ref(false);
const smartAnimated = ref(false);
const pointerInDock = ref(false);
const draggingFile = ref(false);
const replacing = ref(false);
const switching = ref(false);
const visible = ref(false);
const documentVisible = ref(!document.hidden);
const dockVisible = computed(() => visible.value && documentVisible.value && !smartConcealed.value);
const dismissing = ref(false);
const rail = ref<HTMLElement>();
const railSurface = ref<HTMLElement>();
const panelSurface = ref<HTMLElement>();
const soundTrigger = ref<HTMLButtonElement>();
const wheelVolume = shallowRef<{ endpoint: string; volume: number; muted: boolean }>();
const volumeFeedbackVisible = ref(false);
const wifiTrigger = ref<HTMLButtonElement>();
const trayTrigger = ref<HTMLButtonElement>();
const anchoredPanel = computed(() => anchorFor(surface.value));
const systemTrigger = computed(() => anchoredPanel.value === 'sound' ? soundTrigger.value
  : anchoredPanel.value === 'wifi' ? wifiTrigger.value : anchoredPanel.value === 'tray' ? trayTrigger.value : undefined);
const previewDeck = ref<HTMLElement>();
const previewPage = ref(0);
const panelReady = ref(false);
const activeWindow = ref<string | null>(null);
const shownContext = shallowRef<DockContext | null>(null);
const suggestionWindow = ref<string | null>(null);
const railForeground = ref<string | null>(null);
const railLock = shallowRef<{ groups: DockRailItem[]; overflow: boolean } | null>(null);
const viewport = shallowRef({ width: window.innerWidth, height: window.innerHeight });
const legacyPage = ref(0);
const system = ref<SystemStatus | null>(null);
const openingFlyout = ref(false);
const clock = ref(new Date());
const clockFormat = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' });
const dateFormat = new Intl.DateTimeFormat(undefined, { weekday: 'long', month: 'long', day: 'numeric' });
const dockDateFormat = new Intl.DateTimeFormat(undefined, { weekday: 'short', month: 'short', day: 'numeric' });
const shortDateFormat = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric' });
const clockDisplay = computed(() => {
  const parts = clockFormat.formatToParts(clock.value);
  return {
    digits: parts.filter(part => part.type !== 'dayPeriod').map(part => part.value).join('').trim(),
    period: parts.find(part => part.type === 'dayPeriod')?.value,
    periodFirst: parts[0]?.type === 'dayPeriod',
    full: parts.map(part => part.value).join(''),
  };
});
const networkLabel = computed(() => {
  const labels = { wifi: 'Wi-Fi connected', ethernet: 'Ethernet connected', disconnected: 'No Wi-Fi or Ethernet connection', unavailable: 'Network status unavailable' };
  return labels[system.value?.network ?? 'unavailable'];
});
const batteryLabel = computed(() => `Battery ${system.value?.batteryPercent}%${system.value?.charging ? ' · Charging' : ''}`);
let foregroundRevision = 0;
let refreshRevision = 0;
let windowRefreshPending = false;
let windowRefreshReading = false;
let windowRefreshTimer: number | undefined;
let clockTimer: number | undefined;
let systemTimer: number | undefined;
let systemReading = false;
let catalogRequest: Promise<void> | undefined;
let frame = 0;
let tileGeometryStale = false;
let magnificationVisible = false;
let magnificationTimer = 0;
let pinGesture: { id: number; source: string; pointX: number; pointY: number; owner: HTMLElement } | undefined;
let suppressPinClick = false;
let fileDragDepth = 0;
let dragHoverKey: string | undefined;
let dragHoverTimer = 0;
let dragOpenedPreview = false;
let peekTimer = 0;
const peekTarget = ref<string | null>(null);
let offeredExtension: string | undefined;
let fileOfferRevision = 0;
let regionFrame = 0;
let regionKey = '';
let regionRetries = 0;
// A move to a screen with another scale keeps the CSS size, so no resize event fires.
let scaleQuery: MediaQueryList | null = null;
const scaleChanged = () => {
  scaleQuery?.removeEventListener('change', scaleChanged);
  scaleQuery = closed ? null : matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
  scaleQuery?.addEventListener('change', scaleChanged);
  if (!closed) resize();
};
let previewFrame = 0;
let previewPending = false;
let previewReading = false;
let nativePreviews = false;
let previewHoverTimer: number | undefined;
let hoverDismissTimer: number | undefined;
let hoverPreview = false;
let pointerAxis = 0;
let closed = false;
let wheelRemainder = 0;
let volumeDelta = 0;
let volumeAdjusting = false;
let volumeBatchTimer: number | undefined;
let volumeFeedbackTimer: number | undefined;
let volumeFeedbackRequest = Promise.resolve();
let volumeFeedbackRevision = 0;
let hovered = false;
let unlisten: UnlistenFn | undefined;
let unlistenControls: UnlistenFn | undefined;
let unlistenList: UnlistenFn | undefined;
let unlistenMode: UnlistenFn | undefined;
let unlistenReplacement: UnlistenFn | undefined;
let unlistenPresentation: UnlistenFn | undefined;
let unlistenFileDrag: UnlistenFn | undefined;
let unlistenOutsidePointer: UnlistenFn | undefined;
let unlistenActivity: UnlistenFn | undefined;
// "Hey Buzu" was heard: the star gives one short flash, like a tap on the shoulder.
let unlistenWake: UnlistenFn | undefined;
let wakeFlashTimer = 0;
const wakeHeard = ref(false);
function flashWakeHeard() {
  window.clearTimeout(wakeFlashTimer);
  wakeHeard.value = false;
  void nextTick(() => {
    if (closed) return;
    wakeHeard.value = true;
    wakeFlashTimer = window.setTimeout(() => { wakeHeard.value = false; }, 900);
  });
}
const activitySuggestion = shallowRef<ActivitySuggestion | null>(null);
const scheduledBlock = shallowRef<ScheduledBlock | null>(null);
let advicePending = false;
let adviceReading = false;
let controlsRequested = false;
let outsideCloseRequested = false;
let surfaceRevision = 0;
let finishPanelExit: (() => void) | undefined;
let tiles: { el: HTMLElement; center: number; influence: number }[] = [];

const mode = computed(() => preferences.value.modes.active);
const activeSet = computed(() => preferences.value.modes.sets.find(set => set.id === preferences.value.modes.activeSet));
const windowsPinsSet = computed(() => preferences.value.modes.sets.find(set => set.source === 'windows-taskbar'));
const activeWindowsPins = computed(() => activeSet.value?.source === 'windows-taskbar' ? activeSet.value : undefined);
const modeSelection = computed(() => mode.value === 'everyday' ? undefined : preferences.value.modes.apps[mode.value]);
const windows = computed(() => matchDockWindows(windowRows.value, apps.value,
  activeSet.value?.apps ?? modeSelection.value ?? preferences.value.pins));
const groups = computed(() => dockGroups(windows.value, apps.value, preferences.value.pins));
const modeCatalog = computed(() => modeApps(apps.value, windows.value));
const modeAllowed = computed(() => {
  if (activeSet.value) return new Set(activeSet.value.apps);
  return mode.value === 'everyday' ? null : new Set(modeSelection.value ?? defaultModeApps(mode.value, modeCatalog.value));
});
const focusMinutesLeft = computed(() =>
  Math.max(0, Math.ceil(((preferences.value.modes.focusUntil ?? 0) - clock.value.getTime()) / 60_000)));
const modeLabel = computed(() => activeSet.value ? `Working set: ${activeSet.value.name}`
  : `Taskbar mode: ${dockModes[mode.value].label}${focusMinutesLeft.value ? ` · ${focusMinutesLeft.value} min left` : ''}`);
const pendingContext = computed(() => {
  if (activeSet.value) return activeSet.value.context ? { work: activeSet.value.context, appKey: '' } : null;
  if (mode.value === 'everyday') return dockContext(windows.value, activeWindow.value, preferences.value.suggestions);
  if (mode.value === 'study') return { work: 'study', appKey: '' } as const;
  return null;
});
const suggestionsHeld = computed(() => pointerInDock.value || Boolean(surface.value) || switching.value
  || Boolean(draggingPin.value) || draggingFile.value);
const contextActive = computed(() => preferences.value.contextControls && visible.value && documentVisible.value
  && !smartConcealed.value && !dismissing.value);
const media = useMediaState(() => contextActive.value, 'dock_media_state');
const mediaAction = computed(() => media.value?.session && media.value.canToggle && !media.value.unavailable ? media.value : undefined);
const focusDeadline = computed(() => focusMinutesLeft.value > 0 ? preferences.value.modes.focusUntil : null);
const contextKind = ref<'focus' | 'media'>();
const contextFocused = ref(false);
const contextBusy = ref(false);
const contextError = ref('');
const preferredContext = computed(() => focusDeadline.value ? 'focus' : mediaAction.value ? 'media' : undefined);
watch([contextActive, preferredContext, () => suggestionsHeld.value || contextFocused.value], ([active, preferred, held]) => {
  if (!active) contextFocused.value = false;
  if (!active || !held) contextKind.value = active ? preferred : undefined;
}, { immediate: true });
watch([contextKind, focusDeadline, () => mediaAction.value?.revision], () => { contextError.value = ''; });
const contextLabel = computed(() => {
  if (contextKind.value === 'focus') {
    return focusDeadline.value ? `End focus timer · ${focusMinutesLeft.value} min left` : 'Focus timer ended';
  }
  const current = mediaAction.value;
  return current ? `${current.playing ? 'Pause' : 'Play'} ${current.title || 'Windows media'}` : 'Playback unavailable';
});
const contextDisabled = computed(() => contextBusy.value || (contextKind.value === 'focus' ? !focusDeadline.value : !mediaAction.value));
watch([() => pendingContext.value?.work, () => pendingContext.value?.appKey, suggestionsHeld], (_, __, cleanup) => {
  if (suggestionsHeld.value) return;
  const context = pendingContext.value;
  const timer = window.setTimeout(() => { shownContext.value = context; }, 550);
  cleanup(() => window.clearTimeout(timer));
}, { immediate: true });
const suggestionContext = computed(() => activeSet.value || mode.value === 'study' ? pendingContext.value
  : mode.value === 'everyday' && shownContext.value?.appKey ? shownContext.value : null);
const contextSuggestions = computed(() => dockSuggestions(suggestionContext.value, apps.value,
  modeAllowed.value ? [...modeAllowed.value] : preferences.value.pins, preferences.value.suggestions));
const contextSource = computed(() => {
  const key = shownContext.value?.appKey;
  return apps.value.find(app => app.key === key)?.name || windows.value.find(row => row.app_key === key)?.app;
});
const pinnedSites = computed(() => !activeSet.value && mode.value === 'everyday' ? preferences.value.suggestions.sitePins.map(siteSuggestion) : []);
const showSuggestions = computed(() => activeSet.value ? Boolean(activeSet.value.context) : mode.value === 'everyday' || mode.value === 'study');
const showSuggestionTool = computed(() => showSuggestions.value && (preferences.value.suggestions.enabled || pinnedSites.value.length > 0));
const mappedApp = computed(() => {
  const row = windows.value.find(item => item.id === suggestionWindow.value);
  if (!row || !isDockAppKey(row.app_key)) return undefined;
  return { key: row.app_key, name: apps.value.find(app => app.key === row.app_key)?.name || row.app };
});
const railItems = computed(() => dockRailItems(groups.value, preferences.value.folders));
const keepModeWindows = computed(() => Boolean(modeAllowed.value) && preferences.value.keepOpenAppsInModes);
const modeRail = computed(() => {
  if (activeWindowsPins.value) return windowsPinGroups(groups.value, apps.value, activeWindowsPins.value.apps, keepModeWindows.value);
  const allowed = modeAllowed.value;
  if (!allowed) return railItems.value;
  const visible = visibleModeGroups(groups.value, apps.value, allowed, keepModeWindows.value);
  const folders = preferences.value.folders.filter(folder => folder.members.every(key => allowed.has(key)));
  return dockRailItems(visible, folders);
});
const folders = computed(() => railItems.value.filter(isFolder));
const currentFolder = computed(() => folders.value.find(folder => folder.key === selectedFolder.value));
const foundFolders = computed(() => folders.value.filter(folder =>
  folder.name.toLocaleLowerCase().includes(filter.value.trim().toLocaleLowerCase()),
));
const currentGroup = computed(() => {
  const key = selectedGroup.value;
  const group = groups.value.find(item => item.key === key);
  const app = apps.value.find(item => item.key === key);
  return group ?? (app ? { key, name: app.name, app, windows: [], pinned: false } : undefined);
});
const groupTargets = computed(() => railItems.value.filter(item => item.pinned
  && (isFolder(item) ? !item.folder.members.includes(selectedGroup.value) : item.key !== selectedGroup.value)));
const groupOptions = ref(false);
const closingWindows = ref(false);
const railKeys = computed(() => modeRail.value.map(item => item.key));
const modeDividers = computed(() => preferences.value.dividers.filter(
  divider => !divider.setId || divider.setId === activeSet.value?.id,
));
const dividerSlots = computed(() => {
  const slots = new Map<number, DockDivider>();
  for (const divider of modeDividers.value) {
    const position = dividerPosition(railKeys.value, divider);
    if (position >= 0 && !slots.has(position)) slots.set(position, divider);
  }
  return slots;
});
const currentDivider = computed(() => modeDividers.value.find(divider => divider.id === selectedDivider.value));
const currentDividerSlot = computed(() => currentDivider.value ? dividerPosition(railKeys.value, currentDivider.value) : -1);
const dividerAnchor = computed(() => {
  const key = surface.value === 'folder' ? selectedFolder.value : surface.value === 'group' && groupOptions.value ? selectedGroup.value : '';
  return railKeys.value.includes(key) && (isDockAppKey(key) || preferences.value.folders.some(folder => folder.id === key)) ? key : '';
});
const dividerSides = ['before', 'after'] as const;
const recentTarget = computed(() => {
  const group = currentGroup.value;
  if (!groupOptions.value || !group) return null;
  if (group.app) return { kind: 'app' as const, id: group.app.id };
  return group.windows[0] ? { kind: 'window' as const, id: group.windows[0].id } : null;
});
const previewsPerPage = 3;
const previewPageCount = computed(() => Math.ceil((currentGroup.value?.windows.length ?? 0) / previewsPerPage));
const previewRows = computed(() => {
  const first = previewPage.value * previewsPerPage;
  return currentGroup.value?.windows.slice(first, first + previewsPerPage) ?? [];
});
const panelTitle = computed(() => {
  switch (surface.value) {
    case 'tools': return 'Dock tools';
    case 'settings': return 'Taskbar settings';
    case 'apps': return showWindowsPinsOnly.value ? activeWindowsPins.value?.name ?? windowsPinsSetName : 'Installed apps';
    case 'group': return currentGroup.value?.name ?? 'App windows';
    case 'folder': return currentFolder.value?.name ?? 'App group';
    case 'divider': return 'Divider';
    case 'file-error': return 'Couldn’t open file';
    case 'sound': return 'Sound';
    case 'wifi': return 'Wi-Fi';
    case 'tray': return 'System tray';
    case 'system-error': return 'Windows controls';
    case 'suggestions': return 'Suggestions';
    case 'modes': return 'Taskbar modes';
    case 'setup': return 'Set up your taskbar';
    default: return 'Open windows';
  }
});
const railLimit = computed(() => {
  if (!activeWindowsPins.value) return 7;
  const bottom = edge.value === 'bottom';
  const unscaled = (bottom ? viewport.value.width : viewport.value.height) * 100 / scale.value;
  return Math.max(3, Math.floor((unscaled - (bottom ? 390 : 200) - dividerSlots.value.size * 16) / (bottom ? 50 : 57)));
});
const legacyPaged = computed(() => Boolean(activeWindowsPins.value) && modeRail.value.length > railLimit.value);
const legacyPageSize = computed(() => railLimit.value - (legacyPaged.value ? 2 : 0));
const legacyLastPage = computed(() => Math.max(0, Math.ceil(modeRail.value.length / legacyPageSize.value) - 1));
const extraGroups = computed(() => !activeWindowsPins.value && (railLock.value?.overflow ?? (modeRail.value.length > railLimit.value)));
const recent = computed(() => {
  if (activeWindowsPins.value) {
    const first = Math.min(legacyPage.value, legacyLastPage.value) * legacyPageSize.value;
    return modeRail.value.slice(first, first + legacyPageSize.value);
  }
  if (railLock.value) {
    const latest = new Map(modeRail.value.map(group => [group.key, group]));
    return railLock.value.groups.map(group => latest.get(group.key) ?? { ...group, windows: [] });
  }
  const limit = railLimit.value - (extraGroups.value ? 1 : 0);
  return railWithinLimit(modeRail.value, limit, group => group.windows.some(row => row.id === railForeground.value));
});
type RailEntry = { key: string; divider: DockDivider; group?: never } | { key: string; group: DockRailItem; divider?: never };
const railEntries = computed(() => {
  const keys = recent.value.map(item => item.key);
  const positions = new Map<string, Partial<Record<DockDivider['side'], DockDivider>>>();
  const occupied = new Set<number>();
  for (const divider of dividerSlots.value.values()) {
    const position = dividerPosition(keys, divider);
    if (position < 0 || occupied.has(position)) continue;
    occupied.add(position);
    positions.set(divider.anchor, { ...positions.get(divider.anchor), [divider.side]: divider });
  }
  return recent.value.flatMap<RailEntry>(group => {
    const { before, after } = positions.get(group.key) ?? {};
    return [
      ...(before ? [{ key: before.id, divider: before }] : []),
      { key: group.key, group },
      ...(after ? [{ key: after.id, divider: after }] : []),
    ];
  });
});
const overflowHasWindows = computed(() => {
  if (!extraGroups.value) return false;
  const shown = new Set(recent.value.map(group => group.key));
  return modeRail.value.some(group => group.windows.length && !shown.has(group.key));
});
const overflowLabel = computed(() => overflowHasWindows.value ? 'More windows' : 'More apps');
const legacyRailCount = computed(() => activeWindowsPins.value ? modeRail.value.length : 0);
watch(legacyRailCount, count => {
  if (visible.value) void invoke('dock_rail_apps', { count }).catch(fail);
});
watch(() => activeWindowsPins.value?.id, () => { legacyPage.value = 0; });
watch(legacyLastPage, last => { legacyPage.value = Math.min(legacyPage.value, last); });
const foundApps = computed(() => {
  const legacy = showWindowsPinsOnly.value ? activeWindowsPins.value : undefined;
  if (legacy) {
    const byKey = new Map(apps.value.map(app => [app.key, app]));
    const nameFilter = filter.value.trim().toLocaleLowerCase();
    return legacy.apps.flatMap(key => {
      const app = byKey.get(key);
      return app?.name.toLocaleLowerCase().includes(nameFilter) ? [app] : [];
    });
  }
  const pinOrder = new Map(preferences.value.pins.map((key, index) => [key, index]));
  return apps.value.filter(app =>
    (!showPinsOnly.value || pinOrder.has(app.key))
    && app.name.toLocaleLowerCase().includes(filter.value.trim().toLocaleLowerCase()),
  ).sort((a, b) => (pinOrder.get(a.key) ?? Infinity) - (pinOrder.get(b.key) ?? Infinity));
});
const foundWindows = computed(() => windows.value.filter(window => `${window.app} ${window.title}`.toLocaleLowerCase().includes(filter.value.trim().toLocaleLowerCase())));
const icons = shallowReactive(new Map<string, string | null>());
const requestKey = ({ kind, id }: IconRequest) => `${kind}:${id}`;
const iconKey = (request: IconRequest) => request.cacheKey ?? requestKey(request);
const iconRequests = new WeakMap<Element, IconRequest>();
const pendingIcons = new Map<string, IconRequest>();
const loadingIcons = new Set<string>();
const unavailableIcons = new Map<string, string>();
let iconBatches = 0;
let iconPumpQueued = false;
const iconObserver = new IntersectionObserver(entries => {
  for (const entry of entries) {
    if (!entry.isIntersecting) continue;
    const request = iconRequests.get(entry.target);
    if (request) queueIcon(request);
    iconObserver.unobserve(entry.target);
  }
});

const vIcon: Directive<HTMLElement, IconRequest | null> = {
  mounted(element, { value }) {
    if (!value) return;
    iconRequests.set(element, value);
    if (value.rail) queueIcon(value);
    else iconObserver.observe(element);
  },
  updated(element, { value, oldValue }) {
    if (!value) {
      iconRequests.delete(element);
      iconObserver.unobserve(element);
      return;
    }
    if (oldValue && iconKey(value) === iconKey(oldValue) && requestKey(value) === requestKey(oldValue)) return;
    iconRequests.set(element, value);
    if (value.rail) queueIcon(value);
    else iconObserver.observe(element);
  },
  unmounted(element) { iconObserver.unobserve(element); },
};

function queueIcon(request: IconRequest) {
  const key = iconKey(request);
  if (closed || icons.has(key) || unavailableIcons.get(key) === requestKey(request)) return;
  const pending = pendingIcons.get(key);
  if (!pending || request.rail || !pending.rail) pendingIcons.set(key, request);
  if (iconPumpQueued) return;
  iconPumpQueued = true;
  queueMicrotask(() => {
    iconPumpQueued = false;
    loadIcons();
  });
}

function loadIcons() {
  while (!closed && iconBatches < 2) {
    const batch = [...pendingIcons]
      .filter(([key]) => !loadingIcons.has(key))
      .sort(([, a], [, b]) => Number(Boolean(b.rail)) - Number(Boolean(a.rail)))
      .slice(0, 6);
    if (!batch.length) return;
    for (const [key] of batch) loadingIcons.add(key);
    iconBatches++;
    let finishDelivery: () => void = () => {};
    const delivery = new Promise<void>(resolve => { finishDelivery = resolve; });
    let remaining = batch.length;
    let deliveryTimeout = 0;
    const onIcon = new Channel<{ index: number; source: string | null }>(({ index, source }) => {
      if (--remaining === 0) finishDelivery();
      const item = batch[index];
      if (closed || !item) return;
      const [key, request] = item;
      const queued = pendingIcons.get(key);
      if (!queued || requestKey(queued) !== requestKey(request)) return;
      if (source) {
        icons.set(key, source);
        unavailableIcons.delete(key);
      } else {
        unavailableIcons.set(key, requestKey(request));
      }
    });
    void invoke('dock_icons', {
      items: batch.map(([, { kind, id }]) => ({ kind, id })), onIcon,
    }).then(() => {
      // Large icons arrive through an asynchronous WebView fetch.
      if (remaining) deliveryTimeout = window.setTimeout(finishDelivery, 2000);
      return delivery;
    }).catch(() => {}).finally(() => {
      window.clearTimeout(deliveryTimeout);
      for (const [key, request] of batch) {
        loadingIcons.delete(key);
        const queued = pendingIcons.get(key);
        if (queued && requestKey(queued) === requestKey(request)) pendingIcons.delete(key);
      }
      iconBatches--;
      loadIcons();
    });
  }
}

function fail(cause: unknown) { error.value = String(cause); }

async function refreshWindows() {
  const request = ++refreshRevision;
  const foregroundAtRequest = foregroundRevision;
  const items = await invoke<DockWindow[]>('dock_windows');
  if (closed || request !== refreshRevision) return;
  const index = new Map(windows.value.map((row, order) => [row.id, order]));
  windowRows.value = items.sort((a, b) => (index.get(a.id) ?? 128) - (index.get(b.id) ?? 128));
  if (foregroundRevision === foregroundAtRequest) {
    activeWindow.value = items.find(row => row.active)?.id ?? null;
    if (!hovered) railForeground.value = activeWindow.value;
  }
  const live = new Set(items.map(row => `window:${row.id}`));
  for (const key of icons.keys()) if (key.startsWith('window:') && !live.has(key)) icons.delete(key);
  for (const key of unavailableIcons.keys()) if (key.startsWith('window:') && !live.has(key)) unavailableIcons.delete(key);
}

interface WindowsPins { apps: DockApp[]; keys: string[]; dividerKeys: string[]; skipped: number }
let loadedWindowsPins = false;

function migrateWindowsDividers(dividerKeys: string[]) {
  const { modes, dividers } = readDockPreferences();
  const legacy = modes.sets.find(set => set.source === 'windows-taskbar');
  if (!legacy || !legacy.apps.some(key => dividerKeys.includes(key))) return;
  const split = splitWindowsPins(legacy.apps, dividerKeys, legacy.id);
  const sets = modes.sets.map(set => set.id === legacy.id ? { ...set, apps: split.apps } : set);
  saveDockPreferences({ modes: { ...modes, sets }, dividers: [...dividers, ...split.dividers] });
}

function loadCatalog(): Promise<void> {
  const includeWindowsPins = Boolean(windowsPinsSet.value) && !loadedWindowsPins;
  if (apps.value.length && !includeWindowsPins) return Promise.resolve();
  if (catalogRequest) return includeWindowsPins
    ? catalogRequest.then(() => loadedWindowsPins ? undefined : loadCatalog()) : catalogRequest;
  const request = () => includeWindowsPins
    ? invoke<WindowsPins>('dock_windows_pins').then(result => {
      if (!closed) migrateWindowsDividers(result.dividerKeys);
      loadedWindowsPins = true;
      return result.apps;
    })
      .catch(() => invoke<DockApp[]>('dock_apps'))
    : invoke<DockApp[]>('dock_apps');
  catalogRequest = request().then(items => {
    if (!closed && items.length >= apps.value.length) apps.value = items;
  }).finally(() => { catalogRequest = undefined; });
  return catalogRequest;
}

async function changeSurface(next: Surface | null, activate = true) {
  if (switching.value || dismissing.value || next === surface.value) return;
  if (next !== 'group') {
    cancelHoverPreview();
    hoverPreview = false;
  }
  switching.value = true;
  endPeek();
  const revision = ++surfaceRevision;
  loading.value = false;
  error.value = '';
  try {
    if (next === null) {
      const exit = new Promise<void>(resolve => { finishPanelExit = resolve; });
      surface.value = null;
      await exit;
      if (!closed && !dismissing.value) await invoke('dock_panel', { expanded: false });
      return;
    }
    const anchor = anchorFor(next);
    const quickSettings = next === 'settings';
    if (surface.value === null || anchoredPanel.value !== anchor || quickSettings !== (surface.value === 'settings')) {
      await invoke('dock_panel', { expanded: true, activate, anchor, quickSettings });
      regionKey = '';
    }
    if (closed || dismissing.value) return;
    surface.value = next;
    filter.value = '';
    if (next === 'apps' || next === 'windows') {
      await nextTick();
      search.value?.focus();
    } else if (anchor || next === 'tools') {
      await nextTick();
      if (anchor) positionSystemPanel();
      panelSurface.value?.focus({ preventScroll: true });
    }
    const load = next === 'windows' ? refreshWindows
      : (next === 'apps' || next === 'modes') && !apps.value.length ? loadCatalog : undefined;
    if (load) {
      loading.value = true;
      void load().catch(cause => {
        if (!closed && revision === surfaceRevision) fail(cause);
      }).finally(() => {
        if (!closed && revision === surfaceRevision) loading.value = false;
      });
    }
  } catch (cause) { fail(cause); }
  finally {
    switching.value = false;
    if (outsideCloseRequested) {
      outsideCloseRequested = false;
      if (surface.value) void changeSurface(null);
      else showRequestedControls();
    } else showRequestedControls();
  }
}

function toggle(next: Surface) {
  if (next === 'apps') {
    showPinsOnly.value = false;
    showWindowsPinsOnly.value = false;
  }
  void changeSurface(surface.value === next ? null : next);
}

function showOverflow() {
  showPinsOnly.value = false;
  showWindowsPinsOnly.value = false;
  void changeSurface(overflowHasWindows.value ? 'windows' : 'apps');
}

function showLegacyApps() {
  showPinsOnly.value = false;
  showWindowsPinsOnly.value = true;
  void changeSurface('apps');
}

function pageLegacyApps(by: number) {
  legacyPage.value = Math.max(0, Math.min(legacyLastPage.value, legacyPage.value + by));
  settle();
  cancelHoverPreview();
}

function openGroup(group: DockGroup, fromHover = false, options = false) {
  if (switching.value || dismissing.value || surface.value === 'group' && fromHover && !hoverPreview) return;
  if (selectedGroup.value !== group.key) previewPage.value = 0;
  hoverPreview = fromHover;
  groupOptions.value = options;
  groupTarget.value = '';
  selectedGroup.value = group.key;
  void changeSurface('group', !fromHover);
}

function openFolder(folder: DockFolderTile, toggleOpen = false) {
  if (switching.value || dismissing.value) return;
  cancelHoverPreview();
  if (toggleOpen && surface.value === 'folder' && selectedFolder.value === folder.key) {
    void changeSurface(null);
    return;
  }
  selectedFolder.value = folder.key;
  renamingFolder.value = false;
  void changeSurface('folder');
}

function selectTile(item: DockRailItem, event: MouseEvent) {
  if (isFolder(item)) openFolder(item, true);
  else selectGroup(item, event);
}

function openTileOptions(item: DockRailItem) {
  cancelHoverPreview();
  if (isFolder(item)) openFolder(item);
  else openGroup(item, false, true);
}

function selectGroup(group: DockGroup, event?: MouseEvent) {
  cancelHoverPreview();
  if (group.windows.length > 1) openGroup(group);
  else if (group.windows[0]) {
    const icon = (event?.currentTarget as HTMLElement | undefined)?.querySelector('.tile-graphic')
      ?? (surface.value === 'folder' ? rail.value?.querySelector('[data-folder][aria-expanded="true"] .tile-graphic') : null);
    const slot = icon && !window.matchMedia('(prefers-reduced-motion: reduce)').matches
      ? nativeSlot(icon)
      : undefined;
    void focusWindow(group.windows[0], false, slot);
  }
  else if (group.app) void launchApp(group.app);
}

function offerHoverPreview(event: PointerEvent, group: DockRailItem) {
  cancelHoverPreview();
  if (isFolder(group) || draggingPin.value || event.pointerType !== 'mouse' || event.buttons || group.windows.length < 2
    || surface.value && !(surface.value === 'group' && hoverPreview)) return;
  previewHoverTimer = window.setTimeout(() => {
    const latest = groups.value.find(item => item.key === group.key);
    if (latest && latest.windows.length > 1) openGroup(latest, true);
  }, 420);
}

function cancelHoverPreview() {
  window.clearTimeout(previewHoverTimer);
}

function leaveDock() {
  pointerInDock.value = false;
  endPeek();
  cancelHoverPreview();
  if (!draggingPin.value) pinGesture = undefined;
  if (!hoverPreview) return;
  hoverDismissTimer = window.setTimeout(() => {
    if (hoverPreview) void changeSurface(null);
  }, 260);
}

function enterDock() {
  pointerInDock.value = true;
  window.clearTimeout(hoverDismissTimer);
}

function queuePreviews() {
  previewPending = true;
  if (previewReading || previewFrame || closed) return;
  previewFrame = requestAnimationFrame(() => { void updatePreviews(); });
}

function nativeSlot(element: Element): NativeSlot {
  const rect = element.getBoundingClientRect();
  const scale = window.devicePixelRatio;
  const x = Math.round(rect.left * scale);
  const y = Math.round(rect.top * scale);
  return { x, y, width: Math.round(rect.right * scale) - x, height: Math.round(rect.bottom * scale) - y };
}

function positionSystemPanel() {
  const panel = panelSurface.value;
  const trigger = systemTrigger.value;
  const dock = railSurface.value;
  if (!panel || !trigger || !dock || !panel.offsetParent) return;
  const bounds = panel.offsetParent.getBoundingClientRect();
  const button = trigger.getBoundingClientRect();
  const railBounds = dock.getBoundingClientRect();
  const { offsetWidth: width, offsetHeight: height } = panel;
  const margin = 8;
  const bottom = edge.value === 'bottom';
  const x = bottom ? (button.left + button.right - width) / 2
    : edge.value === 'left' ? railBounds.right + margin : railBounds.left - width - margin;
  const y = bottom ? railBounds.top - height - margin : (button.top + button.bottom - height) / 2;
  const left = Math.round(Math.max(margin, Math.min(x - bounds.left, window.innerWidth - width - margin)));
  const top = Math.round(Math.max(margin, Math.min(y - bounds.top, window.innerHeight - height - margin)));
  if (panel.style.left !== `${left}px`) panel.style.left = `${left}px`;
  if (panel.style.top !== `${top}px`) panel.style.top = `${top}px`;
}

function queueSideRegions() {
  if (closed || regionFrame || !visible.value || (edge.value === 'bottom' && !smartHide.value && !surface.value && !legacyRailCount.value)) return;
  regionFrame = requestAnimationFrame(() => {
    regionFrame = 0;
    const anchor = anchoredPanel.value;
    if (anchor) positionSystemPanel();
    const expanded = Boolean(surface.value);
    const wide = legacyRailCount.value > 0;
    if (closed || !visible.value || (edge.value === 'bottom' && !smartHide.value && !expanded && !wide) || !railSurface.value
      || (switching.value && !expanded)) return;
    const ratio = window.devicePixelRatio;
    const pad = expanded ? 0 : Math.round(12 * ratio);
    const width = Math.round(window.innerWidth * ratio);
    const height = Math.round(window.innerHeight * ratio);
    const position = edge.value;
    const railBox = nativeSlot(railSurface.value);
    const boxes = position === 'bottom' && !expanded && !wide ? [] : [railBox];
    const panel = panelSurface.value;
    if (expanded && panel) {
      // Use layout coordinates so the opening animation does not move the hit area.
      boxes.push({
        x: Math.round(panel.offsetLeft * ratio), y: Math.round(panel.offsetTop * ratio),
        width: Math.round(panel.offsetWidth * ratio), height: Math.round(panel.offsetHeight * ratio),
      });
    }
    const clip = (rect: NativeSlot, pad = 0) => {
      const x = Math.max(0, rect.x - pad);
      const y = Math.max(0, rect.y - pad);
      return { x, y, width: Math.min(width, rect.x + rect.width + pad) - x, height: Math.min(height, rect.y + rect.height + pad) - y };
    };
    const areas = boxes.map(rect => clip(rect, pad));
    if (boxes.length && magnificationVisible && rail.value) {
      // Extend the window's paint region only along the app icons, while they are lifted.
      const track = nativeSlot(rail.value);
      const margin = Math.round(24 * ratio * scale.value / 100);
      const overlap = Math.round(8 * ratio);
      const right = railBox.x + railBox.width;
      const overflow = position === 'bottom'
        ? { x: track.x - overlap, y: railBox.y - margin, width: track.width + 2 * overlap, height: margin + overlap }
        : {
            x: position === 'left' ? right - overlap : railBox.x - margin,
            y: track.y - overlap, width: margin + overlap, height: track.height + 2 * overlap,
          };
      areas.push(clip(overflow));
    }
    const visibleAreas = areas.filter(area => area.width > 0 && area.height > 0);
    const measuredRail = smartHide.value ? railBox : null;
    const key = JSON.stringify([position, visibleAreas, measuredRail, anchor]);
    if (key === regionKey) return;
    regionKey = key;
    void invoke<boolean>('dock_side_regions', {
      edge: position, areas: visibleAreas, rail: measuredRail, anchor, viewport: { width, height },
    })
      .then(applied => {
        if (applied) regionRetries = 0;
        if (applied || regionKey !== key) return;
        // Measured for an older window size or scale; measure again once it settles.
        regionKey = '';
        if (regionRetries++ < 20) setTimeout(queueSideRegions, 100);
      })
      .catch(() => { if (regionKey === key) regionKey = ''; });
  });
}

const regionObserver = new ResizeObserver(entries => {
  queueSideRegions();
  if (surface.value === 'group' && entries.some(entry => entry.target === panelSurface.value)) queuePreviews();
});
watch([railSurface, rail, panelSurface, systemTrigger], ([currentRail, iconTrack, currentPanel, currentTrigger]) => {
  regionObserver.disconnect();
  if (currentRail) regionObserver.observe(currentRail);
  if (iconTrack) regionObserver.observe(iconTrack);
  if (currentPanel) regionObserver.observe(currentPanel);
  if (currentTrigger) regionObserver.observe(currentTrigger);
  queueSideRegions();
}, { flush: 'post' });
watch([edge, visible, panelReady, switching, smartHide, surface, legacyRailCount], queueSideRegions, { flush: 'post' });

async function updatePreviews() {
  previewFrame = 0;
  previewPending = false;
  previewReading = true;
  const ready = visible.value && panelReady.value && surface.value === 'group' && !document.hidden;
  const slots = ready ? previewDeck.value?.querySelectorAll<HTMLElement>('[data-preview-id]') : undefined;
  const items = Array.from(slots ?? [], element => ({
    id: element.dataset.previewId, slot: nativeSlot(element),
  }));
  try {
    if (items.length || nativePreviews) {
      nativePreviews = items.length > 0;
      await invoke('dock_thumbnails', { items });
    }
  }
  catch { /* The app icons remain available when DWM cannot show a preview. */ }
  finally {
    previewReading = false;
    if (previewPending) queuePreviews();
  }
}

watch(previewPageCount, count => { previewPage.value = Math.min(previewPage.value, Math.max(0, count - 1)); });
watch([previewRows, previewDeck, surface, visible, panelReady], queuePreviews, { flush: 'post' });

function catalogIcon(app: DockApp): IconRequest {
  return { kind: 'app', id: app.id, cacheKey: `group:${app.key}` };
}

function groupIcon(group: DockRailItem): IconRequest | null {
  if (isFolder(group)) return null;
  if (group.app) return { ...catalogIcon(group.app), rail: true };
  const window = group.windows[0];
  return window ? {
    kind: 'window', id: window.id, rail: true,
    cacheKey: group.key.startsWith('window:') ? undefined : `group:${group.key}`,
  } : null;
}

function groupIconSource(group: DockGroup) {
  const request = groupIcon(group);
  return request ? icons.get(iconKey(request)) : null;
}

function groupActive(group: DockGroup) {
  return group.windows.some(row => row.id === activeWindow.value);
}

function groupLabel(group: DockRailItem) {
  if (isFolder(group)) return group.name;
  if (group.windows.length === 1) return group.windows[0].title;
  return group.windows.length ? `${group.name}, ${group.windows.length} open windows` : `Open ${group.name}`;
}

function saveDockPreferences(patch: Parameters<typeof updateDockPreferences>[0]) {
  try {
    preferences.value = updateDockPreferences(patch);
    settle();
    return true;
  } catch (cause) {
    fail(cause);
    return false;
  }
}

function addDivider(side: DockDivider['side']) {
  if (!dividerAnchor.value || dividerSlots.value.has(dividerPosition(railKeys.value, { anchor: dividerAnchor.value, side }))) return;
  const { dividers, modes } = readDockPreferences();
  const divider: DockDivider = { id: `divider:${crypto.randomUUID()}`, anchor: dividerAnchor.value, side,
    ...(modes.activeSet && { setId: modes.activeSet }) };
  if (saveDockPreferences({ dividers: [...dividers, divider] })) void changeSurface(null);
}

function openDivider(divider: DockDivider) {
  if (surface.value === 'divider' && selectedDivider.value === divider.id) {
    void changeSurface(null);
    return;
  }
  selectedDivider.value = divider.id;
  void changeSurface('divider');
}

function moveDivider(by: -1 | 1) {
  const keys = railKeys.value;
  let slot = currentDividerSlot.value + by;
  while (dividerSlots.value.has(slot)) slot += by;
  if (currentDividerSlot.value < 0 || slot < 0 || slot > keys.length) return;
  const anchor = keys[slot] ?? keys.at(-1);
  if (!anchor) return;
  const { dividers } = readDockPreferences();
  const side = slot === keys.length ? 'after' : 'before';
  saveDockPreferences({ dividers: dividers.map(divider => divider.id === selectedDivider.value ? { ...divider, anchor, side } : divider) });
}

function removeDivider() {
  const { dividers } = readDockPreferences();
  if (saveDockPreferences({ dividers: dividers.filter(divider => divider.id !== selectedDivider.value) })) void changeSurface(null);
}

function saveSuggestions(patch: Partial<DockSuggestionPreferences>) {
  saveDockPreferences({ suggestions: { ...readDockPreferences().suggestions, ...patch } });
}

function selectMode(active: DockMode) {
  const modes = readDockPreferences().modes;
  const focusUntil = active === modes.active && !modes.activeSet ? modes.focusUntil : null;
  if (saveDockPreferences({ modes: { ...modes, active, activeSet: null, focusUntil,
    activity: { manualUntil: Date.now() + activityModeHold } } })) refreshRail();
}

function selectWorkingSet(id: string) {
  const modes = readDockPreferences().modes;
  if (modes.activeSet === id || !modes.sets.some(set => set.id === id)) return;
  if (saveDockPreferences({ modes: { ...modes, activeSet: id, focusUntil: null,
    activity: { manualUntil: Date.now() + activityModeHold } } })) refreshRail();
}

function canSwitchForActivity() {
  return visible.value && !smartConcealed.value && !pointerInDock.value && !surface.value && !switching.value
    && !draggingPin.value && !document.hidden && mayApplyActivityMode(readDockPreferences().modes);
}

async function updateActivityAdvice() {
  if (closed) return;
  if (adviceReading) { advicePending = true; return; }
  adviceReading = true;
  try {
    const advice = await invoke<ActivityAdvice>('activity_advice');
    if (closed) return;
    activitySuggestion.value = advice.current;
    scheduledBlock.value = advice.scheduled;
    if (advice.scheduled || !advice.automatic || !advice.current || !canSwitchForActivity()) return;
    const { id, mode: active } = advice.current;
    if (active === 'focus' && !(readDockPreferences().modes.apps.focus?.length)) return;
    if (!await invoke<boolean>('activity_claim', { id }) || closed || !canSwitchForActivity()) return;
    const modes = readDockPreferences().modes;
    if (saveDockPreferences({ modes: { ...modes, active, activity: { automaticMode: active } } })) refreshRail();
  } catch {
    activitySuggestion.value = null;
    scheduledBlock.value = null;
  } finally {
    adviceReading = false;
    if (advicePending) { advicePending = false; void updateActivityAdvice(); }
  }
}

async function openActivity() {
  try {
    await invoke('activity_open');
    await changeSurface(null);
  } catch (cause) { fail(cause); }
}

watch([surface, switching, pointerInDock, smartConcealed, visible], () => {
  if (canSwitchForActivity() && activitySuggestion.value) void updateActivityAdvice();
});

function saveWorkingSet(next: DockWorkingSet) {
  const modes = readDockPreferences().modes;
  const index = modes.sets.findIndex(set => set.id === next.id);
  if (modes.sets.some(set => set.id !== next.id && set.name.toLowerCase() === next.name.toLowerCase())) {
    fail('That name is already in use.');
    return;
  }
  if (index < 0 && modes.sets.length >= maxWorkingSets) return;
  const sets = [...modes.sets];
  if (index < 0) sets.push(next);
  else sets[index] = next;
  if (saveDockPreferences({ modes: { ...modes, sets } })) refreshRail();
}

async function importWindowsPins() {
  if (importingWindowsPins.value) return;
  importingWindowsPins.value = true;
  windowsPinsNotice.value = '';
  try {
    const { apps: catalog, keys, dividerKeys, skipped } = await invoke<WindowsPins>('dock_windows_pins');
    if (closed) return;
    const { modes, dividers } = readDockPreferences();
    const existing = modes.sets.find(set => set.source === 'windows-taskbar');
    if (!existing && modes.sets.length >= maxWorkingSets) throw Error('Remove a working set to make room for Legacy Lane.');
    let name = windowsPinsSetName;
    for (let suffix = 2; !existing && modes.sets.some(set => set.name.toLowerCase() === name.toLowerCase()); suffix++) {
      name = `${windowsPinsSetName} ${suffix}`;
    }
    const id = existing?.id ?? `set:${crypto.randomUUID()}`;
    const split = splitWindowsPins(keys, dividerKeys, id);
    if (!split.apps.length) throw Error('There are no available Windows taskbar pins to import.');
    const imported: DockWorkingSet = { id, name: existing?.name ?? name,
      apps: split.apps, context: existing?.context ?? null, source: 'windows-taskbar' };
    const nextDividers = dividers.filter(divider => divider.setId !== id || !/^divider:(app|exe):/.test(divider.id));
    for (const divider of split.dividers) {
      const saved = dividers.find(item => item.id === divider.id && split.apps.includes(item.anchor));
      nextDividers.push(saved ?? divider);
    }
    const sets = existing ? modes.sets.map(set => set.id === existing.id ? imported : set) : [...modes.sets, imported];
    loadedWindowsPins = true;
    apps.value = catalog;
    if (!saveDockPreferences({ dividers: nextDividers, modes: { ...modes, sets, activeSet: imported.id, focusUntil: null,
      activity: { manualUntil: Date.now() + activityModeHold } } })) return;
    windowsPinsNotice.value = `${split.apps.length} Windows pins imported${skipped ? ` · ${skipped} unavailable` : ''}.`;
    refreshRail();
  } catch (cause) {
    windowsPinsNotice.value = cause instanceof Error ? cause.message : String(cause);
  } finally { importingWindowsPins.value = false; }
}

function openSetup() {
  setupNotice.value = '';
  void changeSurface('setup');
}

async function chooseSetup(choice: 'windows' | 'fresh') {
  if (setupBusy.value) return;
  setupBusy.value = choice;
  setupNotice.value = '';
  try {
    let pins = { keys: [] as string[], dividerKeys: [] as string[] };
    if (choice === 'windows') {
      const result = await invoke<WindowsPins>('dock_windows_pins');
      if (closed) return;
      if (!result.keys.length) throw Error('No Windows taskbar pins were found. Try Start fresh instead.');
      apps.value = result.apps;
      pins = result;
    }
    if (!saveDockPreferences(everydaySetup(readDockPreferences(), choice, pins))) return;
    refreshRail();
    await changeSurface(null);
  } catch (cause) {
    setupNotice.value = cause instanceof Error ? cause.message : String(cause);
  } finally { setupBusy.value = ''; }
}

function removeWorkingSet(id: string) {
  const modes = readDockPreferences().modes;
  const sets = modes.sets.filter(set => set.id !== id);
  if (sets.length < modes.sets.length && saveDockPreferences({ modes: { ...modes, sets } })) refreshRail();
}

function toggleModeApp(key: string) {
  const modes = readDockPreferences().modes;
  if (modes.activeSet || modes.active === 'everyday' || mode.value !== modes.active || !isDockAppKey(key)) return;
  const selected = modes.apps[modes.active] ?? defaultModeApps(modes.active, modeCatalog.value);
  const apps = new Set(selected);
  if (!apps.delete(key) && apps.size < maxModeApps) apps.add(key);
  if (saveDockPreferences({ modes: { ...modes, apps: { ...modes.apps, [modes.active]: [...apps] } } })) refreshRail();
}

function resetModeApps() {
  const modes = readDockPreferences().modes;
  if (modes.activeSet || modes.active === 'everyday' || mode.value !== modes.active) return;
  delete modes.apps[modes.active];
  if (saveDockPreferences({ modes })) refreshRail();
}

function toggleFocusTimer() {
  const modes = readDockPreferences().modes;
  if (modes.activeSet || modes.active !== 'focus') return;
  const now = Date.now();
  const focusUntil = (modes.focusUntil ?? 0) > now ? null : now + focusMinutes * 60_000;
  tickClock(new Date(now));
  if (saveDockPreferences({ modes: { ...modes, focusUntil } }) && focusUntil) {
    void invoke('activity_focus', { deadline: focusUntil }).catch(() => {});
  }
}

async function runContextControl() {
  if (contextDisabled.value) return;
  contextError.value = '';
  if (contextKind.value === 'focus') {
    const modes = readDockPreferences().modes;
    if (modes.focusUntil && modes.focusUntil === focusDeadline.value) {
      if (!saveDockPreferences({ modes: { ...modes, focusUntil: null } })) contextError.value = 'Could not end the focus timer.';
    }
    return;
  }
  const current = mediaAction.value;
  if (!current) return;
  contextBusy.value = true;
  try {
    await invoke('dock_media_toggle', { revision: current.revision });
  } catch (cause) {
    if (!closed) contextError.value = String(cause);
  } finally {
    contextBusy.value = false;
  }
}

watch(() => preferences.value.modes.focusUntil, (deadline, previous, cleanup) => {
  if (!deadline) {
    if (previous) void invoke('activity_focus', { deadline: null }).catch(() => {});
    return;
  }
  const timer = window.setTimeout(() => {
    const modes = readDockPreferences().modes;
    if (modes.focusUntil === deadline && Date.now() >= deadline) {
      saveDockPreferences({ modes: { ...modes, focusUntil: null } });
    }
  }, Math.max(0, deadline - Date.now()));
  cleanup(() => window.clearTimeout(timer));
}, { immediate: true });

function openAllApps() {
  showPinsOnly.value = false;
  showWindowsPinsOnly.value = false;
  void changeSurface('apps');
}

function toggleSuggestions() {
  if (surface.value !== 'suggestions') suggestionWindow.value = activeWindow.value;
  toggle('suggestions');
}

function toggleSuggestionContext(context: WorkContext) {
  const disabled = readDockPreferences().suggestions.disabled;
  saveSuggestions({ disabled: disabled.includes(context) ? disabled.filter(item => item !== context) : [...disabled, context] });
}

function assignAppContext(event: Event) {
  const app = mappedApp.value;
  if (!app) return;
  const value = (event.target as HTMLSelectElement).value;
  const mappings = { ...readDockPreferences().suggestions.mappings };
  const context = suggestionContexts.find(context => context === value);
  if (context) mappings[app.key] = context;
  else delete mappings[app.key];
  saveSuggestions({ mappings });
  shownContext.value = dockContext(windows.value, suggestionWindow.value, preferences.value.suggestions);
}

function toggleSitePin(site: DockSite) {
  const pins = readDockPreferences().suggestions.sitePins;
  saveSuggestions({ sitePins: pins.includes(site) ? pins.filter(item => item !== site) : [...pins, site] });
}

function hideSuggestion(item: DockSuggestion) {
  if (!suggestionContext.value) return;
  saveSuggestions({ hidden: [...readDockPreferences().suggestions.hidden, `${suggestionContext.value.work}/${item.key}`] });
}

async function openSuggestion(item: DockSuggestion) {
  if ('app' in item) {
    const existing = groups.value.find(group => group.key === item.key)?.windows;
    if (existing?.length) await focusWindow(existing.find(row => row.id === activeWindow.value) ?? existing[0], true);
    else await launchApp(item.app);
    return;
  }
  try {
    await invoke('dock_open_suggested_site', { site: item.site });
    await changeSurface(null);
  } catch (cause) { fail(cause); }
}

function refreshRail() {
  railLock.value = null;
  if (hovered) enterRail();
}

function groupPin(source: string, target: string) {
  const from = groups.value.find(group => group.key === source);
  const into = railItems.value.find(item => item.key === target);
  if (!from || !into) return;
  const next = groupPinnedApp(readDockPreferences(), source, target, `${into.name} & ${from.name}`, `folder:${crypto.randomUUID()}`);
  if (!next || !saveDockPreferences(next)) return;
  refreshRail();
  const folder = folders.value.find(item => item.folder.members.includes(source));
  if (folder && surface.value) openFolder(folder);
}

function detachFolderMember(key?: string) {
  const folder = currentFolder.value;
  if (!folder) return;
  const stored = readDockPreferences();
  const next = key
    ? stored.folders.map(item => item.id === folder.key
      ? { ...item, members: item.members.filter(member => member !== key) } : item)
    : stored.folders.filter(item => item.id !== folder.key);
  if (!saveDockPreferences({ folders: next })) return;
  refreshRail();
  if (!currentFolder.value) void changeSurface(null);
}

function beginFolderRename() {
  folderName.value = currentFolder.value?.name ?? '';
  renamingFolder.value = true;
  void nextTick(() => folderNameInput.value?.focus());
}

const folderNameInput = ref<HTMLInputElement>();
function saveFolderName() {
  const name = folderName.value.trim();
  if (!name || !currentFolder.value) return;
  const folders = readDockPreferences().folders.map(folder => folder.id === selectedFolder.value ? { ...folder, name } : folder);
  if (saveDockPreferences({ folders })) {
    renamingFolder.value = false;
    refreshRail();
  }
}

function startPinDrag(event: PointerEvent, item: DockRailItem) {
  if (!item.pinned || isFolder(item) || !event.isPrimary || event.button !== 0 || event.pointerType === 'touch') return;
  pinGesture = {
    id: event.pointerId, source: item.key, pointX: event.clientX, pointY: event.clientY,
    owner: event.currentTarget as HTMLElement,
  };
}

function endPinDrag(event: PointerEvent) {
  const gesture = pinGesture;
  if (!gesture || event.pointerId !== gesture.id) return;
  const source = draggingPin.value;
  const target = event.type === 'pointerup' && source ? pinTargetAt(event) : undefined;
  pinGesture = undefined;
  draggingPin.value = '';
  dropTarget.value = '';
  if (source && event.type === 'pointerup') {
    suppressPinClick = true;
    window.setTimeout(() => { suppressPinClick = false; }, 0);
    if (target) groupPin(source, target.key);
  }
}

function pinTargetAt(event: PointerEvent) {
  const source = draggingPin.value;
  const target = document.elementFromPoint(event.clientX, event.clientY)
    ?.closest<HTMLElement>('[data-pin-target]')?.dataset.pinTarget;
  const item = target && railItems.value.find(candidate => candidate.key === target);
  return item && source !== item.key && (!isFolder(item) || !item.folder.members.includes(source)) ? item : undefined;
}

function movePinDrag(event: PointerEvent) {
  const gesture = pinGesture;
  if (!gesture || event.pointerId !== gesture.id) return;
  if (!(event.buttons & 1)) {
    endPinDrag(event);
    return;
  }
  if (!draggingPin.value) {
    const distance = Math.hypot(event.clientX - gesture.pointX, event.clientY - gesture.pointY);
    if (distance < 7) return;
    cancelHoverPreview();
    gesture.owner.setPointerCapture(gesture.id);
    draggingPin.value = gesture.source;
  }
  dropTarget.value = pinTargetAt(event)?.key ?? '';
}

function interceptPinClick(event: MouseEvent) {
  if (suppressPinClick && event.detail) {
    event.preventDefault();
    event.stopPropagation();
  }
}

function fileDropApp(item: DockRailItem, keys = fileTargets.value): DockApp | undefined {
  if (!isFolder(item)) return item.app;
  const matches = item.members.flatMap(member =>
    member.app && keys?.has(member.app.key) ? [member.app] : [],
  );
  return matches.length === 1 ? matches[0] : undefined;
}

function acceptsFile(app?: DockApp) {
  return app && fileTargets.value?.has(app.key) || undefined;
}

const fileTileSelector = '[data-file-target], [data-folder]';
const extensionByMime = new Map(Object.entries({
  'application/pdf': 'pdf', 'application/rtf': 'rtf', 'text/plain': 'txt', 'text/csv': 'csv', 'text/markdown': 'md',
  'image/png': 'png', 'image/jpeg': 'jpg', 'image/gif': 'gif', 'image/webp': 'webp', 'image/bmp': 'bmp', 'image/tiff': 'tiff',
  'image/x-icon': 'ico', 'image/vnd.microsoft.icon': 'ico',
  'audio/wav': 'wav', 'audio/x-wav': 'wav', 'audio/mpeg': 'mp3', 'audio/mp4': 'm4a', 'audio/flac': 'flac', 'audio/ogg': 'ogg',
  'video/mp4': 'mp4', 'video/quicktime': 'mov', 'video/webm': 'webm', 'video/x-matroska': 'mkv',
  'application/vnd.openxmlformats-officedocument.wordprocessingml.document': 'docx',
  'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet': 'xlsx',
  'application/vnd.openxmlformats-officedocument.presentationml.presentation': 'pptx',
  'application/vnd.oasis.opendocument.text': 'odt', 'application/vnd.oasis.opendocument.spreadsheet': 'ods',
  'application/vnd.oasis.opendocument.presentation': 'odp',
}));

function isFileGesture(event: DragEvent) {
  return event.isTrusted && event.dataTransfer?.types.includes('Files');
}

function endFileDrag() {
  fileDragDepth = 0;
  draggingFile.value = false;
  window.clearTimeout(dragHoverTimer);
  dragHoverKey = undefined;
  if (dragOpenedPreview) {
    dragOpenedPreview = false;
    if (!closed && hoverPreview && surface.value === 'group') void changeSurface(null);
  }
  offeredExtension = undefined;
  fileOfferRevision++;
  fileTargets.value = undefined;
}

function enterFileDrag(event: DragEvent) {
  if (isFileGesture(event)) {
    fileDragDepth++;
    draggingFile.value = true;
  }
}

function leaveFileDrag(event: DragEvent) {
  if (isFileGesture(event) && --fileDragDepth <= 0) endFileDrag();
}

function overFileDrag(event: DragEvent) {
  event.preventDefault();
  const transfer = event.dataTransfer;
  if (!transfer || !isFileGesture(event) || !visible.value) return;
  const tile = event.target instanceof Element && event.target.closest(fileTileSelector);
  transfer.dropEffect = tile ? 'copy' : 'none';
  trackDragHover(event.target);
  const item = transfer.items.length === 1 ? transfer.items[0] : undefined;
  const extension = item?.kind === 'file' ? extensionByMime.get(item.type) : undefined;
  if (!extension || extension === offeredExtension) return;
  offeredExtension = extension;
  const revision = ++fileOfferRevision;
  void invoke<string[]>('dock_file_offer', { extension }).then(keys => {
    if (revision === fileOfferRevision) fileTargets.value = new Set(keys);
  }).catch(() => undefined);
}

// Resting a dragged file on an open app brings it forward so the file can be
// dropped into its window, like the Windows taskbar.
function trackDragHover(target: EventTarget | null) {
  const element = target instanceof Element ? target : null;
  const card = element?.closest<HTMLElement>('[data-window-id]');
  const key = card ? `window:${card.dataset.windowId}` : element?.closest<HTMLElement>('[data-app-key]')?.dataset.appKey;
  if (key === dragHoverKey) return;
  dragHoverKey = key;
  window.clearTimeout(dragHoverTimer);
  if (key) dragHoverTimer = window.setTimeout(() => raiseForDrag(key), dragRaiseDelay);
}

function raiseForDrag(key: string) {
  if (closed || !draggingFile.value || !visible.value) return;
  // Windows won't switch the active window mid-drag, so this only lifts it.
  const raise = (id: string) => void invoke('dock_raise_for_drop', { id }).catch(() => {});
  if (key.startsWith('window:')) return raise(key.slice('window:'.length));
  const group = groups.value.find(item => item.key === key);
  const action = dragHoverAction(group);
  if (action?.kind === 'focus') raise(action.id);
  else if (action?.kind === 'choose' && group) {
    dragOpenedPreview = true;
    openGroup(group, true);
  }
}

// Resting the pointer on a window preview peeks at that window full size.
// Once peeking, moving to another preview switches at once, like Windows;
// leaving the previews for a moment ends it.
function offerPeek(event: PointerEvent, row: DockWindow) {
  window.clearTimeout(peekTimer);
  if (event.pointerType !== 'mouse' || event.buttons) return endPeek();
  const show = () => {
    if (closed || surface.value !== 'group') return;
    peekTarget.value = row.id;
    void invoke('dock_peek', { id: row.id }).catch(() => { if (peekTarget.value === row.id) peekTarget.value = null; });
  };
  if (peekTarget.value !== null) show();
  else peekTimer = window.setTimeout(show, peekDelay);
}

function leavePeekCard() {
  window.clearTimeout(peekTimer);
  if (peekTarget.value !== null) peekTimer = window.setTimeout(endPeek, peekSwitchGrace);
}

function endPeek() {
  window.clearTimeout(peekTimer);
  if (peekTarget.value === null) return;
  peekTarget.value = null;
  void invoke('dock_peek', { id: null }).catch(() => {});
}

async function postDroppedFile(event: DragEvent) {
  event.preventDefault();
  endFileDrag();
  const transfer = event.dataTransfer;
  const target = event.target instanceof Element && event.target.closest(fileTileSelector);
  if (!transfer || !isFileGesture(event) || !visible.value || !target) return;
  const host = (window as Window & { chrome?: { webview?: {
    postMessageWithAdditionalObjects?: (message: string, objects: FileList) => void;
  } } }).chrome?.webview;
  const ratio = window.devicePixelRatio;
  try {
    if (!host?.postMessageWithAdditionalObjects) throw new Error('Update WebView2 to drop files on the taskbar.');
    host.postMessageWithAdditionalObjects(
      `buzu-dock-file:${Math.round(event.clientX * ratio)},${Math.round(event.clientY * ratio)}`,
      transfer.files,
    );
  } catch (cause) {
    await changeSurface('file-error');
    fail(cause instanceof Error ? cause.message : cause);
  }
}

async function handleFileDrag(event: FileDrag) {
  if (event.kind === 'clear') {
    endFileDrag();
    return;
  }
  const ratio = window.devicePixelRatio;
  const tile = document.elementFromPoint(event.x / ratio, event.y / ratio)
    ?.closest<HTMLElement>(fileTileSelector);
  if (!visible.value || !tile) return;
  try {
    if (event.kind === 'unsupported') throw new Error('Drag one local document, image, or media file.');
    let appId = tile.dataset.fileTarget;
    if (tile.dataset.folder) {
      const group = railItems.value.find(item => item.key === tile.dataset.pinTarget);
      const keys = new Set(await invoke<string[]>('dock_file_offer', { extension: event.extension }));
      const app = group && fileDropApp(group, keys);
      appId = app && String(app.id);
    }
    if (appId === undefined) throw new Error('Open the group and drop the file on the app you want.');
    await invoke('dock_open_drop', { id: event.id, appId: Number(appId), slot: nativeSlot(tile) });
  } catch (cause) {
    await changeSurface('file-error');
    fail(cause instanceof Error ? cause.message : cause);
  }
}

function togglePin(app: DockApp) {
  const pins = preferences.value.pins;
  saveDockPreferences({ pins: pins.includes(app.key) ? pins.filter(key => key !== app.key) : [...pins, app.key] });
}

function movePin(key: string, by: number) {
  const pins = [...preferences.value.pins];
  const index = pins.indexOf(key);
  const next = index + by;
  if (index < 0 || next < 0 || next >= pins.length) return;
  [pins[index], pins[next]] = [pins[next], pins[index]];
  saveDockPreferences({ pins });
}

function onStorage(event: StorageEvent) {
  if (event.key !== dockStorageKey && event.key !== null) return;
  const previous = windowsPinsSet.value?.apps.join();
  preferences.value = readDockPreferences();
  if (windowsPinsSet.value && previous !== windowsPinsSet.value.apps.join()) {
    loadedWindowsPins = false;
    void loadCatalog().catch(fail);
  }
  settle();
  refreshRail();
}

function showRequestedControls() {
  if (!controlsRequested || !visible.value || closed || dismissing.value || switching.value) return;
  controlsRequested = false;
  void changeSurface('settings');
}

function panelExited() {
  finishPanelExit?.();
  finishPanelExit = undefined;
}

function disablePanelInput(panel: Element) {
  panelReady.value = false;
  (panel as HTMLElement).inert = true;
}

function openCatalogApp(app: DockApp) {
  const group = groups.value.find(row => row.key === app.key);
  if (group) selectGroup(group);
  else void launchApp(app);
}

function openAppOptions(app: DockApp) {
  const group = groups.value.find(row => row.key === app.key);
  if (group) openGroup(group, false, true);
}

async function launchApp(app: DockApp) {
  error.value = '';
  try {
    await invoke('dock_launch', { id: app.id });
    await changeSurface(null);
  } catch (cause) { fail(cause); }
}

async function focusWindow(window: DockWindow, activateOnly = false, iconSlot?: NativeSlot) {
  error.value = '';
  // Focusing ends any peek natively.
  globalThis.clearTimeout(peekTimer);
  peekTarget.value = null;
  try {
    await invoke('dock_focus', { id: window.id, activateOnly, iconSlot });
    if (surface.value) await changeSurface(null);
  } catch (cause) {
    if (!surface.value) await changeSurface('windows');
    fail(cause);
  }
}

async function closeWindows(rows: readonly DockWindow[]) {
  if (closingWindows.value || !rows.length) return;
  const revision = surfaceRevision;
  closingWindows.value = true;
  error.value = '';
  try {
    await invoke('dock_close_windows', { ids: rows.map(row => row.id) });
  } catch (cause) {
    if (!closed && revision === surfaceRevision) fail(cause);
  } finally {
    closingWindows.value = false;
    updateWindows();
  }
}

async function saveQuickPreference(change: DockQuickChange) {
  if (quickSaving.value) return;
  quickSaving.value = true;
  error.value = '';
  try {
    await invoke('dock_quick_preference', { change });
  } catch (cause) { fail(cause); }
  finally { quickSaving.value = false; }
}

async function openTaskbarSettings() {
  error.value = '';
  try {
    await invoke('dock_open_settings');
    if (surface.value === 'settings') await changeSurface(null);
  } catch (cause) { fail(cause); }
}

async function restoreWindowsTaskbar() {
  try {
    await invoke('dock_restore_taskbar');
  } catch (cause) {
    fail(cause);
  }
}

async function openClipboard() {
  try {
    await changeSurface(null);
    await invoke('clipboard_open');
  } catch (cause) {
    fail(cause);
  }
}
async function openSystemFlyout(flyout: SystemFlyout) {
  if (openingFlyout.value || switching.value) return;
  openingFlyout.value = true;
  try {
    await invoke('dock_system_flyout', { flyout });
    await changeSurface(null);
  } catch (cause) {
    await changeSurface('system-error');
    fail(cause);
  } finally {
    openingFlyout.value = false;
  }
}

function tickClock(now = new Date()) {
  window.clearTimeout(clockTimer);
  if (closed || !dockVisible.value) return;
  clock.value = now;
  clockTimer = window.setTimeout(tickClock, 60_000 - clock.value.getTime() % 60_000);
}

async function refreshSystem() {
  window.clearTimeout(systemTimer);
  if (closed || !dockVisible.value || systemReading) return;
  systemReading = true;
  try {
    const next = await invoke<SystemStatus | null>('dock_system_status');
    if (closed) return;
    if (next?.network !== system.value?.network || next?.batteryPercent !== system.value?.batteryPercent
      || next?.charging !== system.value?.charging) system.value = next;
  } catch {
    system.value = null;
  } finally {
    systemReading = false;
    if (!closed && dockVisible.value) systemTimer = window.setTimeout(refreshSystem, 20_000);
  }
}

watch(dockVisible, shown => {
  tickClock();
  void refreshSystem();
  if (shown) scheduleWindowRefresh();
  else {
    window.clearTimeout(windowRefreshTimer);
    windowRefreshTimer = undefined;
    clearVolumeFeedback();
  }
});

function magnify(event: PointerEvent) {
  if (!preferences.value.magnifyIcons || event.pointerType === 'touch' || window.matchMedia('(prefers-reduced-motion: reduce)').matches || !rail.value) return;
  const sideways = edge.value !== 'bottom';
  pointerAxis = sideways ? event.clientY : event.clientX;
  if (!tiles.length || tileGeometryStale) {
    tiles = Array.from(rail.value.querySelectorAll<HTMLElement>('.window-tile'), el => {
      const bounds = el.getBoundingClientRect();
      const center = sideways ? bounds.top + bounds.height / 2 : bounds.left + bounds.width / 2;
      return { el, center, influence: Number(el.style.getPropertyValue('--influence')) };
    });
    tileGeometryStale = false;
  }
  if (!tiles.length) return;
  window.clearTimeout(magnificationTimer);
  magnificationTimer = 0;
  if (!magnificationVisible) {
    magnificationVisible = true;
    queueSideRegions();
  }
  if (frame) return;
  frame = requestAnimationFrame(() => {
    frame = 0;
    for (const tile of tiles) {
      const proximity = Math.max(0, 1 - Math.abs(pointerAxis - tile.center) / 112);
      const influence = Math.round(proximity * proximity * 100) / 100;
      if (tile.influence !== influence) {
        tile.influence = influence;
        tile.el.style.setProperty('--influence', String(influence));
      }
    }
  });
}

function settle() {
  cancelAnimationFrame(frame);
  frame = 0;
  for (const tile of tiles) tile.el.style.removeProperty('--influence');
  tiles = [];
  if (magnificationVisible && !magnificationTimer && !closed) {
    // Keep room for the returning icons until their transform transition ends.
    magnificationTimer = window.setTimeout(() => {
      magnificationTimer = 0;
      magnificationVisible = false;
      queueSideRegions();
    }, 170);
  }
}

function dismiss() {
  if (!visible.value || dismissing.value) return;
  dismissing.value = true;
  leaveRail();
  visible.value = false;
}

async function destroyPreview() {
  if (closed || !dismissing.value) return;
  try {
    await invoke('dock_close');
  } catch (cause) {
    if (closed) return;
    dismissing.value = false;
    visible.value = true;
    fail(cause);
  }
}

const resize = () => {
  if (viewport.value.width !== window.innerWidth || viewport.value.height !== window.innerHeight) {
    viewport.value = { width: window.innerWidth, height: window.innerHeight };
  }
  if (hovered) {
    // Opening the preview enlarges the backing window while the pointer can stay on the same icon.
    cancelAnimationFrame(frame);
    frame = 0;
    tileGeometryStale = true;
  } else settle();
  queuePreviews();
  regionKey = '';
  queueSideRegions();
};
const visibilityChanged = () => {
  documentVisible.value = !document.hidden;
  if (document.hidden) closePanelFromOutside();
  queuePreviews();
};
function closePanelFromOutside() {
  if (closed || dismissing.value || openingFlyout.value) return;
  if (switching.value) outsideCloseRequested = true;
  else if (surface.value) void changeSurface(null);
}
function closeOnDockBackground(event: PointerEvent) {
  const target = event.target;
  if (!surface.value || !(target instanceof Element) || panelSurface.value?.contains(target)) return;
  // Rail buttons keep their own click or context-menu behavior.
  if (railSurface.value?.contains(target) && target.closest('button')) return;
  closePanelFromOutside();
}
const closePanelOnEscape = (event: KeyboardEvent) => {
  if (event.key === 'Escape' && surface.value) closePanelFromOutside();
};
function updateWindows() {
  windowRefreshPending = true;
  scheduleWindowRefresh();
}

function scrollVolume(event: WheelEvent) {
  if (!dockVisible.value || event.ctrlKey || !event.deltaY) return;
  const units = event.deltaMode === 1 ? 3 : event.deltaMode === 2 ? 1 : 100;
  const movement = -event.deltaY / units;
  if (wheelRemainder * movement < 0) wheelRemainder = 0;
  wheelRemainder += movement;
  const steps = Math.trunc(wheelRemainder);
  if (!steps) return;
  wheelRemainder -= steps;
  volumeDelta = Math.max(-100, Math.min(100, volumeDelta + steps * 2));
  queueVolumeChange();
}

function queueVolumeChange() {
  if (closed || !dockVisible.value || !volumeDelta || volumeAdjusting || volumeBatchTimer !== undefined) return;
  volumeBatchTimer = window.setTimeout(async () => {
    volumeBatchTimer = undefined;
    if (!dockVisible.value || !volumeDelta) return;
    const delta = Math.max(-30, Math.min(30, volumeDelta));
    volumeDelta -= delta;
    volumeAdjusting = true;
    try {
      const next = await invoke<NonNullable<typeof wheelVolume.value>>('dock_audio_adjust', { delta });
      if (closed || !dockVisible.value) return;
      wheelVolume.value = next;
      volumeFeedbackVisible.value = true;
      presentVolumeFeedback(delta > 0);
      window.clearTimeout(volumeFeedbackTimer);
      volumeFeedbackTimer = window.setTimeout(hideVolumeFeedback, 2150);
    } catch (cause) {
      if (!closed && dockVisible.value) fail(cause);
      volumeDelta = 0;
    } finally {
      volumeAdjusting = false;
      queueVolumeChange();
    }
  }, 24);
}

function updateVolumeFeedback(feedback: { x: number; y: number; volume: number; muted: boolean; increasing: boolean; theme: string } | null) {
  const revision = ++volumeFeedbackRevision;
  volumeFeedbackRequest = volumeFeedbackRequest.then(async () => {
    if (revision !== volumeFeedbackRevision || (feedback && !dockVisible.value)) return;
    await invoke('dock_volume_feedback', { feedback });
  }).catch(cause => {
    if (!closed && revision === volumeFeedbackRevision && feedback) fail(cause);
  });
}

function presentVolumeFeedback(increasing: boolean) {
  const speaker = soundTrigger.value?.getBoundingClientRect();
  const railBounds = railSurface.value?.getBoundingClientRect();
  const volume = wheelVolume.value;
  if (!speaker || !railBounds || !volume) return;
  const panel = surface.value ? panelSurface.value?.getBoundingClientRect() : undefined;
  const x = edge.value === 'bottom' ? (speaker.left + speaker.right) / 2
    : edge.value === 'left' ? Math.max(railBounds.right, panel?.right ?? 0)
      : Math.min(railBounds.left, panel?.left ?? railBounds.left);
  const y = edge.value === 'bottom' ? Math.min(railBounds.top, panel?.top ?? railBounds.top)
    : (speaker.top + speaker.bottom) / 2;
  const ratio = window.devicePixelRatio;
  updateVolumeFeedback({
    x: Math.round(x * ratio), y: Math.round(y * ratio),
    volume: volume.volume, muted: volume.muted, increasing, theme: preferences.value.theme,
  });
}

function hideVolumeFeedback() {
  if (!volumeFeedbackVisible.value) return;
  volumeFeedbackVisible.value = false;
  updateVolumeFeedback(null);
}

function clearVolumeFeedback() {
  window.clearTimeout(volumeBatchTimer);
  window.clearTimeout(volumeFeedbackTimer);
  volumeBatchTimer = undefined;
  wheelRemainder = 0;
  volumeDelta = 0;
  hideVolumeFeedback();
}

function scheduleWindowRefresh() {
  if (closed || !dockVisible.value || !windowRefreshPending || windowRefreshReading || windowRefreshTimer !== undefined) return;
  // Let the native focus change settle before enumerating windows.
  windowRefreshTimer = window.setTimeout(() => {
    windowRefreshTimer = undefined;
    void flushWindows();
  }, 65);
}

async function flushWindows() {
  if (closed || !dockVisible.value || !windowRefreshPending || windowRefreshReading) return;
  windowRefreshPending = false;
  windowRefreshReading = true;
  try {
    await refreshWindows();
  } catch (cause) {
    if (!closed) fail(cause);
  } finally {
    windowRefreshReading = false;
    scheduleWindowRefresh();
  }
}
function enterRail() {
  hovered = true;
  railLock.value = { groups: recent.value, overflow: extraGroups.value };
}
function leaveRail() {
  hovered = false;
  railLock.value = null;
  settle();
  railForeground.value = activeWindow.value;
}

onMounted(async () => {
  window.addEventListener('dragenter', enterFileDrag);
  window.addEventListener('dragover', overFileDrag);
  window.addEventListener('dragleave', leaveFileDrag);
  window.addEventListener('drop', postDroppedFile);
  window.addEventListener('resize', resize);
  scaleQuery = matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
  scaleQuery.addEventListener('change', scaleChanged);
  window.addEventListener('keydown', closePanelOnEscape);
  window.addEventListener('storage', onStorage);
  document.addEventListener('visibilitychange', visibilityChanged);
  try {
    const stop = await listen<string | null>('dock-windows-changed', ({ payload }) => {
      foregroundRevision++;
      activeWindow.value = payload;
      if (!hovered) railForeground.value = payload;
      updateWindows();
    });
    if (closed) { stop(); return; }
    unlisten = stop;
    const stopControls = await listen('dock-open-controls', () => {
      controlsRequested = true;
      showRequestedControls();
    });
    if (closed) { stopControls(); return; }
    unlistenControls = stopControls;
    const stopList = await listen('dock-list-changed', updateWindows);
    if (closed) { stopList(); return; }
    unlistenList = stopList;
    // "Hey Buzu, switch the taskbar to focus": native validated the mode name.
    const stopMode = await listen<string>('dock-select-mode', ({ payload }) => {
      if (Object.hasOwn(dockModes, payload)) selectMode(payload as DockMode);
    });
    if (closed) { stopMode(); return; }
    unlistenMode = stopMode;
    const stopReplacement = await listen<boolean>('dock-replacement-changed', ({ payload }) => {
      replacing.value = payload;
    });
    if (closed) { stopReplacement(); return; }
    unlistenReplacement = stopReplacement;
    const stopPresentation = await getCurrentWebviewWindow().listen<{
      scale: number; floatOverWindows: boolean; edge: TaskbarEdge; genieMinimize: boolean;
      smartHide: boolean; smartConcealed: boolean; smartAnimated: boolean;
    }>('dock-presentation-changed', ({ payload }) => {
      if (scale.value !== payload.scale || edge.value !== payload.edge) {
        scale.value = payload.scale;
        edge.value = payload.edge;
        settle();
        queuePreviews();
      }
      floatOverWindows.value = payload.floatOverWindows;
      genieMinimize.value = payload.genieMinimize;
      smartHide.value = payload.smartHide;
      smartConcealed.value = payload.smartConcealed;
      smartAnimated.value = payload.smartAnimated;
      if (payload.smartConcealed) {
        pointerInDock.value = false;
        closePanelFromOutside();
        settle();
      }
    });
    if (closed) { stopPresentation(); return; }
    unlistenPresentation = stopPresentation;
    const stopFileDrag = await getCurrentWebviewWindow().listen<FileDrag>('dock-file-drag', ({ payload }) => { void handleFileDrag(payload); });
    if (closed) { stopFileDrag(); return; }
    unlistenFileDrag = stopFileDrag;
    const stopOutsidePointer = await getCurrentWebviewWindow().listen('dock-outside-pointer', closePanelFromOutside);
    if (closed) { stopOutsidePointer(); return; }
    unlistenOutsidePointer = stopOutsidePointer;
    const stopActivity = await listen('activity-suggestion-changed', updateActivityAdvice);
    if (closed) { stopActivity(); return; }
    unlistenActivity = stopActivity;
    const stopWake = await getCurrentWebviewWindow().listen('dock-wake-heard', flashWakeHeard);
    if (closed) { stopWake(); return; }
    unlistenWake = stopWake;
    void updateActivityAdvice();
    replacing.value = await invoke<boolean>('desktop_taskbar_replacement');
    await Promise.all([refreshWindows(), preferences.value.pins.length || activeWindowsPins.value ? loadCatalog() : Promise.resolve()]);
  } catch (cause) { fail(cause); }
  if (closed) return;
  try {
    const requested = await invoke<boolean>('dock_reveal', { railApps: legacyRailCount.value });
    if (closed) return;
    visible.value = true;
    controlsRequested ||= requested;
    showRequestedControls();
    // A brand-new taskbar asks once how to start; saved taskbars are never asked.
    if (preferences.value.setupChoice === null && !surface.value) void changeSurface('setup', false);
    void loadCatalog().catch(() => {});
  } catch (cause) { fail(cause); }
});
onBeforeUnmount(() => {
  endPeek();
  closed = true;
  unlistenWake?.();
  window.clearTimeout(wakeFlashTimer);
  endFileDrag();
  window.removeEventListener('dragenter', enterFileDrag);
  window.removeEventListener('dragover', overFileDrag);
  window.removeEventListener('dragleave', leaveFileDrag);
  window.removeEventListener('drop', postDroppedFile);
  if (nativePreviews) void invoke('dock_thumbnails', { items: [] }).catch(() => {});
  cancelHoverPreview();
  enterDock();
  cancelAnimationFrame(previewFrame);
  cancelAnimationFrame(regionFrame);
  regionObserver.disconnect();
  panelExited();
  settle();
  window.clearTimeout(magnificationTimer);
  window.clearTimeout(clockTimer);
  window.clearTimeout(systemTimer);
  window.clearTimeout(windowRefreshTimer);
  clearVolumeFeedback();
  document.removeEventListener('visibilitychange', visibilityChanged);
  window.removeEventListener('resize', resize);
  scaleQuery?.removeEventListener('change', scaleChanged);
  scaleQuery = null;
  window.removeEventListener('keydown', closePanelOnEscape);
  window.removeEventListener('storage', onStorage);
  iconObserver.disconnect();
  pendingIcons.clear();
  unlisten?.();
  unlistenControls?.();
  unlistenList?.();
  unlistenMode?.();
  unlistenReplacement?.();
  unlistenPresentation?.();
  unlistenFileDrag?.();
  unlistenOutsidePointer?.();
  unlistenActivity?.();
});
</script>

<template>
  <Transition name="dock-reveal" @after-enter="queueSideRegions" @after-leave="destroyPreview">
    <main v-show="visible" class="dock-layout" :style="{ '--dock-scale': scale / 100 }" :data-theme="preferences.theme" :data-edge="edge" :inert="dismissing || smartConcealed"
      :data-wide-rail="Boolean(activeWindowsPins) || undefined"
      :data-smart-concealed="smartConcealed || undefined" :data-smart-animated="smartAnimated || undefined"
      :data-grouping="Boolean(draggingPin) || undefined"
      @pointerenter="enterDock" @pointerleave="leaveDock" @pointermove="movePinDrag" @pointerup="endPinDrag"
      @pointerdown.capture="closeOnDockBackground"
      @pointercancel="endPinDrag" @lostpointercapture="endPinDrag" @click.capture="interceptPinClick"
      @keydown.esc.stop="surface ? changeSurface(null) : dismiss()">
      <Transition name="dock-sheet" @after-enter="panelReady = true" @before-leave="disablePanelInput" @after-leave="panelExited">
        <section v-if="surface" ref="panelSurface" class="dock-panel"
          :class="{ 'window-picker': surface === 'group', 'dock-app-menu': surface === 'group' && groupOptions, 'folder-panel': surface === 'folder',
            'system-panel': anchoredPanel, 'sound-panel': surface === 'sound', 'tray-panel': surface === 'tray', 'mode-panel': surface === 'modes', 'setup-panel': surface === 'setup',
            'dock-tools-panel': surface === 'tools', 'dock-quick-panel': surface === 'settings', 'dock-divider-panel': surface === 'divider' }"
          :aria-label="panelTitle" :tabindex="anchoredPanel || surface === 'tools' ? -1 : undefined"
>
          <header class="dock-panel-heading">
            <button v-if="surface === 'group' && currentGroup?.app" class="panel-pin" type="button"
              :aria-label="`Pin ${currentGroup.name}`" :aria-pressed="currentGroup.pinned"
              :title="currentGroup.pinned ? `Unpin ${currentGroup.name}` : `Pin ${currentGroup.name}`" @click="togglePin(currentGroup.app)">
              <DockPinIcon />
            </button>
            <h1 class="truncate" dir="auto">{{ panelTitle }}</h1>
            <DockReorderButtons v-if="surface === 'group' && currentGroup?.app && currentGroup.pinned" :name="currentGroup.name"
              :index="preferences.pins.indexOf(currentGroup.key)" :count="preferences.pins.length" :vertical="edge !== 'bottom'"
              @move="movePin(currentGroup.key, $event)" />
            <template v-if="dividerAnchor">
              <button v-for="side in dividerSides" :key="side" class="app-option dock-divider-action" type="button"
                :aria-label="`Add divider ${side}`" :title="`Add divider ${side}`"
                :disabled="dividerSlots.has(dividerPosition(railKeys, { anchor: dividerAnchor, side }))" @click="addDivider(side)">
                <svg viewBox="0 0 20 20" aria-hidden="true">
                  <path :d="side === 'before' ? 'M5 4v12m4-6h7m-3.5-3.5v7' : 'M15 4v12m-4-6H4m3.5-3.5v7'"/>
                </svg>
              </button>
            </template>
            <template v-if="surface === 'divider'">
              <DockReorderButtons name="divider" :index="currentDividerSlot" :count="railKeys.length + 1" :vertical="edge !== 'bottom'" @move="moveDivider"/>
              <button class="app-option dock-divider-action" type="button" aria-label="Remove divider" title="Remove divider" @click="removeDivider">
                <svg viewBox="0 0 20 20" aria-hidden="true"><path d="M4.5 6h11M8 6V4h4v2m1.9 0-.6 10H6.7L6.1 6M9 9v4m2-4v4"/></svg>
              </button>
            </template>
            <DockCloseButton v-if="surface === 'group' && currentGroup?.windows.length" all
              :label="currentGroup.windows.length === 1 ? `Close ${currentGroup.name}` : `Close all ${currentGroup.name} windows`"
              :busy="closingWindows" @close="closeWindows(currentGroup.windows)" />
            <button class="panel-close" type="button" aria-label="Close panel" title="Close panel" @click="changeSurface(null)">
              <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="m6 6 8 8m0-8-8 8"/></svg>
            </button>
          </header>
          <template v-if="surface === 'divider'"></template>
          <DockSoundPanel v-else-if="surface === 'sound'" :wheel-volume="wheelVolume" @windows-picker="openSystemFlyout('soundOutput')"
            @sound-settings="openSystemFlyout('soundSettings')" />
          <DockWifiPanel v-else-if="surface === 'wifi'" @windows="openSystemFlyout('quickSettings')"
            @location="openSystemFlyout('locationSettings')" />
          <DockTrayPanel v-else-if="surface === 'tray'" @opened="changeSurface(null)" />
          <DockSetupPanel v-else-if="surface === 'setup'" :busy="setupBusy" :notice="setupNotice"
            :again="preferences.setupChoice !== null" @choose="chooseSetup" @later="changeSurface(null)" />
          <DockModesPanel v-else-if="surface === 'modes'" :active="mode" :active-set="activeSet?.id ?? null"
            :sets="preferences.modes.sets" :apps="modeCatalog" :allowed="modeAllowed"
            :minutes-left="focusMinutesLeft" :has-custom-apps="modeSelection !== undefined" :loading="loading"
            :activity-suggestion="activitySuggestion" :automatic-mode="preferences.modes.activity?.automaticMode"
            :scheduled-block="scheduledBlock"
            @select="selectMode" @toggle-app="toggleModeApp" @reset="resetModeApps" @timer="toggleFocusTimer" @all-apps="openAllApps"
            @activity="openActivity" @undo-automatic="selectMode('everyday')"
            :importing-windows-pins="importingWindowsPins" :windows-pins-notice="windowsPinsNotice"
            @select-set="selectWorkingSet" @save-set="saveWorkingSet" @remove-set="removeWorkingSet" @import-windows-pins="importWindowsPins" @setup-everyday="openSetup" />
          <div v-else-if="surface === 'tools'" class="dock-tool-list">
            <button type="button" class="dock-tool dock-mode-trigger" :title="modeLabel" @click="toggle('modes')">
              <DockModeIcon :mode="activeSet ? 'set' : mode" />
              <span>Taskbar modes</span><small class="truncate">{{ activeSet?.name ?? dockModes[mode].label }}</small>
            </button>
            <button v-if="showSuggestionTool" type="button" class="dock-tool suggestion-trigger" @click="toggleSuggestions">
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m12 3 2.4 6.6L21 12l-6.6 2.4L12 21l-2.4-6.6L3 12l6.6-2.4L12 3Z"/></svg>
              <span>Suggestions</span><small v-if="contextSuggestions.length">{{ contextSuggestions.length }}</small>
            </button>
            <button v-if="contextKind" type="button" class="dock-tool dock-context-control" :aria-disabled="contextDisabled"
              @focus="contextFocused = ($event.target as HTMLElement).matches(':focus-visible')"
              @blur="contextFocused = false" @click="runContextControl">
              <svg v-if="contextKind === 'focus'" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M12 19a7 7 0 1 0-7-7m7-7V3m-2 0h4M5 8 3.5 6.5"/>
                <rect x="4" y="13" width="6" height="6" rx="1"/>
              </svg>
              <svg v-else viewBox="0 0 24 24" aria-hidden="true">
                <path v-if="mediaAction?.playing" d="M9 5v14m6-14v14"/><path v-else d="m9 5 10 7-10 7z"/>
              </svg>
              <span class="truncate" :title="contextLabel">{{ contextLabel }}</span>
            </button>
            <p v-if="contextError" class="status" role="status">{{ contextError }}</p>
            <button type="button" class="dock-tool" @click="toggle('windows')">
              <svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3.5" y="7" width="13.5" height="12.5" rx="2"/><path d="M7 4.5h11.5a2 2 0 0 1 2 2V15"/></svg>
              <span>Open windows</span>
            </button>
            <button v-if="activeWindowsPins" type="button" class="dock-tool" @click="showLegacyApps">
              <DockModeIcon mode="set" />
              <span>{{ activeWindowsPins.name }} apps</span><small>{{ activeWindowsPins.apps.length }}</small>
            </button>
            <button type="button" class="dock-tool" @click="toggle('settings')">
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 6h16M4 12h16M4 18h16"/><circle cx="9" cy="6" r="2"/><circle cx="15" cy="12" r="2"/><circle cx="10" cy="18" r="2"/></svg>
              <span>Taskbar settings</span>
            </button>
          </div>
          <DockQuickSettings v-else-if="surface === 'settings'" :theme="preferences.theme" :scale="scale" :edge="edge"
            :behavior="windowBehavior" :genie-minimize="genieMinimize" :keep-open-apps="preferences.keepOpenAppsInModes"
            :magnify-icons="preferences.magnifyIcons" :replacing="replacing" :saving="quickSaving"
            @change="saveQuickPreference" @theme="saveDockPreferences({ theme: $event })"
            @keep-open-apps="saveDockPreferences({ keepOpenAppsInModes: $event })" @magnify-icons="saveDockPreferences({ magnifyIcons: $event })"
            @settings="openTaskbarSettings" @restore="restoreWindowsTaskbar" />
          <template v-else-if="surface === 'folder'">
            <template v-if="currentFolder">
              <div class="folder-apps" role="group" :aria-label="`Apps in ${currentFolder.name}`">
                <div v-for="member in currentFolder.members" :key="member.key" class="folder-member">
                  <button v-icon="groupIcon(member)" type="button" class="folder-app"
                    :aria-current="groupActive(member) || undefined" :title="groupLabel(member)"
                    :data-file-target="member.app?.id" :data-file-compatible="acceptsFile(member.app)"
                    @pointerdown="startPinDrag($event, member)"
                    @click="selectGroup(member, $event)" @contextmenu.prevent="openTileOptions(member)">
                    <span class="folder-member-icon"><DockAppIcon :source="groupIconSource(member)" /></span>
                    <span class="truncate" dir="auto">{{ member.name }}</span>
                    <span v-if="member.windows.length" class="running-dot" aria-hidden="true"></span>
                  </button>
                  <button type="button" class="folder-detach" :aria-label="`Remove ${member.name} from group`"
                    title="Remove from group" @click="detachFolderMember(member.key)">−</button>
                </div>
              </div>
              <form v-if="renamingFolder" class="folder-controls" @submit.prevent="saveFolderName">
                <input ref="folderNameInput" v-model="folderName" class="search" aria-label="Group name" :maxlength="dockFolderNameLimit" required>
                <button class="action" type="submit" :disabled="!folderName.trim()">Save</button>
                <button class="action" type="button" @click="renamingFolder = false">Cancel</button>
              </form>
              <div v-else class="folder-controls">
                <button class="action" type="button" @click="beginFolderRename">Rename group</button>
                <button class="action" type="button" @click="detachFolderMember()">Ungroup</button>
              </div>
            </template>
          </template>
          <template v-else-if="surface === 'group'">
            <div v-if="groupOptions" class="dock-app-menu-content">
              <DockRecentFiles v-if="recentTarget" :key="`${recentTarget.kind}:${recentTarget.id}`" :target="recentTarget" @opened="changeSurface(null)"/>
              <section v-if="currentGroup?.windows.length" class="dock-app-menu-windows" aria-label="Open windows">
                <h2 class="dock-panel-caption">Open windows</h2>
                <div v-for="row in currentGroup.windows" :key="row.id" class="dock-window-row">
                  <button class="result" type="button" :aria-current="row.id === activeWindow || undefined"
                    :title="row.title" @click="focusWindow(row, true)">
                    <svg viewBox="0 0 20 20" class="dock-app-row-icon" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><rect x="3" y="4" width="14" height="12" rx="2.5"/><path d="M3 8h14"/></svg>
                    <span class="truncate" dir="auto">{{ row.title }}</span>
                  </button>
                  <DockCloseButton :label="`Close window: ${row.title}`" :busy="closingWindows" @close="closeWindows([row])" />
                </div>
              </section>
            </div>
            <div v-else-if="previewRows.length" ref="previewDeck" class="window-cards" aria-label="App windows">
              <div v-for="row in previewRows" :key="row.id" class="dock-window-preview">
                <button type="button" class="window-card" v-icon="{ kind: 'window', id: row.id }" :data-window-id="row.id"
                  :aria-current="row.id === activeWindow || undefined" :title="row.title" @click="focusWindow(row, true)"
                  @pointerenter="offerPeek($event, row)" @pointerleave="leavePeekCard">
                  <span class="window-card-preview" :data-preview-id="row.id" aria-hidden="true">
                    <DockAppIcon :source="icons.get(`window:${row.id}`)" />
                  </span>
                  <span class="window-card-title truncate">{{ row.title }}</span>
                </button>
                <DockCloseButton :label="`Close window: ${row.title}`" :busy="closingWindows" @close="closeWindows([row])" />
              </div>
            </div>
            <p v-else class="status">No open windows.</p>
            <div v-if="!groupOptions && previewPageCount > 1" class="window-page" aria-label="Window preview pages">
              <button type="button" class="action" aria-label="Previous windows" :disabled="previewPage === 0" @click="previewPage--">‹</button>
              <span>{{ previewPage + 1 }} / {{ previewPageCount }}</span>
              <button type="button" class="action" aria-label="Next windows" :disabled="previewPage + 1 === previewPageCount" @click="previewPage++">›</button>
            </div>
            <footer v-if="currentGroup?.app && (!currentGroup.windows.length || (currentGroup.pinned && groupTargets.length))" class="dock-app-actions">
              <div v-if="!currentGroup.windows.length" class="group-tools">
                <button class="action" type="button" @click="launchApp(currentGroup.app)">Open app</button>
              </div>
              <form v-if="currentGroup.pinned && groupTargets.length" class="folder-controls" @submit.prevent="groupPin(selectedGroup, groupTarget)">
                <select v-model="groupTarget" class="search" aria-label="Group with">
                  <option value="" disabled>Group with…</option>
                  <option v-for="target in groupTargets" :key="target.key" :value="target.key">{{ target.name }}</option>
                </select>
                <button class="action" type="submit" :disabled="!groupTarget">Group</button>
              </form>
            </footer>
          </template>
          <template v-else-if="surface === 'suggestions'">
            <div v-if="pinnedSites.length" class="suggestion-list" aria-label="Pinned shortcuts">
              <div v-for="item in pinnedSites" :key="item.key" class="suggestion-row">
                <button type="button" class="result" @click="openSuggestion(item)">
                  <span class="result-icon suggestion-link" aria-hidden="true"><svg viewBox="0 0 24 24"><path d="M8 16 16 8m-7 0h7v7"/></svg></span>
                  <span class="truncate">{{ item.label }}</span>
                </button>
                <button type="button" class="app-option" :aria-label="`Unpin ${item.label}`" title="Unpin" :aria-pressed="true" @click="toggleSitePin(item.site)"><DockPinIcon /></button>
              </div>
            </div>
            <template v-if="contextSuggestions.length && suggestionContext">
              <p class="suggestion-context">{{ activeSet ? `${activeSet.name} suggestions` : mode === 'study'
                ? 'Study mode suggestions' : `${workContexts[suggestionContext.work]} · Based on ${contextSource || 'the active app'}` }}</p>
              <div class="suggestion-list" aria-label="Suggested apps and links">
                <div v-for="item in contextSuggestions" :key="item.key" class="suggestion-row" :data-suggestion="item.key">
                  <button v-icon="'app' in item ? catalogIcon(item.app) : null" type="button" class="result" @click="openSuggestion(item)">
                    <span v-if="'app' in item" class="result-icon"><DockAppIcon :source="icons.get(iconKey(catalogIcon(item.app)))" /></span>
                    <span v-else class="result-icon suggestion-link" aria-hidden="true"><svg viewBox="0 0 24 24"><path d="M8 16 16 8m-7 0h7v7"/></svg></span>
                    <span class="truncate">{{ item.label }}</span>
                  </button>
                  <button v-if="'app' in item" type="button" class="app-option" :aria-label="`Pin ${item.label}`" title="Pin" @click="togglePin(item.app)"><DockPinIcon /></button>
                  <button v-else type="button" class="app-option" :aria-label="`Pin ${item.label}`" title="Pin" @click="toggleSitePin(item.site)"><DockPinIcon /></button>
                  <button class="app-option suggestion-dismiss" type="button" :aria-label="`Hide ${item.label}`" title="Hide suggestion" @click="hideSuggestion(item)">
                    <svg viewBox="0 0 20 20" aria-hidden="true"><path d="m6 6 8 8m0-8-8 8"/></svg>
                  </button>
                </div>
              </div>
            </template>
            <p v-else-if="preferences.suggestions.enabled" class="status">{{ activeSet ? 'No additional suggestions for this set.'
              : mode === 'study' ? 'No additional study apps to suggest.' : 'No suggestions for the active app.' }}</p>
            <details class="suggestion-settings">
              <summary>Suggestion settings</summary>
              <label v-for="context in suggestionContexts" :key="context" class="option">
                <span>{{ workContexts[context] }}</span>
                <input type="checkbox" :checked="!preferences.suggestions.disabled.includes(context)" @change="toggleSuggestionContext(context)">
              </label>
              <label v-if="mappedApp" class="option">
                <span class="truncate">Category for {{ mappedApp.name }}</span>
                <select :value="preferences.suggestions.mappings[mappedApp.key] ?? ''" @change="assignAppContext">
                  <option value="">Automatic</option>
                  <option v-for="context in suggestionContexts" :key="context" :value="context">{{ workContexts[context] }}</option>
                </select>
              </label>
              <button v-if="preferences.suggestions.hidden.length" class="action" type="button" @click="saveSuggestions({ hidden: [] })">Show hidden suggestions</button>
            </details>
          </template>
          <template v-else-if="surface !== 'file-error' && surface !== 'system-error'">
            <div class="dock-search-row">
              <input ref="search" v-model="filter" class="search" type="search" :aria-label="surface === 'apps' ? 'Find an app' : 'Find a window'" :placeholder="surface === 'apps' ? 'Find an app' : 'Find a window'">
              <button v-if="surface === 'apps' && !showWindowsPinsOnly" class="action" type="button" :aria-pressed="showPinsOnly" @click="showPinsOnly=!showPinsOnly">Pinned</button>
            </div>
            <p v-if="loading" class="status" role="status">Reading Windows…</p>
            <div v-else class="result-list">
              <template v-if="surface === 'apps'">
                <button v-for="folder in showWindowsPinsOnly ? [] : foundFolders" :key="folder.key" type="button" class="result" @click="openFolder(folder)">
                  <span class="result-icon folder-outline" aria-hidden="true">
                    <svg viewBox="0 0 24 24"><path d="M3 8V6.8A1.8 1.8 0 0 1 4.8 5H10l2 2h7.2A1.8 1.8 0 0 1 21 8.8v9.4a1.8 1.8 0 0 1-1.8 1.8H4.8A1.8 1.8 0 0 1 3 18.2Z"/><path d="M3 10h18"/></svg>
                  </span>
                  <span class="truncate" dir="auto">{{ folder.name }}<small>{{ folder.members.length }} apps</small></span>
                </button>
                <div v-for="app in foundApps" :key="app.id" class="app-result">
                  <button v-icon="catalogIcon(app)" type="button" class="result" @click="openCatalogApp(app)">
                    <span class="result-icon"><DockAppIcon :source="icons.get(iconKey(catalogIcon(app)))" /></span><span class="truncate">{{ app.name }}</span>
                  </button>
                  <template v-if="showPinsOnly">
                    <button class="app-option app-pin" type="button" :aria-label="`Group options for ${app.name}`"
                      title="Group options" @click="openAppOptions(app)">
                      <svg viewBox="0 0 20 20" aria-hidden="true"><path d="M3 8V5a1 1 0 0 1 1-1h4l2 2h6a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V8h14"/></svg>
                    </button>
                    <DockReorderButtons :name="app.name" :index="preferences.pins.indexOf(app.key)" :count="preferences.pins.length"
                      :vertical="edge !== 'bottom'" @move="movePin(app.key, $event)" />
                  </template>
                  <button class="app-option app-pin" type="button" :aria-pressed="preferences.pins.includes(app.key)"
                    :aria-label="`${preferences.pins.includes(app.key) ? 'Unpin' : 'Pin'} ${app.name}`" :title="preferences.pins.includes(app.key) ? 'Unpin' : 'Pin'" @click="togglePin(app)">
                    <DockPinIcon />
                  </button>
                </div>
                <p v-if="!foundApps.length && !foundFolders.length" class="status">No matching apps.</p>
              </template>
              <template v-else>
                <div v-for="row in foundWindows" :key="row.id" class="dock-window-row">
                  <button v-icon="{ kind: 'window', id: row.id }" type="button" class="result"
                    :aria-current="row.id === activeWindow || undefined" @click="focusWindow(row)">
                    <span class="result-icon"><DockAppIcon :source="icons.get(`window:${row.id}`)" /></span><span class="truncate">{{ row.title }}<small>{{ row.app }}</small></span>
                  </button>
                  <DockCloseButton :label="`Close window: ${row.title}`" :busy="closingWindows" @close="closeWindows([row])" />
                </div>
                <p v-if="!foundWindows.length" class="status">No matching windows.</p>
              </template>
            </div>
          </template>
          <p v-if="error" class="error" role="alert">{{ error }}</p>
        </section>
      </Transition>
      <nav ref="railSurface" class="dock-rail" aria-label="Buzu taskbar preview">
        <button type="button" class="utility launcher" title="Installed apps" aria-label="Installed apps" :aria-expanded="surface === 'apps'" :data-heard="wakeHeard || undefined" @click="toggle('apps')"
          @contextmenu.prevent="openSystemFlyout('powerUser')">
          <span class="launcher-mark">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M10.7 2.6a1.8 1.8 0 0 1 2.6 0l2.1 3.9a4.5 4.5 0 0 0 2.1 2.1l3.9 2.1a1.8 1.8 0 0 1 0 2.6l-3.9 2.1a4.5 4.5 0 0 0-2.1 2.1l-2.1 3.9a1.8 1.8 0 0 1-2.6 0l-2.1-3.9a4.5 4.5 0 0 0-2.1-2.1l-3.9-2.1a1.8 1.8 0 0 1 0-2.6l3.9-2.1a4.5 4.5 0 0 0 2.1-2.1Z"/></svg>
          </span>
        </button>
        <div ref="rail" class="windows" @pointerenter="enterRail" @pointermove="magnify" @pointerleave="leaveRail">
          <button v-if="legacyPaged" type="button" class="utility dock-page dock-page-back" aria-label="Previous apps"
            title="Previous apps" :disabled="legacyPage === 0" @click="pageLegacyApps(-1)">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m14 7-5 5 5 5"/></svg>
          </button>
          <template v-for="{ key, group, divider } in railEntries" :key="key">
          <button v-if="divider" type="button" class="dock-divider" aria-label="Edit divider" title="Edit divider"
            :aria-expanded="surface === 'divider' && selectedDivider === divider.id"
            @click="openDivider(divider)" @contextmenu.prevent="openDivider(divider)"></button>
          <button v-else-if="group" v-icon="groupIcon(group)" type="button" class="window-tile"
            :title="groupLabel(group)" :aria-label="groupLabel(group)" :aria-current="groupActive(group) || undefined"
            :aria-expanded="isFolder(group) ? surface === 'folder' && selectedFolder === group.key
              : group.windows.length > 1 ? surface === 'group' && selectedGroup === group.key : undefined"
            :data-running="group.windows.length > 0" :disabled="!isFolder(group) && !group.app && !group.windows.length"
            :data-folder="isFolder(group) || undefined" :data-drop-target="dropTarget === group.key || undefined"
            :data-app-key="group.key" :data-pin-target="group.pinned ? group.key : undefined"
            :data-file-target="fileDropApp(group)?.id"
            :data-file-compatible="acceptsFile(fileDropApp(group))"
            @pointerenter="offerHoverPreview($event, group)" @pointerleave="cancelHoverPreview"
            @pointerdown="startPinDrag($event, group)"
            @click="selectTile(group, $event)" @contextmenu.prevent="openTileOptions(group)">
            <span v-if="isFolder(group)" class="tile-graphic folder-art" :data-count="Math.min(group.members.length, 4)" aria-hidden="true">
              <span v-for="member in group.members.slice(0, 4)" :key="member.key" v-icon="groupIcon(member)">
                <DockAppIcon :source="groupIconSource(member)" />
              </span>
            </span>
            <span v-else class="tile-graphic"><DockAppIcon :source="groupIconSource(group)" /></span>
            <span v-if="group.windows.length" class="running-dot" :class="{multiple:group.windows.length>1}" aria-hidden="true"></span>
          </button>
          </template>
          <button v-if="legacyPaged" type="button" class="utility dock-page dock-page-next" aria-label="Next apps"
            title="Next apps" :disabled="legacyPage >= legacyLastPage" @click="pageLegacyApps(1)">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m10 7 5 5-5 5"/></svg>
          </button>
          <button v-if="extraGroups" type="button" class="utility overflow-apps" :title="overflowLabel" :aria-label="overflowLabel" @click="showOverflow">···</button>
          <button v-if="!recent.length" type="button" class="empty" @click="toggle('windows')">Open windows</button>
        </div>
        <button type="button" class="utility dock-tools-trigger" aria-label="Dock tools"
          :aria-expanded="surface === 'tools'" :title="modeLabel" :data-mode="activeSet ? 'set' : mode"
          :data-ready="(showSuggestionTool && contextSuggestions.length > 0) || Boolean(contextKind)" @click="toggle('tools')">
          <DockModeIcon :mode="activeSet ? 'set' : mode" />
        </button>
        <div class="dock-system" role="group" aria-label="Windows system controls">
          <div class="dock-indicators">
            <button type="button" class="system-control dock-clipboard" aria-label="Clipboard history"
              title="Clipboard history" @click="openClipboard">
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 3h6v3H9zM9 4.5H6.5A1.5 1.5 0 0 0 5 6v13.5A1.5 1.5 0 0 0 6.5 21h11a1.5 1.5 0 0 0 1.5-1.5V6a1.5 1.5 0 0 0-1.5-1.5H15M8.5 11h7m-7 4h5"/></svg>
            </button>
            <button ref="trayTrigger" type="button" class="system-control" aria-label="System tray"
              :aria-expanded="surface === 'tray'" title="System tray" @click="toggle('tray')">
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m6 15 6-6 6 6"/></svg>
            </button>
            <button ref="wifiTrigger" type="button" class="system-control" aria-label="Wi-Fi controls"
              :aria-expanded="surface === 'wifi'" :title="networkLabel" @click="toggle('wifi')">
              <svg v-if="system?.network==='wifi'" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 9a14 14 0 0 1 18 0M6 12a9 9 0 0 1 12 0m-9 3a4 4 0 0 1 6 0m-3 3h.01"/></svg>
              <svg v-else-if="system?.network==='ethernet'" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 5h18v12H3zM8 21h8m-4-4v4M7 13h.01m3 0h.01"/></svg>
              <svg v-else viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8"/><path d="M5 12h14m-7-8a12 12 0 0 1 0 16m0-16a12 12 0 0 0 0 16"/></svg>
            </button>
            <button ref="soundTrigger" type="button" class="system-control dock-volume-trigger" aria-label="Sound controls"
              :aria-expanded="surface === 'sound'" :data-adjusting="volumeFeedbackVisible || undefined"
              title="Volume and output devices · Scroll to adjust" @click="toggle('sound')" @wheel.prevent="scrollVolume">
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M3.5 9h4l5-4v14l-5-4h-4z" />
                <path v-if="volumeFeedbackVisible && (wheelVolume?.muted || wheelVolume?.volume === 0)" d="m16 9 5 6m0-6-5 6" />
                <path v-else class="dock-volume-waves" d="M16 9a4 4 0 0 1 0 6m2.8-8.8a8 8 0 0 1 0 11.6"/>
              </svg>
            </button>
            <span class="dock-visually-hidden" role="status">{{ volumeFeedbackVisible && wheelVolume ? `Volume ${wheelVolume.volume}%${wheelVolume.muted ? ', muted' : ''}` : '' }}</span>
            <button v-if="system?.batteryPercent != null" type="button" class="system-control system-battery"
              :aria-label="'Open Windows quick settings · ' + batteryLabel" :title="batteryLabel"
              @click="openSystemFlyout('quickSettings')">
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <rect x="2.5" y="7" width="17" height="10" rx="2"/><path d="M22 10v4"/>
                <rect x="5" y="9.5" :width="12*system.batteryPercent/100" height="5" rx=".8" fill="currentColor" stroke="none"/>
              </svg>
            </button>
          </div>
          <button type="button" class="system-control system-clock" aria-label="Open Windows calendar"
            :title="`${clockDisplay.full} · ${dateFormat.format(clock)}`"
            :aria-description="`${clockDisplay.full}, ${dateFormat.format(clock)}`" @click="openSystemFlyout('calendar')">
            <time :datetime="clock.toISOString()" :data-period-first="clockDisplay.periodFirst || undefined">
              <span>{{ clockDisplay.digits }}</span>
              <small v-if="clockDisplay.period">{{ clockDisplay.period }}</small>
            </time>
            <span class="system-clock-date">{{ edge === 'bottom' ? dockDateFormat.format(clock) : shortDateFormat.format(clock) }}</span>
          </button>
        </div>
      </nav>
    </main>
  </Transition>
</template>
