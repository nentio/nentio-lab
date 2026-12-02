import { Figure } from '../figure';

const N = 9000;

interface Run {
  pts: Float32Array;
  n: number;
  /** Traced by the scroll rather than by time. */
  scr?: boolean;
}

/**
 * The Lorenz system traced step by step; each run starts 0.001 from the last.
 * Scroll-linked: the trajectory is integrated once and traced as far as the reader has scrolled.
 */
export class LorenzFigure extends Figure {
  private k = 0;
  private cur: Run | null = null;
  private prev: Run | null = null;

  mount(): void {
    this.frameTime = 1 / 30;
    this.button('again')?.addEventListener('click', () => {
      this.take();
      this.newRun(this.reduce);
    });
    this.start();
    if (!this.allowed()) this.newRun(true);
    this.scrubTick();
    this.draw();
  }

  applyP(p: number): void {
    if (!this.cur?.scr) {
      this.prev = null;
      this.cur = { pts: this.integrate(0.1), n: 2, scr: true };
      this.k = 1;
    }
    this.active = false;
    this.cur.n = 2 + (N - 2) * Math.min(1, p / 0.92);
  }

  finish(): void {
    if (this.cur) this.cur.n = N;
    this.active = false;
    this.draw();
  }

  wants(): boolean {
    return this.inView && this.pageVis && this.active;
  }

  onEnter(): void {
    if (this.entered) return;
    this.entered = true;
    if (this.scrubbing() || this.cur) return;
    if (!this.allowed()) {
      this.newRun(true);
      return;
    }
    this.later(() => {
      if (!this.dead && !this.cur && !this.scrubbing()) this.newRun(false);
    });
  }

  onMotionChange(): void {
    if (this.allowed()) return;
    if (!this.cur) this.newRun(true);
    else this.finish();
  }

  private integrate(x0: number): Float32Array {
    const dt = 0.006, a = new Float32Array(2 * N);
    let x = x0, y = 0, z = 0;
    const f = (x: number, y: number, z: number): [number, number, number] => [10 * (y - x), x * (28 - z) - y, x * y - (8 / 3) * z];
    for (let i = 0; i < N; i++) {
      const k1 = f(x, y, z);
      const k2 = f(x + (dt / 2) * k1[0], y + (dt / 2) * k1[1], z + (dt / 2) * k1[2]);
      const k3 = f(x + (dt / 2) * k2[0], y + (dt / 2) * k2[1], z + (dt / 2) * k2[2]);
      const k4 = f(x + dt * k3[0], y + dt * k3[1], z + dt * k3[2]);
      x += (dt / 6) * (k1[0] + 2 * k2[0] + 2 * k3[0] + k4[0]);
      y += (dt / 6) * (k1[1] + 2 * k2[1] + 2 * k3[1] + k4[1]);
      z += (dt / 6) * (k1[2] + 2 * k2[2] + 2 * k3[2] + k4[2]);
      a[2 * i] = 232 + x * 9.98;
      a[2 * i + 1] = 456 - z * 8.32;
    }
    return a;
  }

  private newRun(instant: boolean): void {
    const pts = this.integrate(0.1 + 0.001 * this.k);
    this.k += 1;
    if (this.cur) this.prev = this.cur;
    this.cur = { pts, n: instant ? N : 2 };
    this.active = !instant;
    this.kick();
    this.draw();
  }

  step(dt: number): void {
    if (!this.active || !this.cur) return;
    this.cur.n = Math.min(N, this.cur.n + dt * 1050);
    if (this.cur.n >= N) this.active = false;
  }

  draw(): void {
    const ctx = this.begin(464), s = this.s;
    if (this.prev) {
      ctx.strokeStyle = this.pen('dusk');
      ctx.lineWidth = 0.75 / s;
      ctx.beginPath();
      this.poly(ctx, this.prev.pts, 0, N);
      ctx.stroke();
    }
    if (!this.cur) {
      ctx.fillStyle = this.pen('dusk');
      ctx.fillRect(232 - 2, 456 - 2, 4, 4);
      return;
    }
    const n = Math.floor(this.cur.n), a = this.cur.pts, cut = Math.max(0, n - 1100);
    ctx.strokeStyle = this.pen('mist');
    ctx.lineWidth = 0.9 / s;
    ctx.beginPath();
    this.poly(ctx, a, 0, cut + 1);
    ctx.stroke();
    ctx.strokeStyle = this.pen('ink');
    ctx.lineWidth = 1.25 / s;
    ctx.beginPath();
    this.poly(ctx, a, cut, n);
    ctx.stroke();
    const h = Math.max(0, n - 1);
    ctx.fillStyle = this.pen('glow');
    ctx.fillRect(a[2 * h]! - 3.5, a[2 * h + 1]! - 3.5, 7, 7);
  }
}
