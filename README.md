# Nentio Lab

The website of Nentio Lab: a static site built with [Astro](https://astro.build), whose
drawings, animation and scroll choreography are written in Rust and run as WebAssembly.

The design is the "Nentio Lab — Archetype 002" design canvas (refined homepage, with the
scroll choreography; the Projects page is its "P1 · Directory" option); it is the reference
for layout, type, content and motion.

## Layout

| Path | What it is |
| --- | --- |
| `src/` | The pages: markup, styles, fonts, and the script that loads the runtime. The projects the Projects page lists are in `src/data/projects.ts`. |
| `crates/engine` | Platform-independent Rust, with no dependencies: the flow field and contours behind the opening, the four illustrations, the closed curve, the letters' motion, and the thread's routing. It produces drawing commands and numbers, never touches a browser, and is tested natively. |
| `crates/web` | The browser runtime: reads the layout, listens to the browser, schedules frames, and replays the engine's drawings onto canvases. |
| `integrations/wasm.mjs` | An Astro integration that compiles `crates/web` to WebAssembly and generates its bindings into `src/generated/web` before `dev`, `build` and `check`, and again whenever Rust sources change during `dev`. |
| `tests/` | Browser tests, run against the production build. |

### How it runs

- The page is complete without JavaScript: the statement, every section and every link are
  plain HTML and CSS. Canvases keep their space so nothing shifts when the runtime starts.
- The runtime starts when the module loads. Events only record what changed and request a
  frame; one `requestAnimationFrame` loop reads layout first, then draws, and stops itself
  when nothing is moving. Clocks advance by elapsed time, capped at 100 ms a step.
- Work stops for anything off screen (`IntersectionObserver`) and for a hidden tab.
  Canvases follow their CSS size and the device pixel ratio (capped at 2) through
  `ResizeObserver`.
- Motion follows `prefers-reduced-motion`. With reduced motion, or on a page that cannot
  scroll, everything is shown complete and still, as the design specifies.
- If the runtime fails to load, or a part of it fails to start, it says so in the console
  and the page stays as it is.

## Requirements

- Rust, as pinned in `rust-toolchain.toml` (with the `wasm32-unknown-unknown` target;
  `rustup` installs it on first use).
- `wasm-bindgen` CLI, the same version as the `wasm-bindgen` crate:
  `cargo install wasm-bindgen-cli --version 0.2.130 --locked`.
- Node.js 22.23.4 or later, and pnpm.

## Commands

| Command | What it does |
| --- | --- |
| `pnpm install` | Installs the JavaScript dependencies. |
| `pnpm dev` | Builds the runtime and serves the site at `localhost:4321`, rebuilding on changes. |
| `pnpm build` | Builds the runtime and the site into `dist/`. |
| `pnpm preview` | Serves `dist/`. |
| `pnpm astro check` | Type-checks the Astro and TypeScript sources. |
| `pnpm exec playwright test` | Runs the browser tests against `dist/` (build first) in Chromium, Firefox and WebKit; `pnpm exec playwright install` fetches the browsers. |
| `cargo test --workspace` | Runs the engine's tests natively. |
| `cargo fmt --all -- --check` | Checks formatting. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lints natively. |
| `cargo clippy -p web --target wasm32-unknown-unknown -- -D warnings` | Lints the runtime for its real target. |
| `cargo deny check` | Checks dependencies for advisories, licences and sources (`deny.toml`). |

CI (`.github/workflows/ci.yml`) runs all of these on every pull request.

## Deploying

`.github/workflows/deploy.yml` builds and publishes the site to GitHub Pages on every push
to `main`. In the repository settings, set Pages to deploy from GitHub Actions. The
workflow passes the origin and base path that Pages reports to the build as `SITE_ORIGIN`
and `SITE_BASE_PATH`, so the site works both at a project path and on a custom domain.

The page sets a Content Security Policy that allows only its own files (and
`wasm-unsafe-eval`, which WebAssembly needs). Nothing is loaded from elsewhere: no fonts,
scripts, analytics or other services.

## Dependencies

| Dependency | Why |
| --- | --- |
| `wasm-bindgen`, `js-sys`, `web-sys` | The standard bindings between Rust and the browser. `web-sys` is limited to the APIs used. |
| `astro` | Builds the static site. |
| `@astrojs/check`, `typescript`, `@types/node` | `astro check`. TypeScript stays on 6: `astro check` does not support 7. |
| `@playwright/test` | Browser tests. |

Fonts (Newsreader, Public Sans, IBM Plex Mono) are served from the site under the SIL Open
Font License; see `src/fonts/README.md`.
