<script setup lang="ts">
import type { DashboardSection } from './dashboardSections';

type Icon = DashboardSection | 'search' | 'chevron' | 'menu' | 'show' | 'check' | 'plus' | 'settings' | 'expand' | 'send' | 'rename' | 'delete' | 'scan';
defineProps<{ name: Icon }>();

const paths: Record<Icon, string> = {
  scan: 'M4 9V5h4m8 0h4v4m0 6v4h-4m-8 0H4v-4m3-3h10',
  chat: 'M20 11a8 8 0 0 1-8 8H8l-4 2V11a8 8 0 0 1 16 0Z',
  actions: 'M4 5h6v6H4zM14 13h6v6h-6zM7 11v5h7m-4-8h9m-3-3 3 3-3 3',
  'computer-tools': 'M3 4h18v13H3zM8 21h8m-4-4v4m-3-13-2 2 2 2m6-4 2 2-2 2',
  overview: 'm3 10 9-7 9 7M5 9v11h5v-6h4v6h5V9',
  studio: 'm8 4-5 4 3 4 2-1v9h8v-9l2 1 3-4-5-4a4 4 0 0 1-8 0Z',
  layout: 'M3 5h18v14H3zM3 9h18m-12 0v10',
  appearance: 'M12 3a9 9 0 1 0 0 18h1a2 2 0 0 0 1.5-3.3 1 1 0 0 1 .8-1.7H17a4 4 0 0 0 4-4c0-5-4-9-9-9Zm-5 9h.01M9 7h.01m5 0h.01M17 11h.01',
  taskbar: 'M5 8h14a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4a2 2 0 0 1 2-2Zm2 4h.01m5 0h.01m5 0h.01',
  activity: 'M3 19h18M6 15v-3m4 3V7m4 8v-5m4 5V4',
  profiles: 'M3 7h14v13H3zm4-4h14v13M3 11h14',
  about: 'M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm-7 8a7 7 0 0 1 14 0',
  behavior: 'M4 12a8 8 0 1 0 16 0 8 8 0 0 0-16 0Zm5 1a3 3 0 0 0 6 0M9 9h.01M15 9h.01',
  models: 'M6 6h12v12H6zM9 3v3m6-3v3M9 18v3m6-3v3M3 9h3m-3 6h3m12-6h3m-3 6h3m-11-5h4v4h-4z',
  assistant: 'M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0V5Zm-4 6a7 7 0 0 0 14 0M12 18v3M19 3l1.5-1.5M21 7h2M5 3 3.5 1.5M3 7H1',
  'speech-models': 'M3 10v4m4-7v10m5-14v18m5-14v10m4-7v4',
  voice: 'M12 4 7 8H3v8h4l5 4V4Zm4 4a5 5 0 0 1 0 8m3-11a9 9 0 0 1 0 14',
  integrations: 'm9 9 3-3a5 5 0 0 1 7 7l-3 3m-1-1-3 3a5 5 0 0 1-7-7l3-3m0 8 8-8',
  notifications: 'M10 20a2 2 0 0 0 4 0M4 17h16c-2-2-2-4-2-6a6 6 0 0 0-12 0c0 2 0 4-2 6Z',
  performance: 'M4 18a9 9 0 1 1 16 0H4Zm8-3 4-5M7 13h.01M12 7h.01',
  privacy: 'm12 3 8 3v6c0 4-3 7-8 9-5-2-8-5-8-9V6l8-3Zm-3 9 2 2 4-4',
  accessibility: 'M12 4h.01M5 8l7 2 7-2m-7 2v5m0 0-4 6m4-6 4 6',
  updates: 'M20 7v4h-4M4 17v-4h4M5 10a7 7 0 0 1 12-5l3 6M4 13l3 6a7 7 0 0 0 12-5',
  diagnostics: 'M3 12h4l3-7 4 14 3-7h4',
  search: 'M16 10a6 6 0 1 1-12 0 6 6 0 0 1 12 0Zm-2 4 6 6',
  chevron: 'm9 6 6 6-6 6',
  menu: 'M4 6h16M4 12h16M4 18h16',
  show: 'M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6-10-6-10-6Zm13 0a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z',
  check: 'm5 12 4 4L19 6',
  plus: 'M12 5v14M5 12h14',
  settings: 'M4 6h5m4 0h7M4 12h9m4 0h3M4 18h2m4 0h10M9 6a2 2 0 1 0 4 0 2 2 0 0 0-4 0Zm4 6a2 2 0 1 0 4 0 2 2 0 0 0-4 0Zm-7 6a2 2 0 1 0 4 0 2 2 0 0 0-4 0Z',
  expand: 'M13 4h7v7m0-7-9 9M9 4H4v16h16v-5',
  send: 'M12 20V5m-6 6 6-6 6 6',
  rename: 'M4 20h4L20 8l-4-4L4 16v4Zm10-14 4 4',
  delete: 'M4 6h16m-14 0 1 14h10l1-14M9 6V3h6v3m-5 4v6m4-6v6',
};
</script>

<template>
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65"
    stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path :d="paths[name]"/>
  </svg>
</template>
