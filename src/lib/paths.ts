// The site may be served below a path (a GitHub Pages project site), given at build time as
// Astro's base. Links to the site's own pages and files are written from it.
const base = import.meta.env.BASE_URL.replace(/\/$/, '');

/** The address of one of the site's own pages or files, from its path below the site root. */
export function sitePath(path: string): string {
  return `${base}/${path.replace(/^\//, '')}`;
}
