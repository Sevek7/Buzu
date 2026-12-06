export interface Spring { value: number; velocity: number }
export const spring = (value = 0): Spring => ({ value, velocity: 0 });
/** Semi-implicit integration, subdivided for stability at low frame rates. */
export function advanceSpring(s: Spring, target: number, dt: number, stiffness = 110, damping = 19): number {
  const steps = Math.max(1, Math.ceil(dt / (1 / 120)));
  const h = dt / steps;
  for (let i = 0; i < steps; i++) {
    s.velocity += ((target - s.value) * stiffness - s.velocity * damping) * h;
    s.value += s.velocity * h;
  }
  return s.value;
}
