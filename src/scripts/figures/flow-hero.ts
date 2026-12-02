import { Figure } from '../figure';

/** Flow geometry in design units. Desktop is 1440×800; phone is drawn transposed (760×390, shown 390 wide). */
interface Mode {
  W: number; H: number; cx: number; cy: number; a: number; b: number;
  step: number; res: number; G: number; sp: number; iv: number; d0: number; dw: number;
  R0: number; c2: number; lnR0: number;
}

interface Vortex { x: number; y: number; g: number; zr: number; zi: number; ir: number; ii: number; lnz: number }

interface CharPos { x: number; y: number; w: number; h: number; word: number; line: number; cx: number; cy: number; along: number }

interface Layout { chars: CharPos[]; minA: number; maxA: number; mid: number }

type Buckets = Record<'far' | 'mid' | 'near' | 'eddy' | 'glow', number[]>;

const DESKTOP = { W: 1440, H: 800, cx: 604, cy: 400, a: 540, b: 190, step: 14, res: 6, G: 38, sp: 12, iv: 6, d0: 64, dw: 1440 };
const PHONE = { W: 760, H: 390, cx: 300, cy: 195, a: 200, b: 160, step: 12, res: 6, G: 22, sp: 9, iv: 6, d0: 44, dw: 390 };

const hex = (c: string): [number, number, number] | null => {
  const m = /^#?([0-9a-f]{6})$/i.exec(c.trim());
  if (!m) return null;
  const n = parseInt(m[1]!, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};
const sm = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/**
 * The opening: flow past an elliptical body, streamlines drawn as contours of the
 * stream function, with vortices shed downstream. The statement's letters ride
 * the same swells as the flow.
 */
export class FlowHeroFigure extends Figure {
  private T = 60;
  private t0 = 0;
  private entering = false;
  private ran = false;
  private vert = false;
  private M: Mode | null = null;
  private nx = 0;
  private ny = 0;
  private N = 0;
  private P = new Float64Array(0);
  private Q = new Float64Array(0);
  private ZR = new Float64Array(0);
  private ZI = new Float64Array(0);
  private IN = new Uint8Array(0);
  private ps = new Float64Array(0);
  private B: Buckets = { far: [], mid: [], near: [], eddy: [], glow: [] };
  private cpos: Layout | null = null;

  private ty!: HTMLElement;
  private base!: HTMLElement;
  private vis!: HTMLElement;
  private cEls: HTMLElement[] = [];
  private brM: HTMLElement[] = [];
  private brD: HTMLElement | null = null;

  mount(): void {
    const ty = this.root.querySelector<HTMLElement>('h1');
    const base = this.root.querySelector<HTMLElement>('[data-base]');
    const vis = this.root.querySelector<HTMLElement>('[data-vis]');
    if (!ty || !base || !vis) return;
    this.ty = ty;
    this.base = base;
    this.vis = vis;
    this.cEls = Array.from(vis.children) as HTMLElement[];
    this.brM = Array.from(base.querySelectorAll<HTMLElement>('[data-br="m"]'));
    this.brD = base.querySelector<HTMLElement>('[data-br="d"]');

    this.frameTime = 0.05;
    this.t0 = performance.now();
    this.start();
    this.entering = this.allowed();
    this.init();
    this.draw();
    this.kick();
    document.fonts?.ready.then(() => {
      if (this.dead) return;
      this.measure();
      this.draw();
    });
  }

  wants(): boolean {
    return this.inView && this.pageVis && this.allowed();
  }

  onResize(): void {
    if ((this.cw < 980) !== this.vert) this.init();
    else this.measure();
  }

  onMotionChange(): void {
    if (this.allowed()) this.ran = true;
  }

  step(dt: number): void {
    this.T += dt;
    this.ran = true;
  }

  private applyMode(): void {
    const v = this.vert, h = this.ty.style;
    if (v) Object.assign(h, { left: '15.4%', top: '30.6%', width: '69.2%', fontSize: '40px', lineHeight: '44px', letterSpacing: '-0.01em' });
    else Object.assign(h, { left: '192px', top: '306px', width: '860px', fontSize: '88px', lineHeight: '92px', letterSpacing: '-0.018em' });
    for (const br of this.brM) br.style.display = v ? 'inline' : 'none';
    if (this.brD) this.brD.style.display = v ? 'none' : 'inline';
  }

  /** Measure each glyph of the statement and pin its animated twin on top of it. */
  private measure(): void {
    const h = this.ty, base = this.base, M = this.M;
    if (!h || !base || !M || !document.createRange) return;
    const hr = h.getBoundingClientRect(), k = (h.offsetWidth ? hr.width / h.offsetWidth : 1) || 1;
    const rg = document.createRange(), tw = document.createTreeWalker(base, NodeFilter.SHOW_TEXT);
    const out: CharPos[] = [];
    let word = 0, prevSpace = false;
    while (tw.nextNode()) {
      const tn = tw.currentNode as Text, str = tn.nodeValue ?? '';
      for (let i = 0; i < str.length; i++) {
        if (/\s/.test(str[i]!)) {
          prevSpace = true;
          continue;
        }
        if (prevSpace && out.length) word += 1;
        prevSpace = false;
        rg.setStart(tn, i);
        rg.setEnd(tn, i + 1);
        const r = rg.getBoundingClientRect();
        out.push({ x: (r.left - hr.left) / k, y: (r.top - hr.top) / k, w: r.width / k, h: r.height / k, word, line: 0, cx: 0, cy: 0, along: 0 });
      }
      prevSpace = true;
    }
    if (out.length !== this.cEls.length || !out.length) return;
    const ys = Array.from(new Set(out.map((p) => Math.round(p.y)))).sort((a, b) => a - b);
    let minA = 1e9, maxA = -1e9;
    out.forEach((p, i) => {
      p.line = ys.indexOf(Math.round(p.y));
      p.cx = p.x + p.w / 2;
      p.cy = p.y + p.h / 2;
      p.along = this.vert ? p.cy : p.cx;
      minA = Math.min(minA, p.along);
      maxA = Math.max(maxA, p.along);
      const el = this.cEls[i];
      if (el) {
        el.style.left = p.cx.toFixed(2) + 'px';
        el.style.top = p.y.toFixed(2) + 'px';
        el.style.lineHeight = p.h.toFixed(2) + 'px';
      }
    });
    const br = base.getBoundingClientRect(), bw = br.width / k, bh = br.height / k;
    const s = (this.cw || M.dw) / M.dw;
    const cx = (this.vert ? M.cy : M.cx) * s, cy = (this.vert ? M.cx : M.cy) * s;
    h.style.left = (cx - bw / 2).toFixed(1) + 'px';
    h.style.top = (cy - bh / 2).toFixed(1) + 'px';
    this.cpos = { chars: out, minA, maxA, mid: bw / 2 };
  }

  /** Show the animated letters only once they are positioned and motion has been allowed. */
  private layers(): boolean {
    const show = !!this.cpos && (this.allowed() || this.ran);
    this.vis.style.visibility = show ? 'visible' : 'hidden';
    this.base.style.color = show ? 'transparent' : '';
    return show;
  }

  private typo(): void {
    if (!this.layers() || !this.cpos || !this.M) return;
    const L = this.cpos, P = L.chars, els = this.cEls, M = this.M, T = this.T, v = this.vert;
    const te = (performance.now() - this.t0) / 1000;
    if (!this.wants() || te > 4.5) this.entering = false;
    const sig = v ? 50 : 130, tau = 7, A0 = L.minA - 2 * sig, A1 = L.maxA + 0.5 * sig;
    const amp = 0.75 + 0.25 * Math.sin((2 * Math.PI * T) / 47);
    const swells: [number, number][] = [];
    for (let k = Math.floor((T - 2) / M.iv); k <= Math.ceil((T + tau) / M.iv); k++) {
      const tk = k * M.iv;
      if (T < tk - tau || T > tk + 2) continue;
      swells.push([A0 + ((A1 - A0) * (T - (tk - tau))) / tau, ((k % 2) + 2) % 2 ? 1 : -1]);
    }
    const ink = hex(this.pen('ink')) ?? [238, 236, 231], glow = hex(this.pen('glow')) ?? [228, 184, 164];
    for (let i = 0; i < els.length; i++) {
      const el = els[i], p = P[i];
      if (!el || !p) continue;
      const across = v ? (p.cx < L.mid ? -1 : 1) : p.line === 0 ? -1 : 1;
      let sw = 0, pw = 0;
      for (const q of swells) {
        const d = (p.along - q[0]) / sig, f = q[1] * across > 0 ? 1 : 0.3, g = Math.exp(-d * d);
        sw += g * f;
        pw += -2 * d * g * f;
      }
      const n1 = Math.sin((2 * Math.PI * T) / 11.3 + 1.7 * i);
      const n2 = Math.sin((2 * Math.PI * T) / 17.9 + 2.3 * i + 1);
      const n3 = Math.sin((2 * Math.PI * T) / 13.1 + 0.9 * i + 2);
      const lam = Math.min(1, Math.max(0, amp * sw + (0.08 * (n1 + 1)) / 2));
      let e = 1;
      if (this.entering) {
        const d = 0.25 + (v ? 0.3 : 0.35) * p.line + 0.09 * p.word;
        const x = Math.min(1, Math.max(0, (te - d) / 1.4));
        e = 1 - Math.pow(1 - x, 3);
      }
      const shift = amp * pw * 1.9, dy = (-3 * lam + 0.4 * n2) / 88 + (1 - e) * 0.11;
      const dx = v ? (0.5 * n3) / 88 : (0.5 * n3 + shift) / 88, dyw = v ? shift / 88 : 0;
      el.style.opacity = e < 1 ? e.toFixed(3) : '';
      el.style.transform = `translate(-50%, 0) translate(${dx.toFixed(4)}em, ${(dy + dyw).toFixed(4)}em) rotate(${(0.6 * lam).toFixed(3)}deg)`;
      el.style.fontVariationSettings = `'wght' ${(340 + 120 * lam).toFixed(1)}, 'opsz' ${(72 - 30 * lam).toFixed(1)}`;
      const m = 0.3 * lam;
      el.style.color = `rgb(${Math.round(ink[0] + (glow[0] - ink[0]) * m)},${Math.round(ink[1] + (glow[1] - ink[1]) * m)},${Math.round(ink[2] + (glow[2] - ink[2]) * m)})`;
    }
  }

  private init(): void {
    const vert = (this.cw || 1440) < 980;
    this.vert = vert;
    const g = vert ? PHONE : DESKTOP;
    const R0 = (g.a + g.b) / 2;
    const M: Mode = { ...g, R0, c2: R0 * (g.a - R0), lnR0: Math.log(R0) };
    this.M = M;
    const nx = Math.ceil(M.W / M.res) + 3, ny = Math.ceil(M.H / M.res) + 3, n = nx * ny;
    this.nx = nx;
    this.ny = ny;
    this.N = n;
    this.P = new Float64Array(n);
    this.Q = new Float64Array(n);
    this.ZR = new Float64Array(n);
    this.ZI = new Float64Array(n);
    this.IN = new Uint8Array(n);
    this.ps = new Float64Array(n);
    const R2 = M.R0 * M.R0;
    for (let j = 0; j < ny; j++) {
      for (let i = 0; i < nx; i++) {
        const id = j * nx + i, x = (i - 1) * M.res, y = (j - 1) * M.res;
        const [zr, zi] = this.zeta(x, y), d = zr * zr + zi * zi;
        this.ZR[id] = zr;
        this.ZI[id] = zi;
        this.P[id] = zi - (R2 * zi) / d;
        this.Q[id] = -zr + (R2 * zr) / d;
        const ex = (x - M.cx) / M.a, ey = (y - M.cy) / M.b;
        this.IN[id] = ex * ex + ey * ey < 1 ? 1 : 0;
      }
    }
    this.applyMode();
    this.measure();
  }

  /** Inverse Joukowski map: physical plane → circle plane. */
  private zeta(x: number, y: number): [number, number] {
    const M = this.M!, zr = x - M.cx, zi = y - M.cy;
    const wr = zr * zr - zi * zi - 4 * M.c2, wi = 2 * zr * zi;
    const m = Math.hypot(wr, wi);
    const sr = Math.sqrt(Math.max(0, (m + wr) / 2));
    let si = Math.sqrt(Math.max(0, (m - wr) / 2));
    if (wi < 0) si = -si;
    const r1 = (zr + sr) / 2, i1 = (zi + si) / 2, r2 = (zr - sr) / 2, i2 = (zi - si) / 2;
    return r1 * r1 + i1 * i1 >= r2 * r2 + i2 * i2 ? [r1, i1] : [r2, i2];
  }

  private vortices(T: number): Vortex[] {
    const M = this.M!, x0 = M.cx + M.a + 22, xEnd = M.W + 60, life = (xEnd - x0) / M.sp, out: Vortex[] = [];
    for (let k = Math.ceil((T - life) / M.iv); k <= Math.floor(T / M.iv); k++) {
      const age = T - k * M.iv;
      if (age < 0) continue;
      const x = x0 + M.sp * age;
      if (x > xEnd) continue;
      const side = ((k % 2) + 2) % 2 ? 1 : -1;
      const y = M.cy + side * M.d0 * (1 + (0.45 * (x - x0)) / 300) + 3 * Math.sin(0.5 * T + k * 1.7);
      const g = M.G * side * sm(0, 3.5, age) * (1 - sm(M.W - 160, M.W + 40, x));
      if (Math.abs(g) < 0.05) continue;
      const [zr, zi] = this.zeta(x, y), d = zr * zr + zi * zi, q = (M.R0 * M.R0) / d;
      out.push({ x, y, g, zr, zi, ir: zr * q, ii: zi * q, lnz: 0.5 * Math.log(d) });
    }
    return out;
  }

  draw(): void {
    const M = this.M;
    if (!M) return;
    const cv = this.cv, ctx = cv.getContext('2d')!;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, cv.width, cv.height);
    const s = (this.cw || M.dw) / M.dw, k = this.dpr * s;
    if (this.vert) ctx.setTransform(0, k, k, 0, 0, 0);
    else ctx.setTransform(k, 0, 0, k, 0, 0);
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    const T = this.T;
    const al = 0.022 * Math.sin((2 * Math.PI * T) / 37) + 0.011 * Math.sin((2 * Math.PI * T) / 23 + 1);
    const ca = Math.cos(al), sa = Math.sin(al), vs = this.vortices(T);
    let psiB = 0;
    for (const v of vs) psiB += v.g * (v.lnz - M.lnR0);
    const { P, Q, ZR, ZI, IN, ps } = this, n = this.N, nv = vs.length;
    for (let i = 0; i < n; i++) {
      if (IN[i]) {
        ps[i] = psiB;
        continue;
      }
      let v = P[i]! * ca + Q[i]! * sa;
      const zr = ZR[i]!, zi = ZI[i]!;
      for (let q = 0; q < nv; q++) {
        const o = vs[q]!, dr = zr - o.zr, di = zi - o.zi, er = zr - o.ir, ei = zi - o.ii;
        v += o.g * 0.5 * Math.log((dr * dr + di * di + 1e-6) / (er * er + ei * ei + 1e-6));
      }
      ps[i] = v;
    }
    const B = this.B;
    B.far.length = B.mid.length = B.near.length = B.eddy.length = B.glow.length = 0;
    const nx = this.nx, ny = this.ny, res = M.res, st = M.step;
    const ed2 = M.d0 * 0.85 * (M.d0 * 0.85), cr = this.vert ? 10 : 15, cr2 = cr * cr;
    for (let j = 0; j < ny - 1; j++) {
      for (let i = 0; i < nx - 1; i++) {
        const a0 = j * nx + i, v0 = ps[a0]!, v1 = ps[a0 + 1]!, v3 = ps[a0 + nx]!, v2 = ps[a0 + nx + 1]!;
        const mn = Math.min(v0, v1, v2, v3), mx = Math.max(v0, v1, v2, v3);
        const k0 = Math.ceil((mn - psiB) / st - 0.5), k1 = Math.floor((mx - psiB) / st - 0.5);
        if (k1 < k0) continue;
        const x = (i - 1) * res, y = (j - 1) * res;
        let eddy = false, core = false;
        for (let q = 0; q < nv; q++) {
          const o = vs[q]!, dx = x + res / 2 - o.x, dy = y + res / 2 - o.y, d2 = dx * dx + dy * dy;
          if (d2 < cr2) {
            core = true;
            break;
          }
          if (Math.abs(o.g) > 0.35 * M.G && d2 < ed2) eddy = true;
        }
        if (core) continue;
        for (let kk = k0; kk <= k1; kk++) {
          const L = psiB + (kk + 0.5) * st, p: number[] = [];
          if ((v0 - L) * (v1 - L) < 0) p.push(x + (res * (L - v0)) / (v1 - v0), y);
          if ((v1 - L) * (v2 - L) < 0) p.push(x + res, y + (res * (L - v1)) / (v2 - v1));
          if ((v3 - L) * (v2 - L) < 0) p.push(x + (res * (L - v3)) / (v2 - v3), y + res);
          if ((v0 - L) * (v3 - L) < 0) p.push(x, y + (res * (L - v0)) / (v3 - v0));
          if (p.length < 4) continue;
          const ak = Math.abs(kk + 0.5);
          const bucket = kk === 0 ? B.glow : eddy ? B.eddy : ak <= 4.5 ? B.near : ak <= 13 ? B.mid : B.far;
          bucket.push(p[0]!, p[1]!, p[2]!, p[3]!);
          if (p.length === 8) bucket.push(p[4]!, p[5]!, p[6]!, p[7]!);
        }
      }
    }
    const strokeB = (arr: number[], pen: string, w: number) => {
      if (!arr.length) return;
      ctx.strokeStyle = this.pen(pen);
      ctx.lineWidth = w / s;
      ctx.beginPath();
      for (let i = 0; i < arr.length; i += 4) {
        ctx.moveTo(arr[i]!, arr[i + 1]!);
        ctx.lineTo(arr[i + 2]!, arr[i + 3]!);
      }
      ctx.stroke();
    };
    strokeB(B.far, 'dusk', 0.75);
    strokeB(B.mid, 'mist', 0.9);
    strokeB(B.near, 'ink', 1);
    strokeB(B.eddy, 'twi', 1);
    strokeB(B.glow, 'glow', 1.6);
    this.typo();
  }
}
