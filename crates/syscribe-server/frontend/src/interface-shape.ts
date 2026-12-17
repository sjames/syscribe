// The lollipop and socket of a Component diagram's interface port (GH #367).
// A pure function of the port's glyph, the side of its component it sits on and
// its box — no sprotty, no DOM — so `test/interface-shape.test.mjs` can pin the
// geometry. It mirrors `vis::shape::interface_glyph` in Rust value for value,
// so the editor and the static SVG export draw the same symbol.
//
// The port box straddles the component's border (ELK's `port.borderOffset` is
// minus half its size), so its centre is on the border. A provided interface is
// a ball in the outer half, touching the outer edge where an edge ends; a
// required one is a cup centred on the outer edge, opening outward, with a stem
// joining its back to the border.

export interface InterfaceGlyph {
    ball?: { cx: number; cy: number; r: number };
    cup?: string;
    stem?: string;
}

/** A number as `vis::shape::n` prints it: two decimals, no trailing `.0`. */
function glyphNum(v: number): string {
    const r = Math.round(v * 100) / 100;
    return String(r === 0 ? 0 : r);
}

function glyphRound(v: number): number {
    const r = Math.round(v * 100) / 100;
    return r === 0 ? 0 : r;
}

/** The glyph of an interface port with box `(x, y, size, size)` on the `side`
 * (`west`, `east`, `north`, `south`) of its component, or `undefined` when
 * `glyph` is not `provided` or `required`. */
export function interfaceGlyph(glyph: string, side: string, x: number, y: number, size: number): InterfaceGlyph | undefined {
    const h = size / 2;
    const cx = x + h;
    const cy = y + h;
    // towards the component
    const [dx, dy] = side === 'east' ? [-1, 0] : side === 'north' ? [0, 1] : side === 'south' ? [0, -1] : [1, 0];
    const at = (off: number): [number, number] => [cx - dx * off, cy - dy * off];
    if (glyph === 'provided') {
        const r = (h * 7) / 12;
        const [bx, by] = at(h - r);
        return { ball: { cx: glyphRound(bx), cy: glyphRound(by), r: glyphRound(r) } };
    }
    if (glyph === 'required') {
        const r = (h * 2) / 3;
        const [ox, oy] = at(h);
        // perpendicular to the inward direction; the arc bulges inward (sweep 1)
        const [px, py] = [dy, -dx];
        const cup = `M ${glyphNum(ox + px * r)},${glyphNum(oy + py * r)} A ${glyphNum(r)},${glyphNum(r)} 0 0 1 ${glyphNum(ox - px * r)},${glyphNum(oy - py * r)}`;
        const [sx, sy] = at(h - r);
        return { cup, stem: `M ${glyphNum(cx)},${glyphNum(cy)} L ${glyphNum(sx)},${glyphNum(sy)}` };
    }
    return undefined;
}
