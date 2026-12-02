/**
 * Pure geometry for the page's scroll choreography. No DOM here; shared by the
 * build-time markup (the resting state) and the runtime (src/scripts/choreography.ts).
 */

/** A horizon's drawing space: an arc across the full width, its foot on the bottom edge. */
export const HZ_W = 1440;
export const HZ_H = 120;
/** Arrival used when nothing moves: no script yet, reduced motion, or a page that cannot scroll. */
export const HZ_REST = 0.6;

const f = (v: number) => v.toFixed(1);
const radius = (sag: number) => ((HZ_W * HZ_W) / 4 + sag * sag) / (2 * sag);

/** How far the horizon bows up: strongly curved while still ahead (e = 0), flatter on arrival (e = 1). */
export const horizonSag = (e: number): number => 92 - 74 * e;

/** The horizon at arrival e: the new ground's dome, and three faint layers above it that part as it nears. */
export function horizon(e: number): { dome: string; edges: string[] } {
  const R = f(radius(horizonSag(e)));
  const arc = (y: number) => `M0 ${f(y)} A ${R} ${R} 0 0 1 ${HZ_W} ${f(y)}`;
  const offsets = [8 + 6 * e, 15 + 22 * e, 22 + 44 * e];
  return { dome: `${arc(HZ_H)} Z`, edges: offsets.map((o) => arc(HZ_H - o)) };
}

/** A box on the page, in CSS px. */
export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}
