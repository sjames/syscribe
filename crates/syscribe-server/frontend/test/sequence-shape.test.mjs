// `npm test` (GH #365): the operand divider of a sequence diagram's combined
// fragment in `src/sequence-shape.ts`. The literal values below are pinned
// identically by `vis::shape`'s Rust test
// (`an_operand_divider_is_a_dashed_line_across_the_operands_top`), so the
// editor and the static SVG export cannot drift apart. Bundled with the local
// esbuild into `test/.build/` (gitignored); no DOM needed.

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

const { operandDivider, OPERAND_DASH, isMessageKind } = await load('sequence-shape.ts', 'sequence-shape.mjs');

let scenarios = 0;
function scenario(name, fn) {
    fn();
    scenarios += 1;
    console.log(`  ok - ${name}`);
}

scenario('an operand divider is a dashed line across the top of the operand', () => {
    assert.equal(operandDivider(0, 0, 240), 'M 0,0 L 240,0');
    assert.equal(operandDivider(10.5, 20, 99.25), 'M 10.5,20 L 109.75,20');
    assert.equal(OPERAND_DASH, '5,4');
});

scenario('calls, asynchronous calls and returns are routed as messages', () => {
    for (const k of ['message', 'asyncMessage', 'return']) {
        assert.equal(isMessageKind(k), true, k);
    }
    for (const k of ['flow', 'succession', undefined]) {
        assert.equal(isMessageKind(k), false, String(k));
    }
});

console.log(`sequence-shape: ${scenarios} scenarios passed`);
