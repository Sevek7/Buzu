import { describe, expect, it } from 'vitest';
import { dragHoverAction, dragRaiseDelay, peekDelay, peekSwitchGrace } from '../desktop/dockDragHover';

describe('dragging a file over the taskbar', () => {
  it('brings a single window forward, offers a choice for several, and ignores closed apps', () => {
    expect(dragHoverAction({ windows: [{ id: 'w1' }] })).toEqual({ kind: 'focus', id: 'w1' });
    expect(dragHoverAction({ windows: [{ id: 'w1' }, { id: 'w2' }] })).toEqual({ kind: 'choose' });
    expect(dragHoverAction({ windows: [] })).toBeNull();
    expect(dragHoverAction(undefined)).toBeNull();
  });
  it('waits a moment before raising or peeking, like Windows', () => {
    expect(dragRaiseDelay).toBeGreaterThanOrEqual(500);
    expect(dragRaiseDelay).toBeLessThanOrEqual(700);
    expect(peekDelay).toBeGreaterThanOrEqual(300);
    expect(peekDelay).toBeLessThanOrEqual(400);
    // Crossing the gap between previews must not end the peek, but leaving them should, quickly.
    expect(peekSwitchGrace).toBeGreaterThan(0);
    expect(peekSwitchGrace).toBeLessThan(peekDelay);
  });
});
