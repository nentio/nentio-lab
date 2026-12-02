import { Figure } from '../figure';

const cl = (x: number) => Math.min(1, Math.max(0, x));

/**
 * Two-source interference; a screen on the right records the bands.
 * Scroll-linked: the waves spread from their sources, then the screen's record appears.
 */
export class WavesFigure extends Figure {
  private ph = 0.35;
  private v = 0;
  /** How far the wavefronts have spread from the sources, in design units. */
  private reach = 1e9;
  private profA = 1;
  private target = 0;
  private autoEnd = 0;
  private closer = false;
  private prof: number[] = [];
  private peak: [number, number] = [0, 0];
  private hyp: number[][] = [];

  mount(): void {
    this.frameTime = 1 / 30;
    this.button('play')?.addEventListener('click', () => {
      this.take();
      this.reach = 1e9;
      this.profA = 1;
      if (this.target > 0) this.setPlaying(false);
      else this.setPlaying(true);
      this.autoEnd = 0;
      this.kick();
    });
    this.button('closer')?.addEventListener('click', () => {
      this.closer = !this.closer;
      const b = this.button('closer');
      if (b) {
        b.textContent = this.closer ? 'Hide where they cancel' : 'Show where they cancel';
        b.setAttribute('aria-pressed', String(this.closer));
      }
      this.draw();
    });
    this.start();
    this.init();
    this.scrubTick();
    this.draw();
  }

  applyP(p: number): void {
    // The scroll takes over from any playback that started while it could not scrub.
    if (this.target > 0 || this.v > 0) {
      this.setPlaying(false);
      this.autoEnd = 0;
      this.v = 0;
    }
    this.reach = 598 * cl(p / 0.7);
    this.ph = (0.35 + p * 2.2) % 1;
    this.profA = cl((p - 0.62) / 0.2);
  }

  finish(): void {
    this.reach = 1e9;
    this.profA = 1;
    this.draw();
  }

  private setPlaying(on: boolean): void {
    this.target = on ? 1 : 0;
    const b = this.button('play');
    if (b) b.textContent = on ? 'Pause the waves' : 'Play the waves';
  }

  wants(): boolean {
    return this.inView && this.pageVis && (this.target > 0 || this.v > 0.003);
  }

  onEnter(): void {
    if (this.entered) return;
    this.entered = true;
    if (this.scrubbing()) return;
    if (!this.allowed()) return;
    this.later(() => {
      if (this.dead || !this.allowed() || this.scrubbing()) return;
      this.setPlaying(true);
      this.autoEnd = performance.now() + 9000;
      this.kick();
    });
  }

  onMotionChange(): void {
    if (!this.allowed()) {
      this.setPlaying(false);
      this.autoEnd = 0;
    }
  }

  step(dt: number): void {
    if (this.autoEnd && performance.now() > this.autoEnd) {
      this.autoEnd = 0;
      this.setPlaying(false);
    }
    this.v += (this.target - this.v) * Math.min(1, dt * 1.4);
    if (this.reduce && this.target > 0) this.v = this.target;
    this.ph = (this.ph + (this.v * dt) / 2.4) % 1;
  }

  private init(): void {
    const lam = 22, sx = 110, s1 = 186, s2 = 294, scr = 668, prof: number[] = [];
    let best = 0, by = 240;
    for (let y = 0; y <= 480; y += 2) {
      const r1 = Math.hypot(scr - sx, y - s1), r2 = Math.hypot(scr - sx, y - s2);
      const I = Math.pow(Math.cos((Math.PI * (r2 - r1)) / lam), 2) * Math.exp(-Math.pow((y - 240) / 264, 2));
      prof.push(scr + 8 + I * 108, y);
      if (I > best) {
        best = I;
        by = y;
      }
    }
    this.prof = prof;
    this.peak = [scr + 8 + best * 108, by];
    const hyp: number[][] = [];
    for (let m = -5; m <= 4; m++) {
      const D = (m + 0.5) * lam, ah = Math.abs(D) / 2, bh = Math.sqrt(54 * 54 - ah * ah), pts: number[] = [];
      for (let x = 112; x <= scr - 16; x += 6) {
        const y = 240 - Math.sign(D) * ah * Math.sqrt(1 + Math.pow((x - sx) / bh, 2));
        if (y < -10 || y > 490) break;
        pts.push(x, y);
      }
      hyp.push(pts);
    }
    this.hyp = hyp;
  }

  draw(): void {
    if (!this.prof.length) return;
    const ctx = this.begin(800), s = this.s, lam = 22, sx = 110, scr = 668;
    ctx.save();
    ctx.beginPath();
    ctx.rect(0, 0, scr - 16, 480);
    ctx.clip();
    ctx.lineWidth = 0.9 / s;
    for (const [y, pn] of [[186, 'mist'], [294, 'twi']] as const) {
      ctx.strokeStyle = this.pen(pn);
      ctx.beginPath();
      for (let k = 0; k < 46; k++) {
        const r = (k + this.ph) * lam;
        if (r > this.reach) break;
        if (r < 2) continue;
        ctx.moveTo(sx + r, y);
        ctx.arc(sx, y, r, 0, Math.PI * 2);
      }
      ctx.stroke();
    }
    if (this.closer) {
      ctx.setLineDash([2 / s, 4 / s]);
      ctx.strokeStyle = this.pen('ink');
      ctx.lineWidth = 0.9 / s;
      ctx.beginPath();
      this.hyp.forEach((h) => this.poly(ctx, h, 0, h.length / 2));
      ctx.stroke();
      ctx.setLineDash([]);
    }
    ctx.restore();
    ctx.fillStyle = this.pen('ink');
    ctx.fillRect(sx - 3, 183, 6, 6);
    ctx.fillRect(sx - 3, 291, 6, 6);
    ctx.fillStyle = this.pen('deep');
    ctx.fillRect(scr, 0, 132, 480);
    ctx.globalAlpha = this.profA;
    ctx.strokeStyle = this.pen('ink');
    ctx.lineWidth = 1.25 / s;
    ctx.beginPath();
    this.poly(ctx, this.prof, 0, this.prof.length / 2);
    ctx.stroke();
    ctx.fillStyle = this.pen('glow');
    ctx.fillRect(this.peak[0] - 3.5, this.peak[1] - 3.5, 7, 7);
    ctx.globalAlpha = 1;
  }
}
