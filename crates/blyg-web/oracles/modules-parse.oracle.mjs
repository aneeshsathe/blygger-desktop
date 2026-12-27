// Every page module in www/ parses as an ES module.
//
// A module that fails to parse stops the whole app at "Loading Burrow…":
// the browser refuses the import graph, so nothing runs. 0.39.0 shipped that
// way (`web-reading.js` declared `bgBusy` twice), and no oracle noticed,
// because each oracle imports only the module it judges, and Rust tests
// never load the JS. This checks every module the way the browser reads it:
// `node --check` with the source as a module.

import { describe, expect, test } from 'vitest';
import { spawnSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';

const WWW = fileURLToPath(new URL('../www/', import.meta.url));
const modules = readdirSync(WWW).filter((f) => f.endsWith('.js'));

/** The parse error `node --check` gives for `src` read as a module, or ''. */
function parseError(src) {
  const r = spawnSync(process.execPath, ['--input-type=module', '--check'], {
    input: src,
    encoding: 'utf8',
  });
  return r.status === 0 ? '' : (r.stderr || 'parse failed').trim();
}

describe('every www module parses as an ES module', () => {
  test('there are modules to check', () => {
    expect(modules.length).toBeGreaterThan(5);
  });
  for (const f of modules) {
    test(f, () => {
      expect(parseError(readFileSync(join(WWW, f), 'utf8'))).toBe('');
    });
  }
  test('the check catches 0.39.0\'s duplicate declaration', () => {
    expect(parseError('let bgBusy = false;\nconst bgBusy = new Set();\n')).toMatch(
      /already been declared/,
    );
  });
});
