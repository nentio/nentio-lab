import { Choreography } from './choreography';
import type { Figure } from './figure';
import { FlowHeroFigure } from './figures/flow-hero';
import { InvariantFigure } from './figures/invariant';
import { LorenzFigure } from './figures/lorenz';
import { ParseFigure } from './figures/parse';
import { SearchFigure } from './figures/search';
import { WavesFigure } from './figures/waves';

const FIGURES: Record<string, new (root: HTMLElement) => Figure> = {
  flow: FlowHeroFigure,
  waves: WavesFigure,
  lorenz: LorenzFigure,
  search: SearchFigure,
  parse: ParseFigure,
  invariant: InvariantFigure,
};

function mountFigures(): void {
  for (const el of document.querySelectorAll<HTMLElement>('[data-fig]')) {
    const Ctor = FIGURES[el.dataset.fig ?? ''];
    if (!Ctor) continue;
    try {
      new Ctor(el).mount();
    } catch (err) {
      console.error(`Figure "${el.dataset.fig}" failed to start`, err);
    }
  }
}

function bindMenu(): void {
  const menu = document.getElementById('menu');
  const opener = document.querySelector<HTMLButtonElement>('[data-menu-open]');
  if (!menu || !opener) return;
  const closer = menu.querySelector<HTMLButtonElement>('[data-menu-close]');

  const setOpen = (open: boolean) => {
    menu.hidden = !open;
    opener.setAttribute('aria-expanded', String(open));
    document.documentElement.classList.toggle('no-scroll', open);
    (open ? closer : opener)?.focus();
  };

  opener.addEventListener('click', () => setOpen(true));
  closer?.addEventListener('click', () => setOpen(false));
  for (const a of menu.querySelectorAll('a')) a.addEventListener('click', () => setOpen(false));
  menu.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') setOpen(false);
  });
}

/** Mounted after the figures, so on each scroll frame they read the layout before it writes. */
function mountChoreography(): void {
  const root = document.querySelector<HTMLElement>('[data-scroll-root]');
  if (!root) return;
  try {
    new Choreography(root).mount();
  } catch (err) {
    console.error('Scroll choreography failed to start', err);
  }
}

bindMenu();
mountFigures();
mountChoreography();
