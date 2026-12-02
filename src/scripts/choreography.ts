import { HZ_REST, horizon, type Box } from './geometry';
import { motion } from './motion';
import { canScroll, ease, onScrollFrame, requestScrollFrame } from './scroll';

/** The opening recedes at this fraction of the scroll (it moves at 78% of the page's speed). */
const RECEDE = 0.22;

interface Rect extends Box {
  r: number;
  b: number;
}

interface Horizon {
  box: Rect;
  edges: SVGPathElement[];
  dome: SVGPathElement | null;
  e: number;
}

/**
 * Scroll choreography of the homepage (Archetype 002 · scroll): horizons flatten
 * as each new ground arrives, and the opening recedes a little beneath the daylight
 * that rises into it.
 *
 * Everything here is a function of scroll position, never of time, so it is fully
 * reversible. With reduced motion, or a page that cannot scroll, it all rests
 * complete and still.
 */
export class Choreography {
  private readonly root: HTMLElement;
  private dirty = true;
  /** Whether the last frame was drawn at rest; nothing changes again until layout or motion does. */
  private atRest = false;
  private laidOut = false;

  private horizons: Horizon[] = [];
  private heroIn: HTMLElement | null = null;
  private heroBottom = 0;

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

  private layout(): void {
    const root = this.root;
    this.heroIn = root.querySelector<HTMLElement>('.hero-in');
    const hero = this.part('hero');
    this.laidOut = !!hero;
    if (!hero) return;
    this.heroBottom = hero.b;
    this.horizons = Array.from(root.querySelectorAll<HTMLElement>('[data-tx]')).map((el) => ({
      box: this.rel(el),
      edges: Array.from(el.querySelectorAll<SVGPathElement>('.tx-e')),
      dome: el.querySelector<SVGPathElement>('.tx-d'),
      e: -1,
    }));
  }

  /** Each frame of scrolling. */
  private update(relaid: boolean): void {
    if (!this.laidOut) return;
    const live = motion.on && canScroll();
    if (!live && this.atRest && !relaid) return;
    this.atRest = !live;

    const vt = -this.root.getBoundingClientRect().top, vh = window.innerHeight;

    // Horizons: strongly curved while still ahead, flattening as you arrive; their faint layers part.
    for (const h of this.horizons) {
      // Quantised, so a position always draws the same horizon whichever way it was reached.
      const e = live ? Math.round(ease((vt + vh - h.box.y) / (vh * 0.8)) * 1000) / 1000 : HZ_REST;
      if (e === h.e) continue;
      h.e = e;
      const g = horizon(e);
      h.dome?.setAttribute('d', g.dome);
      h.edges.forEach((p, i) => p.setAttribute('d', g.edges[i] ?? ''));
    }

    // Depth: the opening recedes a little beneath the day that rises over it (it moves at 78% of the scroll).
    if (this.heroIn) {
      const y = live ? Math.min(this.heroBottom, Math.max(0, vt)) * RECEDE : 0;
      this.heroIn.style.transform = y > 0.5 ? `translate3d(0, ${y.toFixed(1)}px, 0)` : '';
    }
  }
}
