// Loads the WebAssembly runtime, which starts itself once instantiated. The page is
// complete without it, so a failure to load (an old browser, a blocked request) is
// reported and otherwise leaves the page as it is.
import init from '../generated/web/web.js';

init().catch((error: unknown) => {
  console.warn('nentio: the interactive runtime did not start', error);
});
