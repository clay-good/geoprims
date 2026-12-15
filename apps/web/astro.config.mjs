import { defineConfig } from 'astro/config';
import svelte from '@astrojs/svelte';
import { inlineMessages } from './scripts/inline-messages.mjs';

// Static output only: every route is built ahead of time (build-web-experience W1).
export default defineConfig({
  site: 'https://geoprims.com',
  output: 'static',
  trailingSlash: 'always',
  // The interface's words are written into each component from the message
  // catalog before it compiles (scripts/inline-messages.mjs).
  integrations: [svelte({ preprocess: [inlineMessages()] })],
  build: { format: 'directory', inlineStylesheets: 'never' },
  vite: {
    server: { fs: { allow: ['../..'] } },
    worker: { format: 'es' },
  },
});
