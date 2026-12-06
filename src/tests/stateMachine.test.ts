import { describe, expect, it } from 'vitest';
import { AnimationStateMachine, behaviors } from '../animation/AnimationStateMachine';
import { behaviorNames } from '../character/characterTypes';
describe('prioritized behaviors', () => {
  it.each(behaviorNames)('%s has explicit timing and returns to idle', name => {
    const machine = new AnimationStateMachine();
    expect(machine.play(name)).toBe(true); machine.update(behaviors[name].duration / 2);
    expect(machine.progress).toBeCloseTo(.5); machine.update(behaviors[name].duration / 2 + .01);
    expect(machine.current).toBe('idle'); expect(machine.progress).toBe(0);
  });
  it('interrupts with higher priority and clears stale queue', () => {
    const m = new AnimationStateMachine(); m.play('happyBounce'); m.play('curiousTilt');
    expect(m.queued).toBe('curiousTilt'); expect(m.play('surprisedPop')).toBe(true);
    expect(m.current).toBe('surprisedPop'); expect(m.queued).toBe(null);
  });
  it('bounds queue to one request and runs it after completion', () => {
    const m = new AnimationStateMachine(); m.play('excitedFlutter');
    expect(m.play('curiousTilt')).toBe(false); m.play('shyHide'); m.play('sleepyYawn');
    expect(m.queued).toBe('shyHide'); m.update(behaviors.excitedFlutter.duration);
    expect(m.current).toBe('shyHide'); expect(m.elapsed).toBe(0);
  });
  it('does not restart a playing behavior; reset removes pending work', () => {
    const m = new AnimationStateMachine(); m.play('surprisedPop'); m.update(.5);
    expect(m.play('surprisedPop')).toBe(false); expect(m.elapsed).toBe(.5);
    m.play('happyBounce'); m.reset(); m.update(100); expect(m.current).toBe('idle'); expect(m.queued).toBe(null);
  });
});
