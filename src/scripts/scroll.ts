/**
 * One passive scroll/resize listener and at most one animation frame per scroll
 * for everything on the page that is a function of scroll position.
 * Subscribers run in the order they subscribed.
 */
type Listener = () => void;

const listeners = new Set<Listener>();
let raf = 0;
let bound = false;

const run = () => {
  raf = 0;
  // One failing subscriber must not stop the others (or the page's other scroll-linked drawings).
  listeners.forEach((fn) => {
    try {
      fn();
    } catch (err) {
      console.error(err);
    }
  });
};

/** Ask for a scroll frame, e.g. after layout or motion preference changes. */
export function requestScrollFrame(): void {
  if (!raf) raf = requestAnimationFrame(run);
}

export function onScrollFrame(fn: Listener): () => void {
  listeners.add(fn);
  if (!bound) {
    bound = true;
    window.addEventListener('scroll', requestScrollFrame, { passive: true });
    window.addEventListener('resize', requestScrollFrame);
  }
  return () => listeners.delete(fn);
}

/** A page shorter than the view has nothing to travel through: scroll-linked drawings show complete. */
export const canScroll = (): boolean => document.documentElement.scrollHeight > window.innerHeight + 4;

export const clamp01 = (x: number): number => Math.min(1, Math.max(0, x));

/** Smoothstep on [0, 1]. */
export const ease = (x: number): number => {
  const t = clamp01(x);
  return t * t * (3 - 2 * t);
};
