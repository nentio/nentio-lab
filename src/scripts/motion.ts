/**
 * Site-wide motion preference.
 * "auto" follows prefers-reduced-motion; the visitor can force "on" or "off".
 */
export type MotionPref = 'auto' | 'on' | 'off';

type Listener = () => void;

const listeners = new Set<Listener>();
let pref: MotionPref = 'auto';

export const reducedMotion = (): boolean =>
  typeof window !== 'undefined' && !!window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;

export const motion = {
  get pref(): MotionPref {
    return pref;
  },
  /** Whether motion is currently playing for the visitor. */
  get on(): boolean {
    return pref === 'on' || (pref === 'auto' && !reducedMotion());
  },
  set(next: MotionPref): void {
    if (next === pref) return;
    pref = next;
    listeners.forEach((fn) => fn());
  },
  toggle(): void {
    this.set(this.on ? 'off' : 'on');
  },
  subscribe(fn: Listener): () => void {
    listeners.add(fn);
    return () => listeners.delete(fn);
  },
};

/** Wire every [data-motion-toggle] button to the store and keep its label in sync. */
export function bindMotionButtons(root: ParentNode = document): void {
  const buttons = Array.from(root.querySelectorAll<HTMLButtonElement>('[data-motion-toggle]'));
  const sync = () => {
    const on = motion.on;
    for (const b of buttons) {
      const label = b.querySelector<HTMLElement>('[data-motion-label]') ?? b;
      label.textContent = on ? 'Pause motion' : 'Play motion';
      const icon = b.querySelector<HTMLElement>('.mi');
      if (icon) icon.className = 'mi ' + (on ? 'pause' : 'play');
    }
  };
  for (const b of buttons) b.addEventListener('click', () => motion.toggle());
  motion.subscribe(sync);
  sync();
}
