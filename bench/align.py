"""Name alignment for the benchmark scorer (ADR-SYS-BENCH-001, natural tier).

A natural-language description leaves names to the model: the reference's `BaySensor` may come
back as `BayOccupancySensor`. Exact matching would lose every claim that mentions it. This module
pairs each generated name with at most one reference name, one-to-one and deterministically, and
rewrites the generated claims through the pairing before they are compared.

Element names pair only with element names, and feature names only with feature names. A pair
needs a similarity of at least THRESHOLD: the Jaccard index of the names' word sets, after
CamelCase/snake_case splitting, lower-casing and a crude plural strip. Exact (normalised)
matches always pair first. The rest pair greedily by descending similarity, with ties broken
by name, so the result does not depend on input order.
"""
import re

THRESHOLD = 0.5

# The names each claim tuple holds, by position, and what kind they are: "e" an element name,
# "f" a feature name (every part of a dotted path is one), "ef" an element followed by feature
# names (`owner.feature`), "t" a link target (an element, or else a feature).
NAME_ROLES = {
    "element": {1: "e"},
    "feature": {0: "e", 1: "f"},
    "relation": {0: "ef", 2: "t"},
    "connection": {0: "f", 1: "f"},
    "value": {0: "e", 1: "f"},
}


def words(raw):
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1 \2", str(raw))
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1 \2", s)
    out = set()
    for w in re.split(r"[^A-Za-z0-9]+", s):
        w = w.lower()
        if len(w) > 3 and w.endswith("s") and not w.endswith("ss"):
            w = w[:-1]
        if w:
            out.add(w)
    return out


def similarity(a, b):
    wa, wb = words(a), words(b)
    if not wa or not wb:
        return 0.0
    return len(wa & wb) / len(wa | wb)


def pair(gen, ref):
    """gen, ref: dict normalised key -> raw name. Returns dict gen key -> ref key."""
    mapping = {}
    free_ref = set(ref)
    for k in sorted(gen):
        if k in ref:
            mapping[k] = k
            free_ref.discard(k)
    rest = [k for k in sorted(gen) if k not in mapping]
    cands = []
    for g in rest:
        for r in free_ref:
            s = similarity(gen[g], ref[r])
            if s >= THRESHOLD:
                cands.append((-s, g, r))
    for _, g, r in sorted(cands):
        if g in mapping or r not in free_ref:
            continue
        mapping[g] = r
        free_ref.discard(r)
    return mapping


def rewrite(claims, emap, fmap):
    """Rewrite generated claims through the element and feature pairings."""

    def name(n, role):
        ps = n.split(".")
        out = []
        for i, p in enumerate(ps):
            if role == "e" or (role == "ef" and i == 0):
                out.append(emap.get(p, p))
            elif role == "t" and i == 0:
                out.append(emap[p] if p in emap else fmap.get(p, p))
            else:
                out.append(fmap.get(p, p))
        return ".".join(out)

    out = {}
    for cls, tuples in claims.items():
        roles = NAME_ROLES.get(cls, {})
        new = set()
        for t in tuples:
            t = list(t)
            for i, role in roles.items():
                if i < len(t) and isinstance(t[i], str):
                    t[i] = name(t[i], role)
            new.add(tuple(t))
        out[cls] = new
    return out
