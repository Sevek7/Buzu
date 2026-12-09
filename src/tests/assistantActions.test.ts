import {describe, expect, it} from 'vitest';
import {planHeading} from '../desktop/assistantActions';

describe('assistant action card', () => {
  it('asks the plan title as a question once', () => {
    const plan = {id: 1, title: 'Rename 4 files', preview: [], count: 4, recycle: false};
    expect(planHeading(plan)).toBe('Rename 4 files?');
    expect(planHeading({...plan, title: 'Move 2 items to Documents.'})).toBe('Move 2 items to Documents?');
  });
});
