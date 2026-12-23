#!/usr/bin/env python3
"""Reference evaluator of Syscribe runtime guards (GH #620, ADR-SYS-GEN-003, REQ-TRS-BT-053).

Standard-library Python 3 only: no install step.

A staged Configuration leaves some features and parameters open, and the generator
contract (``syscribe generate <alias> --config <C> --print-request``) lists, in
``variability.guards[]``, every rule those open items can still break. Each guard
carries the rule as a small JSON tree (``expr``) over the open items only. A
generator translates that tree into a check in its own language; this file is the
reference meaning of the tree, written so that it can be read in one sitting and
ported.

The tree is evaluated against a values file in the shape ``syscribe params export``
writes (and ``syscribe params check`` reads)::

    {"features":   {"FEAT-X": true, ...},
     "parameters": {"FEAT-X": {"rateHz": 20, ...}, ...}}

Nodes (closed set; anything else is an error):

    {"feature": "FEAT-X"}                      the toggle, a boolean
    {"param": {"feature": "FEAT-X", "name": "p"}}  the value, a number
    {"lit": true | 5}                          a boolean or a number
    {"not": e}  {"and": [e...]}  {"or": [e...]}  {"implies": [a, b]}
    {"count": [e...], "min": k, "max": m | null}   k <= (number of true e) <= m
    {"cmp": "<" | "<=" | "==" | "!=" | ">=" | ">", "args": [a, b]}
    {"arith": "+" | "-" | "*" | "/", "args": [a, b]}
    {"neg": e}

``==`` and ``!=`` compare within the double-precision epsilon, as ``params check``
does. An item the values file does not set is unknown (``None``); unknowns
propagate with Kleene's three-valued logic, so ``false and <unknown>`` is false.

The guard holds when the tree is true. ``params check --json`` reports a finding
whose ``guard`` key is the guard's ``id`` exactly when the tree is false: test a
generated check against it (``crates/syscribe/tests/runtime_guards.rs`` does so for
this evaluator).

Usage::

    guard_eval.py --expr EXPR.json --values VALUES.json     prints true, false or null
    guard_eval.py --request REQ.json --values VALUES.json   prints {guard id: true|false|null}
    guard_eval.py --self-test                               runs the unit tests below
"""

import json
import sys
import unittest

EPSILON = sys.float_info.epsilon


class GuardError(ValueError):
    """A node outside the closed set, or an operand of the wrong type."""


def _num(v):
    if v is None:
        return None
    if isinstance(v, bool) or not isinstance(v, (int, float)):
        raise GuardError("expected a number, got %r" % (v,))
    return float(v)


def _bool(v):
    if v is None:
        return None
    if not isinstance(v, bool):
        raise GuardError("expected a boolean, got %r" % (v,))
    return v


def evaluate(expr, values):
    """The value of ``expr`` over ``values``: a bool, a float, or None when unknown."""
    if not isinstance(expr, dict) or len(expr) == 0:
        raise GuardError("not a node: %r" % (expr,))
    features = values.get("features") or {}
    parameters = values.get("parameters") or {}

    def ev(e):
        return evaluate(e, values)

    if "feature" in expr:
        v = features.get(expr["feature"])
        return _bool(v)
    if "param" in expr:
        p = expr["param"]
        v = (parameters.get(p["feature"]) or {}).get(p["name"])
        return v if isinstance(v, bool) else _num(v)
    if "lit" in expr:
        v = expr["lit"]
        return v if isinstance(v, bool) else _num(v)
    if "not" in expr:
        v = _bool(ev(expr["not"]))
        return None if v is None else not v
    if "and" in expr:
        vs = [_bool(ev(e)) for e in expr["and"]]
        if False in vs:
            return False
        return None if None in vs else True
    if "or" in expr:
        vs = [_bool(ev(e)) for e in expr["or"]]
        if True in vs:
            return True
        return None if None in vs else False
    if "implies" in expr:
        a, b = expr["implies"]
        a, b = _bool(ev(a)), _bool(ev(b))
        if a is False or b is True:
            return True
        if a is True and b is False:
            return False
        return None
    if "count" in expr:
        vs = [_bool(ev(e)) for e in expr["count"]]
        lo, hi = expr["min"], expr.get("max")
        on = vs.count(True)
        unknown = vs.count(None)
        if (hi is not None and on > hi) or on + unknown < lo:
            return False
        if unknown == 0:
            return True
        # unknown members decide it unless every outcome agrees
        if on >= lo and (hi is None or on + unknown <= hi):
            return True
        return None
    if "cmp" in expr:
        a, b = (_num(ev(x)) for x in expr["args"])
        if a is None or b is None:
            return None
        op = expr["cmp"]
        if op == "<":
            return a < b
        if op == "<=":
            return a <= b
        if op == ">":
            return a > b
        if op == ">=":
            return a >= b
        if op == "==":
            return abs(a - b) < EPSILON
        if op == "!=":
            return abs(a - b) >= EPSILON
        raise GuardError("unknown comparison %r" % op)
    if "arith" in expr:
        a, b = (_num(ev(x)) for x in expr["args"])
        if a is None or b is None:
            return None
        op = expr["arith"]
        if op == "+":
            return a + b
        if op == "-":
            return a - b
        if op == "*":
            return a * b
        if op == "/":
            return None if b == 0 else a / b
        raise GuardError("unknown arithmetic %r" % op)
    if "neg" in expr:
        v = _num(ev(expr["neg"]))
        return None if v is None else -v
    raise GuardError("unknown node %r" % (sorted(expr),))


