/** A drawn rectangle in CSS pixels, normalized so width/height are positive. */
export interface SnipRect { x: number; y: number; width: number; height: number }
/** Smallest area worth explaining, in CSS pixels. */
export const MIN_SNIP = 16;
export function snipRect(startX: number, startY: number, endX: number, endY: number, maxWidth: number, maxHeight: number): SnipRect {
  const clamp = (v: number, max: number) => Math.min(Math.max(v, 0), max);
  const [x0, x1] = [clamp(startX, maxWidth), clamp(endX, maxWidth)].sort((a, b) => a - b);
  const [y0, y1] = [clamp(startY, maxHeight), clamp(endY, maxHeight)].sort((a, b) => a - b);
  return { x: x0, y: y0, width: x1 - x0, height: y1 - y0 };
}
export function bigEnough(rect: SnipRect): boolean {
  return rect.width >= MIN_SNIP && rect.height >= MIN_SNIP;
}
