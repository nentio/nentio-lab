import { Figure } from '../figure';
import data from './parse-data.json';

interface ParseNode {
  x: number;
  y: number;
  lab: string;
  depth: number;
  kids: number[][];
}

interface ParseData {
  tok: string[];
  tx: number[];
  base: number;
  nodes: ParseNode[];
  mini: Record<'far' | 'mid' | 'near' | 'eddy' | 'dye', number[][]>;
}

const D = data as ParseData;
const APPEAR = [1.1, 1.55, 2.0, 2.45];
const LIT = [4.35, 4.0, 3.65, 3.3];
/** Length of the timeline, in seconds when it plays by itself. */
const END = 5.6;
const font = (px: number) => px + "px 'IBM Plex Mono', ui-monospace, Menlo, monospace";
const cl = (x: number) => Math.min(1, Math.max(0, x));

/**
 * The hero's stream-function formula: tokenised, parsed into a tree, evaluated, drawn.
 * Scroll-linked: the same timeline, scrubbed by scroll position instead of time.
 */
export class ParseFigure extends Figure {
  private t = -1;

  mount(): void {
    this.frameTime = 1 / 30;
    this.button('again')?.addEventListener('click', () => {
      this.take();
      this.run(this.reduce);
    });
    this.start();
    this.t = this.allowed() ? -1 : 99;
    this.scrubTick();
    this.draw();
  }

  applyP(p: number): void {
    this.active = false;
    this.t = END * cl(p / 0.9);
  }

  finish(): void {
    this.t = 99;
    this.active = false;
    this.draw();
  }

  wants(): boolean {
    return this.inView && this.pageVis && this.active;
  }

  onEnter(): void {
    if (this.entered) return;
    this.entered = true;
    if (this.scrubbing() || this.t >= 0) return;
    if (!this.allowed()) {
      this.t = 99;
      this.draw();
      return;
    }
    this.later(() => {
      if (!this.dead && !this.scrubbing()) this.run(false);
    });
  }

  onMotionChange(): void {
    if (!this.allowed()) this.finish();
  }

  private run(instant: boolean): void {
    this.t = instant ? 99 : 0;
    this.active = !instant;
    this.kick();
    this.draw();
  }

  step(dt: number): void {
    if (!this.active) return;
    this.t += dt;
    if (this.t > END) this.active = false;
  }

  draw(): void {
    const ctx = this.begin(800), s = this.s;
    if (this.t < 0) return;
    const t = this.t;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'alphabetic';
    D.tok.forEach((tk, i) => {
      const a = cl((t - 0.1 - i * 0.06) / 0.3);
      if (a <= 0) return;
      ctx.globalAlpha = a;
      ctx.fillStyle = this.pen('ink');
      ctx.font = font(22);
      ctx.fillText(tk, D.tx[i]!, D.base + (1 - a) * 6);
    });
    ctx.globalAlpha = 1;
    for (const nd of D.nodes) {
      const ta = APPEAR[nd.depth]!, a = cl((t - ta) / 0.3);
      if (a <= 0) continue;
      const p = cl((t - ta - 0.1) / 0.45), busy = nd.y + 24;
      ctx.strokeStyle = this.pen('mist');
      ctx.lineWidth = 1 / s;
      ctx.lineCap = 'square';
      ctx.beginPath();
      for (const c of nd.kids) {
        const cx = c[0]!, cy = c[1]!;
        const segs = [[nd.x, nd.y, nd.x, busy], [nd.x, busy, cx, busy], [cx, busy, cx, cy]] as const;
        const lens = segs.map((q) => Math.abs(q[2] - q[0]) + Math.abs(q[3] - q[1]));
        let left = p * lens.reduce((u, v) => u + v, 0);
        segs.forEach((q, i) => {
          if (left <= 0) return;
          const len = lens[i]!;
          const f = Math.min(1, left / (len || 1));
          ctx.moveTo(q[0], q[1]);
          ctx.lineTo(q[0] + (q[2] - q[0]) * f, q[1] + (q[3] - q[1]) * f);
          left -= len;
        });
      }
      ctx.stroke();
      ctx.lineCap = 'round';
      const on = t >= LIT[nd.depth]!, root = nd.depth === 0;
      ctx.globalAlpha = a;
      ctx.fillStyle = this.pen(on ? (root ? 'glow' : 'ink') : 'mist');
      const r = root ? 4.5 : 3.5;
      ctx.fillRect(nd.x - r, nd.y - r, 2 * r, 2 * r);
      ctx.fillStyle = this.pen('muted');
      ctx.font = font(16);
      ctx.textAlign = 'left';
      ctx.fillText(nd.lab, nd.x + 12, nd.y - 8);
      ctx.textAlign = 'center';
      ctx.globalAlpha = 1;
    }
    const lp = cl((t - 4.4) / 0.5);
    const root = D.nodes[0];
    if (lp > 0 && root) {
      ctx.strokeStyle = this.pen('mist');
      ctx.lineWidth = 1 / s;
      ctx.beginPath();
      ctx.moveTo(root.x + 8, root.y);
      ctx.lineTo(root.x + 8 + (516 - root.x - 8) * lp, root.y);
      ctx.stroke();
      ctx.globalAlpha = lp;
      ctx.fillStyle = this.pen('faint');
      ctx.font = font(14);
      ctx.fillText('evaluated', 340, root.y - 8);
      ctx.globalAlpha = 1;
    }
    const oa = cl((t - 4.7) / 0.5);
    if (oa > 0) {
      ctx.globalAlpha = oa;
      ctx.fillStyle = this.pen('raised');
      ctx.fillRect(520, 40, 260, 170);
      const L = D.mini;
      const ln = (arr: number[][], pen: string, w: number) => {
        ctx.strokeStyle = this.pen(pen);
        ctx.lineWidth = w / s;
        ctx.beginPath();
        arr.forEach((a) => this.poly(ctx, a, 0, a.length / 2));
        ctx.stroke();
      };
      ln(L.far, 'dusk', 0.75);
      ln(L.mid, 'mist', 0.9);
      ln(L.near, 'ink', 1);
      ln(L.eddy, 'twi', 1);
      ln(L.dye, 'glow', 1.5);
      ctx.globalAlpha = 1;
    }
  }
}
