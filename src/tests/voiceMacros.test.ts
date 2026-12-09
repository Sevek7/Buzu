import {describe,expect,it} from 'vitest';
import {appList,stepLabel} from '../desktop/actionClient';

describe('voice macros', () => {
  it('splits app lists and drops duplicates', () => {
    expect(appList(' Teams, discord.exe ,teams;; Slack\nZoom')).toEqual(['Teams', 'discord.exe', 'Slack', 'Zoom']);
    expect(appList(' , ')).toEqual([]);
  });
  it('labels the new macro steps', () => {
    expect(stepLabel({kind: 'closeApps', apps: ['Teams', 'Discord']})).toBe('Close Teams, Discord');
    expect(stepLabel({kind: 'taskbarMode', mode: 'focus'})).toBe('Taskbar: focus');
    expect(stepLabel({kind: 'notificationReactions', on: false})).toBe('Notification reactions off');
  });
});
