import { motion } from './motion';
import { canScroll, clamp01, onScrollFrame } from './scroll';

/** Fallback pen colours (night theme) when a CSS variable can't be read. */
const NIGHT_PENS: Record<string, string> = {
  ground: '#151923', raised: '#202735', deep: '#303C54', ink: '#EEECE7', mist: '#A1AABB',
  dusk: '#777F99', twi: '#B6A3AE', glow: '#E4B8A4', faint: '#8A92AA', muted: '#A1AABB',
};

/**
 * Shared engine for the animated canvas illustrations.
 * Handles DPR-aware sizing, theme pens, visibility (only animate when on screen
 * and the tab is visible), a frame-limited loop and reduced motion.
 *
 * A figure that defines applyP() is scroll-linked: while motion is on and the
 * page can scroll, it shows progress p ∈ [0, 1] of its drawing as it crosses the
 * view, forward and back. Its own button takes over from the scroll (take());
 * when scrubbing stops for any other reason, finish() shows it complete.
 */
export abstract class Figure {
  readonly root: HTMLElement;
  readonly cv: HTMLCanvasElement;
  readonly delay: number;

  cw = 0;
  ch = 0;
  dpr = 1;
  /** Scale from design units to CSS px, set by begin(). */
  s = 1;
  frameTime = 0;
  inView = false;
  pageVis = true;
  dead = false;
  entered = false;
  active = false;

  private raf = 0;
  private last = 0;
  private acc = 0;
  private pens: Record<string, string> | null = null;
  private io?: IntersectionObserver;
  private ro?: ResizeObserver;
  private unsub?: () => void;
  private onVis?: () => void;
  private unscroll?: () => void;
  private taken = false;
  private scrubbed = false;
  private sp = -1;
  protected timer?: ReturnType<typeof setTimeout>;

  constructor(root: HTMLElement) {
    const cv = root.querySelector('canvas');
    if (!cv) throw new Error('Figure needs a <canvas>');
    this.root = root;
    this.cv = cv;
    this.delay = Number(root.dataset.delay) || 0;
  }

  /** Called once after construction: set state, then call start(). */
  abstract mount(): void;
  abstract wants(): boolean;
  abstract step(dt: number): void;
  abstract draw(): void;
  onEnter?(): void;
  onResize?(): void;
  onMotionChange?(): void;
  /** Show the drawing at scroll progress p. */
  applyP?(p: number): void;
  /** Show the drawing complete and still. */
  finish?(): void;

  /** Reduced motion: interactions complete instantly. */
  get reduce(): boolean {
    return !motion.on;
  }

  allowed(): boolean {
    return motion.on;
  }

  pen(k: string): string {
    if (!this.pens) this.pens = {};
    const hit = this.pens[k];
    if (hit) return hit;
    let v = '';
    try {
      v = getComputedStyle(this.cv).getPropertyValue('--' + k).trim();
    } catch {
      v = '';
    }
    return (this.pens[k] = v || NIGHT_PENS[k] || '#EEECE7');
  }

  fit(): void {
    const w = this.cv.clientWidth || 1;
    const h = this.cv.clientHeight || 1;
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    const W = Math.max(1, Math.round(w * dpr));
    const H = Math.max(1, Math.round(h * dpr));
    if (this.cv.width !== W || this.cv.height !== H) {
      this.cv.width = W;
      this.cv.height = H;
    }
    this.cw = w;
    this.ch = h;
    this.dpr = dpr;
  }

