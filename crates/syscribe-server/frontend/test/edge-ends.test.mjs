// `npm test` (GH #366): where the text at each end of an edge (a Class
// diagram's multiplicities) is written, in `src/edge-ends.ts`. The literal
// values below are pinned identically by `vis::shape`'s Rust test
// (`an_end_label_sits_beside_the_end_of_the_route`), so the editor and the
// static SVG export cannot drift apart. Bundled with the local esbuild into
// `test/.build/` (gitignored); no DOM needed.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import path from 'node:path';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '..');

async function load(entry, out) {
    const outfile = path.join(here, '.build', out);
    execFileSync(
        path.join(root, 'node_modules', '.bin', 'esbuild'),
        [path.join(root, 'src', entry), '--bundle', '--format=esm', '--platform=node', '--log-level=warning', `--outfile=${outfile}`],
        { stdio: 'inherit' },
    );
    return import(pathToFileURL(outfile).href);
}

const { endLabel } = await load('edge-ends.ts', 'edge-ends.mjs');

let scenarios = 0;
function scenario(name, fn) {
    fn();
    scenarios += 1;
    console.log(`  ok - ${name}`);
}

const p = (x, y) => ({ x, y });

scenario('on a horizontal segment the text sits above the line, running away from the shape', () => {
    assert.deepEqual(endLabel(p(10, 20), p(100, 20)), { x: 18, y: 14, anchor: 'start' });
    assert.deepEqual(endLabel(p(100, 20), p(10, 25)), { x: 92, y: 14, anchor: 'end' });
});

scenario('on a vertical segment the text sits right of the line, clear of the end decoration', () => {
    assert.deepEqual(endLabel(p(50, 40), p(52, 140)), { x: 56, y: 58, anchor: 'start' });
    assert.deepEqual(endLabel(p(50, 140), p(50, 40)), { x: 56, y: 132, anchor: 'start' });
});

scenario('a degenerate segment counts as horizontal and rightward', () => {
    assert.deepEqual(endLabel(p(1.5, 2.25), p(1.5, 2.25)), { x: 9.5, y: -3.75, anchor: 'start' });
});

console.log(`edge-ends: ${scenarios} scenarios passed`);
