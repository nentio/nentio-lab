import { HZ_REST, domeY, groundBetween, horizon, horizonSag, pointAt, threadRoute, type Box, type Pt, type Route } from './geometry';
import { motion } from './motion';
import { canScroll, clamp01, ease, onScrollFrame, requestScrollFrame } from './scroll';

/** The opening recedes at this fraction of the scroll (it moves at 78% of the page's speed). */
const RECEDE = 0.22;

interface Rect extends Box {
  r: number;
  b: number;
}

interface Horizon {
  box: Rect;
  to: string;
  edges: SVGPathElement[];
  dome: SVGPathElement | null;
  sag: number;
  e: number;
}

interface Ground {
  path: string;
  top: Horizon;
  bottom: Horizon | null;
}

/** The figure of four lines meeting at one point, and where that point is. */
interface Meeting {
  clip: SVGRectElement | null;
  point: SVGGElement | null;
  viewBoxW: number;
  /** Depth on the thread's table at which the thread passes the point. */
  depth: number;
}

/**
 * Scroll choreography of the homepage (Archetype 002 · scroll): a single thread is
 * drawn down the page as far as the reader has travelled, horizons flatten as each
 * new ground arrives, the opening recedes a little beneath the daylight, and the
 * four lines of "Who we are" reach their shared point together with the thread.
 *
 * Everything here is a function of scroll position, never of time, so it is fully
 * reversible. With reduced motion, or a page that cannot scroll, it all rests
 * complete and still.
 */
export class Choreography {
  private readonly root: HTMLElement;
  private W = 0;
  private H = 0;
  private dirty = true;
  /** Whether the last frame was drawn at rest; nothing changes again until layout or motion does. */
  private atRest = false;

  private paths: SVGPathElement[] = [];
  private tip: SVGRectElement | null = null;
  private clips: Record<string, SVGPathElement> = {};
  private route: Route | null = null;
  private total = 0;
  /** Depth on the page (the reading line) → length along the thread. */
  private table: { y: number[]; l: number[] } | null = null;
  private horizons: Horizon[] = [];
  private heroIn: HTMLElement | null = null;
  private heroBottom = 0;
  private meeting: Meeting | null = null;

  constructor(root: HTMLElement) {
    this.root = root;
  }

  mount(): void {
    onScrollFrame(() => this.frame());
    motion.subscribe(requestScrollFrame);
    const relayout = () => {
      this.dirty = true;
      requestScrollFrame();
    };
    if ('ResizeObserver' in window) new ResizeObserver(relayout).observe(this.root);
    document.fonts?.ready.then(relayout);
    requestScrollFrame();
  }

  private frame(): void {
    const relaid = this.dirty;
    if (relaid) {
      this.dirty = false;
      this.layout();
    }
    this.update(relaid);
  }

  private rel(el: Element): Rect {
    const rr = this.root.getBoundingClientRect(), r = el.getBoundingClientRect();
    return { x: r.left - rr.left, y: r.top - rr.top, w: r.width, h: r.height, r: r.right - rr.left, b: r.bottom - rr.top };
  }

  private part(name: string): Rect | null {
    const el = this.root.querySelector<HTMLElement>(`[data-t="${name}"]`);
    return el && el.offsetWidth ? this.rel(el) : null;
  }

  /**
   * The statement's box on the page at rest, i.e. without the opening's current recession.
   * Glyph and opening rects carry the same translation, so their difference is free of it,
   * and offsetTop ignores transforms.
   */
  private statement(hero: Rect): Rect | null {
    const heroIn = this.heroIn, base = heroIn?.querySelector('[data-base]');
    if (!heroIn || !base) return null;
    const rects = Array.from(base.getClientRects()).filter((r) => r.width > 0);
    if (!rects.length) return null;
    const inner = heroIn.getBoundingClientRect(), x0 = this.rel(heroIn).x, y0 = hero.y + heroIn.offsetTop;
    const x = Math.min(...rects.map((q) => q.left)) - inner.left + x0, r = Math.max(...rects.map((q) => q.right)) - inner.left + x0;
    const y = Math.min(...rects.map((q) => q.top)) - inner.top + y0, b = Math.max(...rects.map((q) => q.bottom)) - inner.top + y0;
    return { x, y, w: r - x, h: b - y, r, b };
  }

