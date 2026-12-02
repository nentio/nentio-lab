/**
 * Site-wide motion state: follows the system's prefers-reduced-motion, live.
 * Everything that moves (figures, scroll choreography) reads `motion.on` and
 * subscribes so it can settle to a complete, still state when motion is reduced.
 */
type Listener = () => void;

const listeners = new Set<Listener>();
const query = typeof window !== 'undefined' && window.matchMedia ? window.matchMedia('(prefers-reduced-motion: reduce)') : null;

query?.addEventListener?.('change', () => listeners.forEach((fn) => fn()));

export const motion = {
  /** Whether motion plays for the visitor. */
  get on(): boolean {
    return !query?.matches;
  },
  subscribe(fn: Listener): () => void {
    listeners.add(fn);
    return () => listeners.delete(fn);
  },
};
