// The text at the ends of an edge (GH #366): a Class diagram's association-end
// multiplicities. A pure function of the route's end point and the point after
// it — no sprotty, no DOM — so `test/edge-ends.test.mjs` can pin the geometry.
// It mirrors `vis::shape::end_label` in Rust value for value, so the editor and
// the static SVG export put the text in the same place.
//
// On a mostly horizontal segment the text sits above the line, 8 along it,
// running away from the shape; on a mostly vertical one it sits right of the
// line, clear of a diamond or arrowhead (8 along it going up, 18 going down so
// the text's height is below the shape). A degenerate segment counts as
// horizontal, rightward.

export interface EndLabel {
    /** The anchor point: `x` and the text baseline `y`. */
    x: number;
    y: number;
    /** SVG `text-anchor`. */
    anchor: 'start' | 'end';
}

function endRound(v: number): number {
    const r = Math.round(v * 100) / 100;
    return r === 0 ? 0 : r;
}

/** Where to write the text at the route point `end` on the end's shape, `next`
 * being the route's following point. */
export function endLabel(end: { x: number; y: number }, next: { x: number; y: number }): EndLabel {
    const dx = next.x - end.x;
    const dy = next.y - end.y;
    if (Math.abs(dx) >= Math.abs(dy)) {
        const s = dx >= 0 ? 1 : -1;
        return { x: endRound(end.x + s * 8), y: endRound(end.y - 6), anchor: dx >= 0 ? 'start' : 'end' };
    }
    return { x: endRound(end.x + 6), y: endRound(dy > 0 ? end.y + 18 : end.y - 8), anchor: 'start' };
}
