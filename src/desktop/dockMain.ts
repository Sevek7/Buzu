import { createApp } from 'vue';
import './surfaceThemes.css';
import './dockPreview.css';

const view = new URLSearchParams(location.search).has('volume')
  ? import('./DockVolumeFeedback.vue')
  : import('./DockPreview.vue');
void view.then(({ default: component }) => createApp(component).mount('#dock'));
