// Builds the Rust web runtime (crates/web) to WebAssembly and generates its JavaScript
// bindings into src/generated/web, where the page imports them. Runs before `astro dev`,
// `astro build` and `astro check`, and again in development whenever Rust sources change.
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const crates = `${root}crates`;
const target = 'wasm32-unknown-unknown';
const outDir = 'src/generated/web';

/**
 * @param {string} command
 * @param {string[]} args
 * @returns {Promise<void>}
 */
function run(command, args) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { cwd: root, stdio: 'inherit' });
    child.on('error', (error) => reject(new Error(`could not run ${command}: ${error.message}`)));
    child.on('exit', (status) => {
      if (status === 0) resolve();
      else reject(new Error(`${command} ${args.join(' ')} exited with status ${status}`));
    });
  });
}

export async function buildWasm() {
  await run('cargo', ['build', '--package', 'web', '--target', target, '--release']);
  await run('wasm-bindgen', [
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
      'astro:config:setup': async ({ command, logger }) => {
        if (command === 'preview') return;
        logger.info('building the WebAssembly runtime');
        await buildWasm();
      },
      'astro:server:setup': ({ server, logger }) => {
        // One save can fire several events (an editor writing a temporary file, then
        // renaming it); they are gathered into one build, and changes made during a build
        // lead to one more once it ends. The dev server keeps serving meanwhile.
        /** @type {ReturnType<typeof setTimeout> | undefined} */
        let timer;
        let building = false;
        let pending = false;
        const rebuild = async () => {
          if (building) {
            pending = true;
            return;
          }
          building = true;
          try {
            await buildWasm();
          } catch (error) {
            logger.error(error instanceof Error ? error.message : String(error));
          } finally {
            building = false;
          }
          if (pending) {
            pending = false;
            await rebuild();
          }
        };
        server.watcher.add(crates);
        server.watcher.on('all', (_event, file) => {
          if (!file.startsWith(crates) || !/\.(rs|toml)$/.test(file)) return;
          clearTimeout(timer);
          timer = setTimeout(rebuild, 150);
        });
      },
    },
  };
}
