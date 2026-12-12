// The web app's oracles: every `*.oracle.mjs` in this directory. Run them
// with `scripts/check.sh web-oracles` (or `npm run oracles` here, in
// crates/blyg-web, after `npm ci`).
import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    root: new URL('.', import.meta.url).pathname,
    include: ['**/*.oracle.mjs'],
    environment: 'node',
  },
});