def check_request(request, values):
    """{guard id: verdict} for every guard of a generator request (verdict None for a guard with no tree)."""
    guards = (request.get("variability") or {}).get("guards") or []
    return {g["id"]: (None if g.get("expr") is None else evaluate(g["expr"], values)) for g in guards}


class GuardEvalTest(unittest.TestCase):
    VALUES = {
        "features": {"FEAT-A": True, "FEAT-B": False},
        "parameters": {"FEAT-A": {"rate": 20}},
    }

    def ev(self, e, values=None):
        return evaluate(e, self.VALUES if values is None else values)

    def test_leaves(self):
        self.assertIs(self.ev({"feature": "FEAT-A"}), True)
        self.assertIsNone(self.ev({"feature": "FEAT-C"}))
        self.assertEqual(self.ev({"param": {"feature": "FEAT-A", "name": "rate"}}), 20.0)
        self.assertEqual(self.ev({"lit": 5}), 5.0)

    def test_requires_and_excludes(self):
        a, b = {"feature": "FEAT-A"}, {"feature": "FEAT-B"}
        self.assertIs(self.ev({"implies": [a, b]}), False)
        self.assertIs(self.ev({"implies": [b, a]}), True)
        self.assertIs(self.ev({"not": {"and": [a, b]}}), True)

    def test_kleene(self):
        c = {"feature": "FEAT-C"}
        self.assertIs(self.ev({"and": [{"feature": "FEAT-B"}, c]}), False)
        self.assertIsNone(self.ev({"and": [{"feature": "FEAT-A"}, c]}))
        self.assertIs(self.ev({"implies": [c, {"lit": True}]}), True)

    def test_count(self):
        a, b, c = {"feature": "FEAT-A"}, {"feature": "FEAT-B"}, {"feature": "FEAT-C"}
        self.assertIs(self.ev({"count": [a, b], "min": 1, "max": 1}), True)
        self.assertIs(self.ev({"count": [a, b], "min": 2, "max": None}), False)
        self.assertIsNone(self.ev({"count": [a, c], "min": 2, "max": None}))
        self.assertIs(self.ev({"count": [a, c], "min": 1, "max": None}), True)

    def test_arithmetic(self):
        rate = {"param": {"feature": "FEAT-A", "name": "rate"}}
        self.assertIs(self.ev({"cmp": ">=", "args": [rate, {"lit": 5}]}), True)
        self.assertIs(self.ev({"cmp": "<=", "args": [{"arith": "*", "args": [rate, {"lit": 2}]}, {"lit": 30}]}), False)
        self.assertIs(self.ev({"cmp": "==", "args": [{"neg": rate}, {"lit": -20}]}), True)

    def test_closed_node_set(self):
        with self.assertRaises(GuardError):
            self.ev({"xor": []})
        with self.assertRaises(GuardError):
            self.ev({"not": {"lit": 3}})


def main(argv):
    if "--self-test" in argv:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(GuardEvalTest)
        ok = unittest.TextTestRunner(stream=sys.stderr, verbosity=1).run(suite).wasSuccessful()
        return 0 if ok else 1

    def arg(name):
        if name in argv and argv.index(name) + 1 < len(argv):
            with open(argv[argv.index(name) + 1], encoding="utf-8") as f:
                return json.load(f)
        return None

    values = arg("--values")
    if values is None:
        sys.stderr.write(__doc__)
        return 2
    try:
        if "--expr" in argv:
            out = evaluate(arg("--expr"), values)
        elif "--request" in argv:
            out = check_request(arg("--request"), values)
        else:
            sys.stderr.write(__doc__)
            return 2
    except GuardError as e:
        sys.stderr.write("guard_eval: %s\n" % e)
        return 1
    json.dump(out, sys.stdout, sort_keys=True)
    sys.stdout.write("\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