  protected start(): void {
    this.pageVis = !document.hidden;
    if ('IntersectionObserver' in window) {
      this.io = new IntersectionObserver(
        (es) => {
          const e = es[es.length - 1];
          if (!e) return;
          const was = this.inView;
          this.inView = e.isIntersecting;
          if (this.inView && !was) this.onEnter?.();
          this.kick();
        },
        { threshold: 0.2 },
      );
      this.io.observe(this.cv);
    } else {
      this.inView = true;
    }
    this.onVis = () => {
      this.pageVis = !document.hidden;
      this.kick();
    };
    document.addEventListener('visibilitychange', this.onVis);
    if ('ResizeObserver' in window) {
      this.ro = new ResizeObserver(() => {
        this.fit();
        this.onResize?.();
        this.draw();
      });
      this.ro.observe(this.cv);
    }
    if (this.applyP) this.unscroll = onScrollFrame(() => this.scrubTick());
    this.unsub = motion.subscribe(() => {
      this.onMotionChange?.();
      this.scrubTick();
      this.pens = null;
      this.kick();
      this.draw();
    });
    document.fonts?.ready.then(() => {
      if (this.dead) return;
      this.pens = null;
      this.draw();
    });
    this.fit();
  }

  destroy(): void {
    this.dead = true;
    if (this.raf) cancelAnimationFrame(this.raf);
    this.io?.disconnect();
    this.ro?.disconnect();
    this.unsub?.();
    this.unscroll?.();
    if (this.onVis) document.removeEventListener('visibilitychange', this.onVis);
    if (this.timer) clearTimeout(this.timer);
  }

  kick(): void {
    if (this.raf || this.dead) return;
    if (this.wants()) {
      this.last = performance.now();
      this.acc = 0;
      this.raf = requestAnimationFrame((t) => this.loop(t));
    }
  }

  private loop(now: number): void {
    this.raf = 0;
    if (this.dead) return;
    const dt = Math.min(0.1, Math.max(0, (now - this.last) / 1000));
    this.last = now;
    this.acc += dt;
    if (this.acc >= this.frameTime) {
      this.step(Math.min(this.acc, 0.12));
      this.acc = 0;
      this.draw();
    }
    if (this.wants()) this.raf = requestAnimationFrame((t) => this.loop(t));
  }

  /** Clear the canvas and scale so drawing uses a `dw`-wide design space. */
  begin(dw: number): CanvasRenderingContext2D {
    const ctx = this.cv.getContext('2d')!;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, this.cv.width, this.cv.height);
    const s = (this.cw || dw) / dw;
    const k = this.dpr * s;
    ctx.setTransform(k, 0, 0, k, 0, 0);
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    this.s = s;
    return ctx;
  }

  poly(ctx: CanvasRenderingContext2D, a: ArrayLike<number>, from: number, to: number): void {
    if (to - from < 2) return;
    ctx.moveTo(a[2 * from]!, a[2 * from + 1]!);
    for (let i = from + 1; i < to; i++) ctx.lineTo(a[2 * i]!, a[2 * i + 1]!);
  }

  rng(seed: number): () => number {
    let a = seed >>> 0;
    return () => {
      a |= 0;
      a = (a + 0x6d2b79f5) | 0;
      let t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  scrubbing(): boolean {
    return !!this.applyP && !this.taken && this.allowed() && canScroll();
  }

  /** 0 as the drawing's top rises past 95% of the view, 1 once it is about half-way up. */
  private scrollP(): number {
    const r = this.cv.getBoundingClientRect(), vh = window.innerHeight;
    return clamp01((vh * 0.95 - r.top) / (vh * 0.5 + r.height * 0.5));
  }

  scrubTick(): void {
    if (!this.applyP || this.dead) return;
    if (!this.scrubbing()) {
      if (this.scrubbed && !this.taken) {
        this.scrubbed = false;
        this.finish?.();
      }
      return;
    }
    const p = this.scrollP();
    if (p !== this.sp || !this.scrubbed) {
      this.sp = p;
      this.scrubbed = true;
      this.applyP(p);
      this.draw();
    }
  }

  /** The visitor's own button takes over from the scroll. */
  protected take(): void {
    this.taken = true;
    this.scrubbed = false;
  }

  /** Schedule fn after this figure's entrance delay. */
  protected later(fn: () => void): void {
    this.timer = setTimeout(fn, this.delay * 1000);
  }

  protected button(action: string): HTMLButtonElement | null {
    return this.root.querySelector<HTMLButtonElement>(`[data-action="${action}"]`);
  }
}
