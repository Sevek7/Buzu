// Shapes of the "Hey Buzu" action events from native code (stage 6B).
export interface AssistantPlan {
  id: number;
  title: string;
  /** "old → new" lines, at most 50. */
  preview: string[];
  count: number;
  recycle: boolean;
}
export interface AssistantResult {
  message: string;
  undo: boolean;
  ok: boolean;
}

/** The card heading: the action as a question, with the item count when bulk. */
export function planHeading(plan: AssistantPlan): string {
  const title = plan.title.trim().replace(/[.?]$/, '');
  return `${title}?`;
}