  /** Where the thread goes, read from the layout so it follows any width. */
  private layout(): void {
    const root = this.root;
    this.W = root.offsetWidth;
    this.H = root.offsetHeight;
    const W = this.W, H = this.H;
    this.paths = Array.from(root.querySelectorAll<SVGPathElement>('.th-p'));
    this.tip = root.querySelector<SVGRectElement>('.th-tip');
    this.clips = {};
    root.querySelectorAll<SVGPathElement>('.thc').forEach((c) => {
      this.clips[c.dataset.g ?? ''] = c;
    });
    this.heroIn = root.querySelector<HTMLElement>('.hero-in');
    const hero = this.part('hero'), foot = this.part('foot');
    this.table = null;
    root.toggleAttribute('data-thread', false);
    if (!hero || !foot || !this.paths.length) return;
    this.heroBottom = hero.b;

    const wrap = root.querySelector<HTMLElement>('.wrap');
    const contentLeft = (wrap ? this.rel(wrap).x + (parseFloat(getComputedStyle(wrap).paddingLeft) || 0) : 64);
    // Same test as the stylesheet's breakpoint (which counts the scrollbar, unlike offsetWidth).
    const wide = !window.matchMedia('(max-width: 980px)').matches, laneL = contentLeft / 2, laneR = W - contentLeft / 2, lane = wide ? laneR : laneL;
    const side = (a: Rect | null, b: Rect | null) => !!(a && b && Math.abs(a.y - b.y) < 40 && b.x > a.r - 1);
    const pts: Pt[] = [];
    const add = (x: number, y: number) => {
      const l = pts[pts.length - 1];
      if (!l || y > l[1] + 8) pts.push([x, y]);
    };

    // 1. it leaves the opening's wake, below the lowest point the receding statement reaches while on screen
    const sx = wide ? W * 0.75 : W * 0.6, stmt = this.statement(hero);
    let sy = hero.b - (wide ? 236 : 190);
    if (stmt && sx > stmt.x - 16 && sx < stmt.r + 16) sy = Math.max(sy, stmt.b / (1 - RECEDE) + 16);
    add(sx, sy);
    // 2. down the gutter between the two columns of "who we are"
    const whoGrid = this.part('who-grid'), whoL = this.part('who-l'), whoR = this.part('who-r'), whoF = this.part('who-f');
    if (whoGrid) {
      const x = side(whoL, whoR) ? (whoL!.r + whoR!.x) / 2 : laneL;
      add(x, whoGrid.y - 12);
      add(x, whoGrid.b + 12);
    }
    // 3. through the point where the four disciplines meet, then straight down from it
    const tpEl = Array.from(root.querySelectorAll<HTMLElement>('[data-tp]')).find((e) => e.offsetWidth > 0) ?? null;
    let P: Pt | null = null;
    if (tpEl) {
      const r = this.rel(tpEl);
      P = [r.x + r.w * Number(tpEl.dataset.px), r.y + r.h * Number(tpEl.dataset.py)];
      add(P[0], P[1]);
      add(P[0], (whoF ? whoF.b : r.b) + 14);
    }
    // 4. past the sentence that opens "what we do", then between the areas of work
    const intro = this.part('intro');
    if (intro) {
      add(lane, intro.y - 14);
      add(lane, intro.b + 16);
    }
    for (const name of ['row-a', 'row-b', 'row-c']) {
      const el = root.querySelector<HTMLElement>(`[data-t="${name}"]`);
      if (!el?.offsetWidth) continue;
      const r = this.rel(el), [c0, c1] = el.children;
      let x = lane;
      if (c0 && c1) {
        const a = this.rel(c0), b = this.rel(c1);
        if (side(a, b)) x = (a.r + b.x) / 2;
      }
      add(x, r.y - 14);
      add(x, r.b + 14);
    }
    // 5. beside the philosophy: between the words and the curve that keeps its point
    const phil = this.part('phil'), philL = this.part('phil-l'), philF = this.part('phil-f');
    if (phil) {
      const x = side(philL, philF) ? (philL!.r + philF!.x) / 2 : laneL;
      add(x, phil.y - 16);
      add(x, phil.b + 16);
    }
    // 6. down the margin to the foot of the page, where it turns and becomes the last line
    const close = this.part('close'), footY = foot.y + 20;
    if (close) add(lane, close.y + 8);
    add(lane, footY - 60);

    const route = threadRoute(pts, footY, wide ? -1 : 1, W), ls = route.l, N = ls.length - 1, T = ls[N] ?? 0;
    this.route = route;
    this.total = T;
    // pathLength makes the dash units the route's own measured length.
    const len = T.toFixed(1);
    this.paths.forEach((p) => {
      p.setAttribute('d', route.d);
      p.setAttribute('pathLength', len);
      p.style.strokeDasharray = `${len} ${(T + 10).toFixed(1)}`;
    });

    // A table from depth on the page to length along the thread. Depth never goes back
    // up, and a sideways run costs depth too, so the pen draws at an even pace.
    const ys: number[] = [];
    let vy = -1e9, footL = -1, iP = 0, dP = 1e9;
    for (let i = 0; i <= N; i++) {
      const x = route.x[i]!, y = route.y[i]!, L = ls[i]!;
      if (footL < 0 && y >= footY - 4 && L > T * 0.5) footL = L;
      vy = Math.max(y, vy + (i ? 0.35 * Math.abs(x - route.x[i - 1]!) : 0));
      ys.push(vy);
      if (P) {
        const dd = Math.hypot(x - P[0], y - P[1]);
        if (dd < dP) {
          dP = dd;
          iP = i;
        }
      }
    }
    // The last line, along the foot of the page, is drawn over the final stretch of scrolling.
    if (footL >= 0) {
      const i0 = ls.findIndex((L) => L >= footL), base = ys[i0]!, kf = (H + 2 - base) / Math.max(1, T - footL);
      for (let i = i0; i <= N; i++) ys[i] = Math.max(ys[i - 1] ?? base, base + (ls[i]! - footL) * kf);
    }
    this.table = { y: ys, l: ls };
    root.toggleAttribute('data-thread', true);

    this.meeting = tpEl
      ? {
          clip: tpEl.querySelector<SVGRectElement>('.tp-clip'),
          point: tpEl.querySelector<SVGGElement>('.tp-pt'),
          viewBoxW: Number(tpEl.dataset.vbw) || 0,
          depth: P ? ys[iP]! : 0,
        }
      : null;

    this.horizons = Array.from(root.querySelectorAll<HTMLElement>('[data-tx]')).map((el) => ({
      box: this.rel(el),
      to: el.dataset.tx ?? 'night',
      edges: Array.from(el.querySelectorAll<SVGPathElement>('.tx-e')),
      dome: el.querySelector<SVGPathElement>('.tx-d'),
      sag: horizonSag(HZ_REST),
      e: -1,
    }));
  }

