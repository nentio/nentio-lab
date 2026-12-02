// Builds the Rust web runtime (crates/web) to WebAssembly and generates its JavaScript
// bindings into src/generated/web, where the page imports them. Runs before `astro dev`,
// `astro build` and `astro check`, and again in development whenever Rust sources change.
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const target = 'wasm32-unknown-unknown';
const outDir = 'src/generated/web';

/**
 * @param {string} command
 * @param {string[]} args
 */
function run(command, args) {
  const result = spawnSync(command, args, { cwd: root, stdio: 'inherit' });
  if (result.error) {
    throw new Error(`could not run ${command}: ${result.error.message}`);
  }
  if (result.status !== 0) {
    throw new Error(`${command} ${args.join(' ')} exited with status ${result.status}`);
  }
}

export function buildWasm() {
  run('cargo', ['build', '--package', 'web', '--target', target, '--release']);
  run('wasm-bindgen', [
    '--target',
    'web',
    '--out-dir',
    outDir,
    `target/${target}/release/web.wasm`,
  ]);
}

/** @returns {import('astro').AstroIntegration} */
export default function wasm() {
  return {
    name: 'nentio:wasm',
    hooks: {
      'astro:config:setup': ({ command, logger }) => {
        if (command === 'preview') return;
        logger.info('building the WebAssembly runtime');
        buildWasm();
      },
      'astro:server:setup': ({ server, logger }) => {
        server.watcher.add(`${root}crates`);
        server.watcher.on('all', (_event, file) => {
          if (!file.startsWith(`${root}crates`) || !/\.(rs|toml)$/.test(file)) return;
          try {
            buildWasm();
          } catch (error) {
            logger.error(error instanceof Error ? error.message : String(error));
          }
        });
      },
    },
  };
}
