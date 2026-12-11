import './snip.css';
import { invoke } from '@tauri-apps/api/core';
import { bigEnough, snipRect, type SnipRect } from './snipGeometry';

const hint = document.getElementById('hint');
const area = document.getElementById('area');
// The native side opens this page with ?flash after taking the picture: just show the frame.
if (new URLSearchParams(location.search).has('flash')) {
  document.body.classList.add('flash');
  hint?.remove();
  const frame = document.createElement('div');
  frame.className = 'flash-frame';
  document.body.append(frame);
} else if (area) {
  document.body.classList.add('draw');
  let start: { x: number; y: number } | undefined;
  let sent = false;
  const finish = (rect: SnipRect | null) => {
    if (sent) return;
    sent = true;
    void invoke('assistant_snip_result', { rect }).catch(() => {});
  };
  const current = (event: PointerEvent) => start && snipRect(start.x, start.y, event.clientX, event.clientY, innerWidth, innerHeight);
  addEventListener('pointerdown', event => {
    if (event.button !== 0) { finish(null); return; }
    start = { x: event.clientX, y: event.clientY };
    document.documentElement.setPointerCapture?.(event.pointerId);
  });
  addEventListener('pointermove', event => {
    const rect = current(event);
    if (!rect) return;
    Object.assign(area.style, { left: `${rect.x}px`, top: `${rect.y}px`, width: `${rect.width}px`, height: `${rect.height}px` });
    area.hidden = false;
    if (hint) hint.hidden = true;
  });
  addEventListener('pointerup', event => {
    const rect = current(event);
    start = undefined;
    if (rect && bigEnough(rect)) { area.hidden = true; finish(rect); }
    else { area.hidden = true; if (hint) hint.hidden = false; }
  });
  addEventListener('keydown', event => { if (event.key === 'Escape') finish(null); });
  addEventListener('contextmenu', event => { event.preventDefault(); finish(null); });
  // Switching away cancels, but only once the overlay has had focus. With one
  // overlay per monitor, clicking another monitor's overlay is not switching away.
  const multi = new URLSearchParams(location.search).has('multi');
  let focused = document.hasFocus();
  addEventListener('focus', () => { focused = true; });
  addEventListener('blur', () => { if (focused && !multi) finish(null); });
  focus();
}
