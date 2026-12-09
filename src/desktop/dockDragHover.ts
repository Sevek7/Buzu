/** How long a dragged file rests on an icon before its app comes forward (Windows uses about this). */
export const dragRaiseDelay = 600;
/** How long the pointer rests on a window preview before peeking at it. */
export const peekDelay = 350;
/** Gap between two previews that keeps a peek going instead of ending it. */
export const peekSwitchGrace = 180;

export type DragHoverAction = { kind: 'focus'; id: string } | { kind: 'choose' } | null;

/**
 * What resting a dragged file on a taskbar icon should do: bring the app's only
 * window forward so the file can be dropped into it, or show its windows so
 * the right one can be picked. Apps that aren't open do nothing (dropping on
 * the icon still opens the file with that app).
 */
export function dragHoverAction(group: { windows: readonly { id: string }[] } | undefined): DragHoverAction {
  if (!group?.windows.length) return null;
  return group.windows.length === 1 ? { kind: 'focus', id: group.windows[0].id } : { kind: 'choose' };
}
