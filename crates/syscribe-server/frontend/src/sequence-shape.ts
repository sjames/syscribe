// The divider above a later operand of a sequence diagram's combined fragment
// (`REQ-TRS-SEQ-004`, GH #365): a dashed line across the operand's top edge,
// its guard label under it, top-left. A pure function — no sprotty, no DOM — so
// `test/sequence-shape.test.mjs` can pin it. It mirrors
// `vis::shape::operand_divider` and `vis::shape::OPERAND_DASH` in Rust string
// for string, so the editor and the static SVG export draw the same line.

/** The dash pattern of an operand divider. */
export const OPERAND_DASH = '5,4';

/** A number as `vis::shape::n` prints it: two decimals, no trailing `.0`. */
function num(v: number): string {
    const r = Math.round(v * 100) / 100;
    return String(r === 0 ? 0 : r);
}

/** The `d` of the divider across the top of an operand whose box starts at
 * `(x, y)` and is `w` wide. */
export function operandDivider(x: number, y: number, w: number): string {
    return `M ${num(x)},${num(y)} L ${num(x + w)},${num(y)}`;
}

/** The edge kinds that are sequence messages, routed along their pinned row
 * (`REQ-TRS-VIS-021`): a call, an asynchronous call (`REQ-TRS-SEQ-003`) and a
 * return. */
export function isMessageKind(kind: string | undefined): boolean {
    return kind === 'message' || kind === 'asyncMessage' || kind === 'return';
}
