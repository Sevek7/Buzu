/** Shortest and tallest open island (logical px); matches native PANEL_MIN_HEIGHT/PANEL_HEIGHT. */
export const ISLAND_MIN_HEIGHT = 150;
export const ISLAND_MAX_HEIGHT = 480;
/** Height of the open island that fits its Home content exactly, with no empty band underneath. */
export function fittedHomeHeight(content: number, chrome: number): number {
  const total = Math.ceil(content + chrome);
  if (!Number.isFinite(total)) return ISLAND_MAX_HEIGHT;
  return Math.min(ISLAND_MAX_HEIGHT, Math.max(ISLAND_MIN_HEIGHT, total));
}
