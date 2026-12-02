import { Figure } from '../figure';

type Obstacle = [number, number, number];

const OBSTACLES: Obstacle[] = [[150, 150, 54], [300, 270, 62], [330, 96, 34], [120, 320, 30], [230, 380, 22]];
const START: [number, number] = [36, 384];
const GOAL: [number, number] = [420, 48];
const MAX_NODES = 1400;
const MIN_NODES = 520;

/**
 * A random tree search (RRT) spreading around obstacles until one path reaches the goal.
 * Scroll-linked: one complete search is grown in order as the reader scrolls, then its path is traced.
 */
export class SearchFigure extends Figure {
  private k = 0;
  private r: () => number = Math.random;
  private X: number[] | null = null;
  private Y: number[] = [];
  private par: number[] = [];
  private found = -1;
  private pathT = 0;
  /** Nodes shown while scroll-linked; null shows all. */
  private nShow: number | null = null;
  private scrRun = false;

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
    if (!this.scrRun) {
      this.k = 0;
      this.newRun(true);
      this.scrRun = true;
    }
    const total = this.X?.length ?? 1;
    this.nShow = Math.max(1, Math.round(total * Math.min(1, p / 0.8)));
    this.pathT = Math.min(1, Math.max(0, (p - 0.8) / 0.18));
  }

  finish(): void {
    this.complete();
    this.nShow = null;
    this.pathT = 1;
    this.active = false;
    this.draw();
  }

  /** Grow the current tree until it finds the goal or reaches its size limit. */
  private complete(): void {
    let g = 0;
    while (this.X && this.found < 0 && this.X.length < MAX_NODES && g++ < 400) this.grow(20);
  }

  wants(): boolean {
    return this.inView && this.pageVis && this.active;
  }

  onEnter(): void {
    if (this.entered) return;
    this.entered = true;
    if (this.scrubbing() || this.X) return;
    if (!this.allowed()) {
      this.newRun(true);
      return;
    }
    this.later(() => {
      if (!this.dead && !this.X && !this.scrubbing()) this.newRun(false);
    });
  }

  onMotionChange(): void {
    if (this.allowed()) return;
    if (!this.X) this.newRun(true);
    else this.finish();
  }

  private free(x: number, y: number): boolean {
    if (x < 4 || x > 460 || y < 4 || y > 416) return false;
    for (const o of OBSTACLES) {
      const dx = x - o[0], dy = y - o[1];
      if (dx * dx + dy * dy < (o[2] + 4) * (o[2] + 4)) return false;
    }
    return true;
  }

  private newRun(instant: boolean): void {
    this.r = this.rng(7919 * (this.k + 1) + 13);
    this.k += 1;
    this.X = [START[0]];
    this.Y = [START[1]];
    this.par = [-1];
    this.found = -1;
    this.pathT = 0;
    this.nShow = null;
    this.active = !instant;
    if (instant) {
      this.complete();
      this.pathT = 1;
    }
    this.kick();
    this.draw();
  }

  private grow(count: number): void {
    const X = this.X;
    if (!X) return;
    const r = this.r, step = 13;
    let tries = 0;
    while (count > 0 && tries++ < count * 30 && this.found < 0 && X.length < MAX_NODES) {
      let tx: number, ty: number;
      if (X.length >= MIN_NODES && r() < 0.05) {
        tx = GOAL[0];
        ty = GOAL[1];
      } else {
        tx = r() * 464;
        ty = r() * 420;
      }
      let bi = 0, bd = 1e18;
      for (let i = 0; i < X.length; i++) {
        const dx = X[i]! - tx, dy = this.Y[i]! - ty, d = dx * dx + dy * dy;
        if (d < bd) {
          bd = d;
          bi = i;
        }
      }
      const px = X[bi]!, py = this.Y[bi]!, dx = tx - px, dy = ty - py, n = Math.hypot(dx, dy);
      if (n < 1) continue;
      const nx = px + (dx / n) * step, ny = py + (dy / n) * step;
      if (!this.free(nx, ny) || !this.free((px + nx) / 2, (py + ny) / 2)) continue;
      X.push(nx);
      this.Y.push(ny);
      this.par.push(bi);
      count--;
      if (X.length >= MIN_NODES && Math.hypot(nx - GOAL[0], ny - GOAL[1]) < step * 1.2) this.found = X.length - 1;
    }
  }

  step(dt: number): void {
    if (!this.active || !this.X) return;
    if (this.found < 0 && this.X.length < MAX_NODES) this.grow(Math.max(1, Math.round(dt * 140)));
    else {
      this.pathT = Math.min(1, this.pathT + dt / 1.2);
      if (this.pathT >= 1) this.active = false;
    }
  }

  draw(): void {
    const ctx = this.begin(464), s = this.s;
    ctx.fillStyle = this.pen('deep');
    for (const o of OBSTACLES) {
      ctx.beginPath();
      ctx.arc(o[0], o[1], o[2], 0, Math.PI * 2);
      ctx.fill();
    }
    const X = this.X, Y = this.Y, par = this.par;
    if (X) {
      const n = this.nShow === null ? X.length : Math.min(this.nShow, X.length), old = Math.floor(n * 0.6), fresh = Math.max(1, n - 14);
      const edges = (a: number, b: number, pen: string, w: number) => {
        if (b <= a) return;
        ctx.strokeStyle = this.pen(pen);
        ctx.lineWidth = w / s;
        ctx.beginPath();
        for (let i = Math.max(1, a); i < b; i++) {
          const p = par[i]!;
          ctx.moveTo(X[p]!, Y[p]!);
          ctx.lineTo(X[i]!, Y[i]!);
        }
        ctx.stroke();
      };
      edges(1, old, 'dusk', 0.9);
      edges(old, fresh, 'mist', 0.9);
      edges(fresh, n, 'ink', 1.25);
      if (this.found >= 0 && this.pathT > 0) {
        const chain: number[] = [];
        let c = this.found;
        while (c >= 0) {
          chain.push(c);
          c = par[c]!;
        }
        chain.reverse();
        const m = Math.max(2, Math.ceil(chain.length * this.pathT));
        ctx.strokeStyle = this.pen('glow');
        ctx.lineWidth = 1.75 / s;
        ctx.beginPath();
        ctx.moveTo(X[chain[0]!]!, Y[chain[0]!]!);
        for (let i = 1; i < m && i < chain.length; i++) ctx.lineTo(X[chain[i]!]!, Y[chain[i]!]!);
        ctx.stroke();
      }
    }
    ctx.fillStyle = this.pen('ink');
    ctx.fillRect(START[0] - 3.5, START[1] - 3.5, 7, 7);
    ctx.fillStyle = this.pen('glow');
    ctx.fillRect(GOAL[0] - 3.5, GOAL[1] - 3.5, 7, 7);
  }
}
