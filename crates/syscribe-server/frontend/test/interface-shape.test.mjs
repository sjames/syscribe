// `npm test` (GH #367): the lollipop and socket of a Component diagram's
// interface ports in `src/interface-shape.ts`. The literal values below are
// pinned identically by `vis::shape`'s Rust test
// (`interface_glyphs_are_a_ball_and_a_cup_facing_away_from_the_component`), so
// the editor and the static SVG export cannot drift apart. Bundled with the
// local esbuild into `test/.build/` (gitignored); no DOM needed.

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

const { interfaceGlyph } = await load('interface-shape.ts', 'interface-shape.mjs');

let scenarios = 0;
function scenario(name, fn) {
    fn();
    scenarios += 1;
    console.log(`  ok - ${name}`);
}

scenario('a provided interface is a ball in the outer half of the port box', () => {
    assert.deepEqual(interfaceGlyph('provided', 'west', 0, 0, 12), { ball: { cx: 3.5, cy: 6, r: 3.5 } });
    assert.deepEqual(interfaceGlyph('provided', 'east', 0, 0, 12), { ball: { cx: 8.5, cy: 6, r: 3.5 } });
});

scenario('a required interface is a cup on the outer edge, opening outward, on a stem', () => {
    assert.deepEqual(interfaceGlyph('required', 'west', 0, 0, 12), { cup: 'M 0,2 A 4,4 0 0 1 0,10', stem: 'M 6,6 L 4,6' });
    assert.deepEqual(interfaceGlyph('required', 'east', 10, 20, 12), { cup: 'M 22,30 A 4,4 0 0 1 22,22', stem: 'M 16,26 L 18,26' });
    assert.equal(interfaceGlyph('required', 'south', 0, 0, 12).cup, 'M 2,12 A 4,4 0 0 1 10,12');
});

scenario('any other port glyph is not an interface', () => {
    for (const g of ['in', 'out', 'inout', 'none']) {
        assert.equal(interfaceGlyph(g, 'west', 0, 0, 12), undefined, g);
    }
});

console.log(`interface-shape: ${scenarios} scenarios passed`);