  /** Each frame of scrolling. */
  private update(relaid: boolean): void {
    const T = this.total, table = this.table, route = this.route;
    if (!table || !route || !this.paths.length) return;
    const live = motion.on && canScroll();
    if (!live && this.atRest && !relaid) return;
    this.atRest = !live;

    const vt = -this.root.getBoundingClientRect().top, vh = window.innerHeight;
    // The reading line sits low in the view and sweeps to the very end over the last screen.
    const maxV = Math.max(1, this.H - vh);
    const ry = vt + vh * (0.72 + 0.32 * ease((vt - (maxV - vh * 0.9)) / (vh * 0.9)));

    // The thread: drawn as far as you have travelled.
    let L = T;
    if (live) {
      const Y = table.y;
      if (Y[0]! > ry) L = 0;
      else {
        let lo = 0, hi = Y.length - 1;
        while (lo < hi) {
          const m = (lo + hi + 1) >> 1;
          if (Y[m]! <= ry) lo = m;
          else hi = m - 1;
        }
        L = table.l[lo]!;
      }
    }
    const offset = (T - L).toFixed(1);
    this.paths.forEach((p) => (p.style.strokeDashoffset = offset));

    // Horizons: strongly curved while still ahead, flattening as you arrive; their faint layers part.
    for (const h of this.horizons) {
      // Quantised, so a position always draws the same horizon whichever way it was reached.
      const e = live ? Math.round(ease((vt + vh - h.box.y) / (vh * 0.8)) * 1000) / 1000 : HZ_REST;
      if (e === h.e) continue;
      h.e = e;
      h.sag = horizonSag(e);
      const g = horizon(e);
      h.dome?.setAttribute('d', g.dome);
      h.edges.forEach((p, i) => p.setAttribute('d', g.edges[i] ?? ''));
    }

    // The thread takes the colour of each ground it crosses.
    const grounds: Record<'day' | 'ocean', Ground[]> = { day: [], ocean: [] };
    this.horizons.forEach((h, i) => {
      if (h.to !== 'day' && h.to !== 'ocean') return;
      const next = this.horizons[i + 1] ?? null;
      grounds[h.to].push({ path: groundBetween(h.box, h.sag, next?.box ?? null, next?.sag ?? 0, this.H), top: h, bottom: next });
    });
    const joined = (list: Ground[]) => list.map((g) => g.path).join('');
    this.clips.day?.setAttribute('d', joined(grounds.day) || 'M0 0H0V0H0Z');
    this.clips.ocean?.setAttribute('d', joined(grounds.ocean) || 'M0 0H0V0H0Z');
    this.clips.night?.setAttribute('d', `M-50 -50H${this.W + 50}V${this.H + 50}H-50Z${joined(grounds.day)}${joined(grounds.ocean)}`);

    // The pen's square tip, while the thread is still being drawn.
    if (this.tip) {
      if (live && L > 1 && L < T - 1) {
        const [px, py] = pointAt(route, L);
        const inDay = grounds.day.some((g) => py > domeY(g.top.box, g.top.sag, px) && (!g.bottom || py < domeY(g.bottom.box, g.bottom.sag, px)));
        this.tip.setAttribute('x', (px - 3.5).toFixed(1));
        this.tip.setAttribute('y', (py - 3.5).toFixed(1));
        this.tip.setAttribute('fill', inDay ? '#8E4E36' : '#E4B8A4');
      } else {
        this.tip.setAttribute('x', '-40');
        this.tip.setAttribute('y', '-40');
      }
    }

    // Depth: the opening recedes a little beneath the day that rises over it (it moves at 78% of the scroll).
    if (this.heroIn) {
      const y = live ? Math.min(this.heroBottom, Math.max(0, vt)) * RECEDE : 0;
      this.heroIn.style.transform = y > 0.5 ? `translate3d(0, ${y.toFixed(1)}px, 0)` : '';
    }

    // The four lines reach their shared point together with the thread, and the point lights.
    const m = this.meeting;
    if (m) {
      const fr = live ? clamp01(0.55 + (ry - m.depth) / 480) : 1;
      m.clip?.setAttribute('width', (fr * m.viewBoxW + 20).toFixed(1));
      m.point?.setAttribute('opacity', clamp01((fr - 0.53) / 0.05).toFixed(2));
    }
  }
}
