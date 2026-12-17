#!/usr/bin/env python3
"""Unit tests for aidl_plugin.py (standard library only).

Run from anywhere:  python3 examples/stdio-plugins/aidl/test_aidl_plugin.py
"""

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))

import aidl_plugin  # noqa: E402

EXAMPLE = HERE / "model"


def convert_sources(files, pkg_qname="Ifc"):
    """Write {relpath: text} under a temporary package dir and convert it."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        pkg = root / "Ifc"
        for rel, text in files.items():
            p = pkg / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(text)
        return aidl_plugin.convert(pkg, root, pkg_qname)


def by_qname(envelope):
    return {e["qname"]: e for e in envelope["elements"]}


def op(elem, name):
    return next(o for o in elem["operations"] if o["name"] == name)


def param(operation, name):
    return next(p for p in operation["parameters"] if p["name"] == name)


def feature(elem, name):
    return next(f for f in elem["features"] if f["name"] == name)


class WorkedExample(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.env = aidl_plugin.convert(EXAMPLE / "Interfaces", EXAMPLE, "Interfaces")
        cls.el = by_qname(cls.env)

    def test_no_diagnostics(self):
        self.assertEqual(self.env["diagnostics"], [])

    def test_package_becomes_nested_namespaces(self):
        for q in ("com", "com::example", "com::example::car", "com::example::car::media", "com::example::car::nav"):
            self.assertEqual(self.el[q]["type"], "Package", q)

    def test_oneway_interface_makes_every_method_async(self):
        cb = self.el["com::example::car::media::IMediaCallback"]
        self.assertEqual(cb["type"], "InterfaceDef")
        self.assertTrue(all(o.get("isAsync") for o in cb["operations"]))
        self.assertTrue(all("returnType" not in o for o in cb["operations"]))

    def test_oneway_method_is_async_and_others_are_not(self):
        svc = self.el["com::example::car::media::IMediaService"]
        self.assertTrue(op(svc, "seekTo")["isAsync"])
        self.assertNotIn("isAsync", op(svc, "play"))

    def test_out_and_inout_keep_their_direction(self):
        svc = self.el["com::example::car::media::IMediaService"]
        items = param(op(svc, "readQueuePage"), "items")
        self.assertEqual(items["direction"], "out")
        self.assertEqual(items["multiplicity"], "0..*")
        self.assertEqual(param(op(svc, "setVolume"), "level")["direction"], "inout")
        self.assertEqual(param(op(svc, "readQueuePage"), "offset")["direction"], "in")

    def test_list_gives_multiplicity_and_element_type(self):
        svc = self.el["com::example::car::media::IMediaService"]
        items = param(op(svc, "setQueue"), "items")
        self.assertEqual(items["multiplicity"], "0..*")
        self.assertEqual(items["typedBy"], "Interfaces::com::example::car::media::MediaItem")

    def test_return_type_and_void(self):
        svc = self.el["com::example::car::media::IMediaService"]
        self.assertEqual(op(svc, "getPlaybackState")["returnType"], "Interfaces::com::example::car::media::PlaybackState")
        self.assertEqual(op(svc, "readQueuePage")["returnType"], "ScalarValues::Integer")
        self.assertNotIn("returnType", op(svc, "play"))

    def test_cross_package_import_resolves(self):
        nav = self.el["com::example::car::nav::INavigationService"]
        self.assertEqual(
            param(op(nav, "notifyMediaState"), "state")["typedBy"],
            "Interfaces::com::example::car::media::PlaybackState",
        )

    def test_parcelable_fields_consts_nullable(self):
        item = self.el["com::example::car::media::MediaItem"]
        self.assertEqual(item["type"], "ItemDef")
        self.assertEqual(feature(item, "artist")["multiplicity"], "0..1")
        self.assertEqual(feature(item, "durationMs")["typedBy"], "ScalarValues::Integer")
        self.assertEqual(feature(item, "durationMs")["default"], 0)
        c = feature(item, "MAX_ARTWORK_BYTES")
        self.assertTrue(c["isConstant"])
        self.assertEqual(c["value"], 262144)

    def test_interface_const(self):
        svc = self.el["com::example::car::media::IMediaService"]
        self.assertEqual(feature(svc, "DEFAULT_SOURCE")["value"], "usb")

    def test_enum_values_count_on(self):
        enum = self.el["com::example::car::media::PlaybackState"]
        self.assertEqual(enum["type"], "EnumerationDef")
        self.assertEqual(
            [(v["name"], v["value"]) for v in enum["values"]],
            [("STOPPED", "0"), ("BUFFERING", "1"), ("PLAYING", "2"), ("PAUSED", "3"), ("ERROR", "10")],
        )

    def test_every_declaration_has_implemented_by(self):
        for e in self.env["elements"]:
            if e["type"] == "Package":
                continue
            path, _, sym = e["implementedBy"].partition("#")
            self.assertTrue(path.endswith(".aidl"), e)
            self.assertEqual(sym, e["name"])
            self.assertTrue((EXAMPLE / path).is_file(), path)

    def test_deterministic_through_the_real_process(self):
        req = json.dumps(
            {"protocolVersion": 1, "alias": "aidl", "packageQname": "Interfaces",
             "packageDir": str(EXAMPLE / "Interfaces"), "modelRoot": str(EXAMPLE)}
        )
        runs = [
            subprocess.run([sys.executable, str(HERE / "aidl_plugin.py")], input=req, capture_output=True,
                           text=True, check=True).stdout
            for _ in range(2)
        ]
        self.assertEqual(runs[0], runs[1])
        self.assertEqual(json.loads(runs[0]), self.env)


class Robustness(unittest.TestCase):
    def test_unknown_annotation_is_a_diagnostic_with_file_and_line(self):
        env = convert_sources({"a/IFoo.aidl": "package a;\n\n@Frobnicate\ninterface IFoo {\n  void f();\n}\n"})
        msgs = [d["message"] for d in env["diagnostics"]]
        self.assertEqual(len(msgs), 1, msgs)
        self.assertIn("Ifc/a/IFoo.aidl:3:", msgs[0])
        self.assertIn("@Frobnicate", msgs[0])
        self.assertIn("a::IFoo", by_qname(env))

    def test_syntax_error_skips_the_member_and_keeps_the_rest(self):
        src = "package a;\ninterface IFoo {\n  void ok();\n  int broken(;\n  void alsoOk(in int x);\n}\n"
        env = convert_sources({"a/IFoo.aidl": src})
        ops = [o["name"] for o in by_qname(env)["a::IFoo"]["operations"]]
        self.assertEqual(ops, ["ok", "alsoOk"])
        self.assertTrue(any("IFoo.aidl:4:" in d["message"] for d in env["diagnostics"]), env["diagnostics"])

    def test_garbage_never_raises(self):
        for src in ["", "}}}{{{", "package ;", "interface", "parcelable P { int[ x; }", "enum E { A = , B }",
                    "@", "oneway oneway", "package a.b; import ; interface I { List<List<int>> f(); }",
                    "/* unterminated", "\"open string", "interface I { @", "interface I { @A(",
                    "parcelable P { List<", "interface I { void f(in", "interface I { int f() = ; }"]:
            env = convert_sources({"x/Bad.aidl": src})
            self.assertIsInstance(env["elements"], list, src)

    def test_unhandled_types_are_diagnostics(self):
        src = ("package a;\ninterface IFoo {\n  void f(in Map<String, int> m, IBinder b);\n"
               "  void g(in Unknown u);\n}\n")
        env = convert_sources({"a/IFoo.aidl": src})
        msgs = " ".join(d["message"] for d in env["diagnostics"])
        self.assertIn("Map has no mapping", msgs)
        self.assertIn("platform type IBinder", msgs)
        self.assertIn("type Unknown is not declared", msgs)
        g = op(by_qname(env)["a::IFoo"], "g")
        self.assertEqual(param(g, "u")["typedBy"], "Ifc::a::Unknown")

    def test_nested_union_and_unstructured(self):
        src = ("package a;\nparcelable Outer {\n  union Choice { int i; String s; }\n  Choice c;\n"
               "  enum Mode { A, B }\n}\n")
        env = convert_sources({"a/Outer.aidl": src, "a/Raw.aidl": "package a;\nparcelable Raw cpp_header \"raw.h\";\n"})
        el = by_qname(env)
        self.assertEqual(env["diagnostics"], [])
        self.assertEqual(feature(el["a::Outer"], "c")["typedBy"], "Ifc::a::Outer::Choice")
        self.assertEqual(feature(el["a::Outer::Choice"], "s")["multiplicity"], "0..1")
        self.assertEqual(el["a::Outer::Mode"]["type"], "EnumerationDef")
        self.assertEqual(el["a::Raw"]["type"], "ItemDef")
        self.assertEqual(el["a::Outer::Choice"]["implementedBy"], "Ifc/a/Outer.aidl#Choice")

    def test_oneway_with_out_param_is_reported(self):
        env = convert_sources({"a/I.aidl": "package a;\ninterface I { oneway void f(out int[] x); }\n"})
        self.assertTrue(any("oneway method" in d["message"] for d in env["diagnostics"]))

    def test_fixed_size_array(self):
        env = convert_sources({"a/P.aidl": "package a;\n@FixedSize parcelable P { int[3] rgb; }\n"})
        self.assertEqual(env["diagnostics"], [])
        self.assertEqual(feature(by_qname(env)["a::P"], "rgb")["multiplicity"], "3")

    def test_duplicate_declaration_is_reported_once(self):
        env = convert_sources({"a/A.aidl": "package a;\nparcelable P { int x; }\n",
                               "a/B.aidl": "package a;\nparcelable P { int y; }\n"})
        self.assertEqual([e["qname"] for e in env["elements"]].count("a::P"), 1)
        self.assertTrue(any("declared again" in d["message"] for d in env["diagnostics"]))


if __name__ == "__main__":
    unittest.main()
