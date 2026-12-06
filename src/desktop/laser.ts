import './laser.css';
import { clockTime } from './clockTime';

const message = document.getElementById('message');
const text = document.getElementById('text');
type Appearance = { kind: 'message' } | { kind: 'clock'; hour: number; face: 'orbit' | 'flip' | 'pulse'; preview: boolean } | { kind: 'reminder'; focus: boolean };
const native = window as Window & { buzuLaserText?: string; buzuLaserAppearance?: Appearance };
const value = native.buzuLaserText;
if (message && text && value) {
  text.textContent = value;
  const appearance = native.buzuLaserAppearance;
  if (appearance?.kind === 'clock') {
    const dial = document.getElementById('dial');
    const time = document.getElementById('time');
    const hour = document.getElementById('hour');
    const period = document.getElementById('period');
    if (dial && time && hour && period) {
      message.dataset.kind = 'clock';
      message.dataset.face = appearance.face;
      dial.style.setProperty('--hour-angle', `${appearance.hour % 12 * 30}deg`);
      dial.hidden = appearance.face !== 'orbit';
      const current = clockTime(appearance.hour);
      hour.textContent = current.time;
      period.textContent = current.period;
      time.hidden = false;
    }
  } else if (appearance?.kind === 'reminder') {
    const label = document.getElementById('eyebrow');
    if (label) {
      message.dataset.kind = appearance.focus ? 'focus' : 'reminder';
      label.textContent = appearance.focus ? 'Focus complete' : 'Reminder';
      label.hidden = false;
    }
  }
  message.hidden = false;
}
