/**
 * Pure geometry for the page's scroll choreography: horizons between grounds and
 * the thread that runs the length of the page. No DOM here; shared by the
 * build-time markup (the resting state) and the runtime (src/scripts/choreography.ts).
 */

export type Pt = [number, number];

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

/** A horizon's box on the page, in CSS px. */
export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** The dome's outline in page coordinates. */
function domeOnPage(b: Box, sag: number) {
  const sx = b.w / HZ_W, sy = b.h / HZ_H, R = radius(sag);
  return { x0: b.x, x1: b.x + b.w, y: b.y + b.h, rx: R * sx, ry: R * sy, R, sx, sy };
}

/** Height of the dome's outline at page x. */
export function domeY(b: Box, sag: number, x: number): number {
  const m = domeOnPage(b, sag), dx = (x - m.x0) / m.sx - HZ_W / 2;
  return m.y - (Math.sqrt(Math.max(0, m.R * m.R - dx * dx)) - (m.R - sag)) * m.sy;
}

/**
 * The ground a horizon opens, as a closed path in page coordinates: from its dome
 * down to the dome of the next horizon (reversed), or to the page's foot.
 */
export function groundBetween(top: Box, topSag: number, bottom: Box | null, bottomSag: number, pageH: number): string {
  const a = domeOnPage(top, topSag);
  let p = `M${f(a.x0)} ${f(a.y)}A${f(a.rx)} ${f(a.ry)} 0 0 1 ${f(a.x1)} ${f(a.y)}`;
  if (bottom) {
    const b = domeOnPage(bottom, bottomSag);
    p += `L${f(b.x1)} ${f(b.y)}A${f(b.rx)} ${f(b.ry)} 0 0 0 ${f(b.x0)} ${f(b.y)}Z`;
  } else p += `L${f(a.x1)} ${f(pageH)}L${f(a.x0)} ${f(pageH)}Z`;
  return p;
}

/** The small, uneven swell of the page's last line. */
const swell = (x: number) => 4 * Math.sin(x / 140) + 2.5 * Math.sin(x / 53 + 1.3);

/** A route both as SVG path data and flattened to a polyline (points every few px, with lengths along it). */
export interface Route {
  d: string;
  x: number[];
  y: number[];
  /** Length along the route at each point; the last is its total length. */
  l: number[];
}

/** Builds SVG path data and its flattened polyline together, so lengths need no DOM measurement. */
class RouteBuilder {
  private d = '';
  private x: number[] = [];
  private y: number[] = [];
  private l: number[] = [];
  private cx = 0;
  private cy = 0;

  private push(x: number, y: number): void {
    const n = this.x.length;
    this.l.push(n ? this.l[n - 1]! + Math.hypot(x - this.x[n - 1]!, y - this.y[n - 1]!) : 0);
    this.x.push(x);
    this.y.push(y);
    this.cx = x;
    this.cy = y;
  }

  move(x: number, y: number): this {
    this.d += `M${f(x)} ${f(y)}`;
    this.push(x, y);
    return this;
  }

  line(x: number, y: number): this {
    this.d += `L${f(x)} ${f(y)}`;
    this.push(x, y);
    return this;
  }

  /** Quadratic or cubic Bézier (give one or two control points), sampled every ~4 px. */
  curve(pts: Pt[]): this {
    const x0 = this.cx, y0 = this.cy, all: Pt[] = [[x0, y0], ...pts];
    this.d += (pts.length === 2 ? 'Q' : 'C') + pts.map(([x, y]) => `${f(x)} ${f(y)}`).join(' ');
    let hull = 0;
    for (let i = 1; i < all.length; i++) hull += Math.hypot(all[i]![0] - all[i - 1]![0], all[i]![1] - all[i - 1]![1]);
    const n = Math.max(2, Math.ceil(hull / 4));
    for (let k = 1; k <= n; k++) {
      // de Casteljau
      let q = all.map((p): Pt => [p[0], p[1]]);
      const t = k / n;
      while (q.length > 1) q = q.slice(1).map((p, i): Pt => [q[i]![0] + (p[0] - q[i]![0]) * t, q[i]![1] + (p[1] - q[i]![1]) * t]);
      this.push(q[0]![0], q[0]![1]);
    }
    return this;
  }

  done(): Route {
    return { d: this.d, x: this.x, y: this.y, l: this.l };
  }
}

/** Point at length L along a route. */
export function pointAt(r: Route, L: number): Pt {
  const { l } = r;
  let lo = 0, hi = l.length - 1;
  if (hi < 0) return [0, 0];
  if (L <= 0) return [r.x[0]!, r.y[0]!];
  if (L >= l[hi]!) return [r.x[hi]!, r.y[hi]!];
  while (hi - lo > 1) {
    const m = (lo + hi) >> 1;
    if (l[m]! <= L) lo = m;
    else hi = m;
  }
  const t = (L - l[lo]!) / (l[hi]! - l[lo]! || 1);
  return [r.x[lo]! + (r.x[hi]! - r.x[lo]!) * t, r.y[lo]! + (r.y[hi]! - r.y[lo]!) * t];
}

/**
 * The thread's route through waypoints that only go down the page, then along the foot.
 * Where there is room it flows as a curve; where a sideways step is too steep for a
 * curve it routes square, like the grid it crosses. At the foot it turns (toward
 * `dir`) and runs to the page edge as the final line.
 */
export function threadRoute(pts: Pt[], footY: number, dir: 1 | -1, width: number): Route {
  const b = new RouteBuilder(), first = pts[0];
  if (!first) return b.move(0, 0).done();
  b.move(first[0], first[1]);
  for (let i = 1; i < pts.length; i++) {
    const [ax, ay] = pts[i - 1]!, [bx, by] = pts[i]!, dy = by - ay, dx = bx - ax;
    if (Math.abs(dx) < 0.5) b.line(bx, by);
    else if (Math.abs(dx) > dy * 2) {
      const my = ay + dy / 2, r = Math.min(22, dy / 2 - 0.5, Math.abs(dx) / 2), sg = Math.sign(dx);
      b.line(ax, my - r).curve([[ax, my], [ax + sg * r, my]]).line(bx - sg * r, my).curve([[bx, my], [bx, my + r]]).line(bx, by);
    } else b.curve([[ax, ay + dy * 0.55], [bx, by - dy * 0.55], [bx, by]]);
  }
  const [lx] = pts[pts.length - 1]!, jx = lx + dir * 48, end = dir < 0 ? 0 : width;
  b.curve([[lx, footY - 26], [lx + dir * 14, footY], [jx, footY]]);
  for (let x = jx + dir * 8; dir < 0 ? x > end : x < end; x += dir * 8) b.line(x, footY + swell(x) - swell(jx));
  b.line(end, footY + swell(end) - swell(jx));
  return b.done();
}
