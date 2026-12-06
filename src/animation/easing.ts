export const clamp = (n: number, min = 0, max = 1) => Math.max(min, Math.min(max, n));
export const smoothstep = (n: number) => { const t = clamp(n); return t * t * (3 - 2 * t); };
/** Zero velocity and acceleration at both ends, for soft pose transitions. */
export const smootherstep = (n:number) => { const t=clamp(n);return t*t*t*(t*(6*t-15)+10); };
export const easeInOutSine = (t: number) => (1 - Math.cos(Math.PI * clamp(t))) / 2;
/** A smooth envelope with a held middle and zero-valued endpoints. */
export const envelope = (t: number, attack = 0.2, release = 0.7) => smoothstep(t / attack) * (1 - smoothstep((t - release) / (1 - release)));
