import { Figure } from '../figure';

const W = [0.32, 0.24, 0.17, 0.12, 0.09, 0.06];
const NU = [0.23, 0.17, 0.29, 0.13, 0.37, 0.21];
const MU = [0.07, -0.05, 0.11, -0.09, 0.13, -0.04];

/** A closed curve deforming around a fixed point: latitude changes, winding number never does. */
export class InvariantFigure extends Figure {
  private T = 12;
  private ghosts: Float32Array[] = [];
  private nextG = 0;
  private lastTxt = 0;
  private out: HTMLElement | null = null;

  mount(): void {
    this.frameTime = 1 / 30;
    this.out = this.root.querySelector('[data-readout]');
    for (let i = 4; i >= 1; i--) this.ghosts.push(this.curve(this.T - i * 2.6));
    this.start();
    this.draw();
    this.kick();
  }

  wants(): boolean {
    return this.inView && this.pageVis && this.allowed();
  }

  step(dt: number): void {
    this.T += dt;
    this.nextG += dt;
    if (this.nextG >= 2.6) {
      this.nextG = 0;
      this.ghosts.push(this.curve(this.T));
      if (this.ghosts.length > 4) this.ghosts.shift();
    }
  }

  private eps(T: number): number {
    return Math.min(0.6, Math.max(0.02, 0.3 + 0.26 * Math.sin((2 * Math.PI * T) / 43) + 0.03 * Math.sin((2 * Math.PI * T) / 17 + 1)));
  }

  private curve(T: number): Float32Array {
    const e = this.eps(T), R0 = 132, c = 220, pts = new Float32Array(2 * 241);
    for (let i = 0; i <= 240; i++) {
      const th = (i / 240) * Math.PI * 2;
      let sum = 0;
      for (let m = 0; m < 6; m++) sum += W[m]! * Math.sin(NU[m]! * T + m * 1.3) * Math.cos((m + 2) * th + MU[m]! * T + m);
      const r = R0 * (1 + e * sum);
      pts[2 * i] = c + r * Math.cos(th);
      pts[2 * i + 1] = c + r * Math.sin(th);
    }
    return pts;
  }

  draw(): void {
    const ctx = this.begin(440), s = this.s;
    this.ghosts.forEach((g, i) => {
      ctx.strokeStyle = this.pen(i >= this.ghosts.length - 2 ? 'mist' : 'dusk');
      ctx.lineWidth = 0.75 / s;
      ctx.beginPath();
      this.poly(ctx, g, 0, 241);
      ctx.stroke();
    });
    const cur = this.curve(this.T);
    ctx.strokeStyle = this.pen('ink');
    ctx.lineWidth = 1.6 / s;
    ctx.beginPath();
    this.poly(ctx, cur, 0, 241);
    ctx.closePath();
    ctx.stroke();
    ctx.fillStyle = this.pen('glow');
    ctx.beginPath();
    ctx.arc(220, 220, 5, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = this.pen('glow');
    ctx.lineWidth = 1 / s;
    ctx.beginPath();
    ctx.arc(220, 220, 11, 0, Math.PI * 2);
    ctx.stroke();
    const now = performance.now();
    if (this.out && now - this.lastTxt > 250) {
      this.lastTxt = now;
      this.out.textContent = this.eps(this.T).toFixed(2);
    }
  }
}
