// @ts-check
import { defineConfig } from 'astro/config';
import wasm from './integrations/wasm.mjs';

// On GitHub Pages the site is served from the repository's path. The deploy workflow
// passes the origin and base path that Pages reports; locally the site is served at /.
const site = process.env.SITE_ORIGIN;
const base = process.env.SITE_BASE_PATH || '/';

export default defineConfig({
  site,
  base,
  integrations: [wasm()],
  build: {
    // Stylesheets stay external so the content security policy needs no inline styles.
    inlineStylesheets: 'never',
  },
  devToolbar: { enabled: false },
});
