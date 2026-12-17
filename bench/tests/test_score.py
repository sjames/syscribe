"""TC-TRS-BENCH-002 — the benchmark scorer (REQ-TRS-BENCH-003)."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(HERE)
sys.path.insert(0, BENCH)
import score  # noqa: E402

SYSCRIBE = score.find_syscribe(None)

# A small model touching every claim class. Paths are relative to the model root.
BASE = {
    "_index.md": "---\ntype: Package\nname: Demo\n---\n",
    "Structure/_index.md": "---\ntype: Package\nname: Structure\n---\n",
    "Structure/Pump.md": """---
type: PartDef
name: Pump
features:
  - name: flowRate
    type: ScalarValues::Real
    value: 12
    unit: L/min
  - name: inlet
    type: FluidPort
satisfies: [REQ-DEMO-001]
---
A pump.
""",
    "Structure/Tank.md": """---
type: PartDef
name: Tank
features:
  - name: capacity
    type: ScalarValues::Real
    value: 200
    unit: L
  - name: outlet
    type: FluidPort
---
A tank.
""",
    "Structure/FluidPort.md": "---\ntype: PortDef\nname: FluidPort\n---\nFluid.\n",
    "Structure/System.md": """---
type: PartDef
name: System
features:
  - name: pump
    type: Pump
  - name: tank
    type: Tank
connections:
  - from: tank.outlet
    to: pump.inlet
---
The system.
""",
    "Requirements/_index.md": "---\ntype: Package\nname: Requirements\n---\n",
    "Requirements/REQ-DEMO-001.md": """---
type: Requirement
id: REQ-DEMO-001
name: Pump flow
status: draft
---
The pump shall deliver 12 L/min.
""",
    "Tests/_index.md": "---\ntype: Package\nname: Tests\n---\n",
    "Tests/TC-DEMO-001.md": """---
type: TestCase
id: TC-DEMO-001
name: Flow test
status: draft
testLevel: L2
verifies: [REQ-DEMO-001]
---
```gherkin
Feature: flow
  Scenario: rated flow
    Given the pump
    Then the flow is 12 L/min
```
""",
}


def write(root, files):
    for rel, text in files.items():
        p = os.path.join(root, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w") as f:
            f.write(text)


class ScorerTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="bench-score-")
        self.ref = os.path.join(self.tmp, "ref")
        write(self.ref, BASE)

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def variant(self, name, files):
        root = os.path.join(self.tmp, name)
        write(root, files)
        return root

    def score(self, gen):
        return score.score(SYSCRIBE, gen, self.ref)

    def test_reference_against_itself(self):
        rep = self.score(self.ref)
        self.assertTrue(rep["valid"], rep["codes"])
        for c in score.CLASSES:
            self.assertGreater(rep["classes"][c]["reference"], 0, c)
            self.assertEqual(rep["classes"][c]["f1"], 1.0, c)
        self.assertEqual(rep["validF1"], 1.0)

    def test_package_placement_not_scored(self):
        moved = {}
        for rel, text in BASE.items():
            if rel.endswith("_index.md") and rel != "_index.md":
                continue
            base = os.path.basename(rel)
            moved[rel if rel == "_index.md" else "All/Nested/" + base] = text
        moved["All/_index.md"] = "---\ntype: Package\nname: All\n---\n"
        moved["All/Nested/_index.md"] = "---\ntype: Package\nname: Nested\n---\n"
        gen = self.variant("moved", moved)
        self.assertEqual(self.score(gen), self.score(self.ref))

    def test_rename_lowers_element_only(self):
        files = dict(BASE)
        files.pop("Structure/Tank.md")
        files["Structure/Vessel.md"] = BASE["Structure/Tank.md"].replace("name: Tank", "name: Vessel")
        rep = self.score(self.variant("renamed", files))
        self.assertLess(rep["classes"]["element"]["recall"], 1.0)
        self.assertEqual(rep["classes"]["connection"]["f1"], 1.0)

    def test_dropped_feature_lowers_feature_only(self):
        files = dict(BASE)
        files["Structure/Tank.md"] = BASE["Structure/Tank.md"].replace(
            "  - name: outlet\n    type: FluidPort\n", "")
        files["Structure/System.md"] = BASE["Structure/System.md"]
        rep = self.score(self.variant("dropped", files))
        self.assertLess(rep["classes"]["feature"]["recall"], 1.0)
        self.assertEqual(rep["classes"]["element"]["f1"], 1.0)

    def test_typing_styles_are_equivalent(self):
        files = dict(BASE)
        files["Structure/System.md"] = BASE["Structure/System.md"].replace(
            "    type: Pump\n", "    type: Part\n    typedBy: Structure::Pump\n").replace(
            "    type: Tank\n", "    type: Part\n    typedBy: Structure::Tank\n")
        self.assertNotEqual(files["Structure/System.md"], BASE["Structure/System.md"])
        rep = self.score(self.variant("typedby", files))
        self.assertEqual(rep["classes"]["relation"]["f1"], 1.0)

    def test_unit_and_number_spellings_are_equivalent(self):
        files = dict(BASE)
        files["Structure/Pump.md"] = BASE["Structure/Pump.md"].replace(
            "value: 12\n    unit: L/min", "value: 12.0\n    unit: SI::L/min")
        self.assertNotEqual(files["Structure/Pump.md"], BASE["Structure/Pump.md"])
        rep = self.score(self.variant("units", files))
        self.assertEqual(rep["classes"]["value"]["f1"], 1.0)

    def test_allocation_forms_are_equivalent(self):
        ref = dict(BASE)
        ref["Structure/Software.md"] = "---\ntype: PartDef\nname: Software\ndomain: software\nallocatedTo: [Pump]\n---\nSW.\n"
        files = dict(BASE)
        files["Structure/Software.md"] = "---\ntype: PartDef\nname: Software\ndomain: software\n---\nSW.\n"
        files["Structure/SoftwareToPump.md"] = ("---\ntype: Allocation\nname: SoftwareToPump\n"
                                              "allocatedFrom: Structure::Software\nallocatedTo: Structure::Pump\n---\nA.\n")
        self.ref = self.variant("allocref", ref)
        rep = self.score(self.variant("allocelem", files))
        self.assertEqual(rep["classes"]["relation"]["f1"], 1.0)
        self.assertEqual(rep["classes"]["element"]["f1"], 1.0)

    def test_similar_names_are_aligned(self):
        files = dict(BASE)
        files.pop("Structure/Pump.md")
        files["Structure/FuelPump.md"] = BASE["Structure/Pump.md"].replace("name: Pump", "name: FuelPump")
        files["Structure/System.md"] = BASE["Structure/System.md"].replace("type: Pump", "type: FuelPump")
        rep = self.score(self.variant("aligned", files))
        self.assertEqual(rep["f1"], 1.0)
        self.assertLess(rep["strict"]["f1"], 1.0)
        self.assertEqual(rep["alignment"]["element"], [["FuelPump", "Pump"]])
        strict = score.score(SYSCRIBE, os.path.join(self.tmp, "aligned"), self.ref, strict=True)
        self.assertEqual(strict["f1"], rep["strict"]["f1"])
        self.assertEqual(strict["alignment"], {})

    def test_stable_ids_are_never_aligned(self):
        files = dict(BASE)
        files.pop("Requirements/REQ-DEMO-001.md")
        files["Requirements/REQ-DEMO-002.md"] = BASE["Requirements/REQ-DEMO-001.md"].replace(
            "REQ-DEMO-001", "REQ-DEMO-002")
        files["Structure/Pump.md"] = BASE["Structure/Pump.md"].replace("REQ-DEMO-001", "REQ-DEMO-002")
        files["Tests/TC-DEMO-001.md"] = BASE["Tests/TC-DEMO-001.md"].replace(
            "verifies: [REQ-DEMO-001]", "verifies: [REQ-DEMO-002]")
        rep = self.score(self.variant("ids", files))
        self.assertLess(rep["classes"]["element"]["recall"], 1.0)
        self.assertNotIn("element", rep["alignment"])

    def test_owned_usage_file_equals_feature_entry(self):
        files = dict(BASE)
        files.pop("Structure/System.md")
        files["Structure/System/_index.md"] = """---
type: PartDef
name: System
connections:
  - from: tank.outlet
    to: pump.inlet
---
The system.
"""
        files["Structure/System/pump.md"] = "---\ntype: Part\nname: pump\ntypedBy: Structure::Pump\n---\nP.\n"
        files["Structure/System/tank.md"] = "---\ntype: Part\nname: tank\ntypedBy: Structure::Tank\n---\nT.\n"
        rep = self.score(self.variant("usagefiles", files))
        self.assertTrue(rep["valid"], rep["codes"])
        self.assertEqual(rep["strict"]["f1"], 1.0, rep["strict"]["classes"])

    def test_sysml_v2_structure_scores_like_markdown(self):
        # PI-BENCH-006: the SysML arm writes structure as SysML v2, read through a
        # `sysmlSubmodel:` package; the native Requirement and TestCase stay Markdown.
        files = {k: v for k, v in BASE.items() if not k.startswith("Structure/")}
        files["sysml/_index.md"] = "---\ntype: Package\nname: SysML\nsysmlSubmodel: true\n---\n"
        files["sysml/demo.sysml"] = """package Demo {
    private import ScalarValues::*;
    port def FluidPort;
    part def Pump {
        attribute flowRate : Real = 12 [L/min];
        port inlet : FluidPort;
    }
    satisfy 'REQ-DEMO-001' by Pump;
    part def Tank {
        attribute capacity : Real = 200 [L];
        port outlet : FluidPort;
    }
    part def System {
        part pump : Pump;
        part tank : Tank;
        connect tank.outlet to pump.inlet;
    }
}
"""
        rep = self.score(self.variant("sysml", files))
        self.assertTrue(rep["valid"], rep["codes"])
        self.assertEqual(rep["strict"]["f1"], 1.0, rep["strict"]["classes"])

    def test_owner_qualified_connection_end_is_relative(self):
        files = dict(BASE)
        files["Structure/System.md"] = BASE["Structure/System.md"].replace(
            "from: tank.outlet", "from: Structure::System::tank::outlet")
        rep = self.score(self.variant("qualifiedend", files))
        self.assertEqual(rep["classes"]["connection"]["f1"], 1.0)

    def test_owned_attribute_file_value_equals_feature_value(self):
        files = dict(BASE)
        files.pop("Structure/Tank.md")
        files["Structure/Tank/_index.md"] = """---
type: PartDef
name: Tank
features:
  - name: outlet
    type: FluidPort
---
A tank.
"""
        files["Structure/Tank/capacity.md"] = (
            "---\ntype: Attribute\nname: capacity\ntypedBy: ScalarValues::Real\n"
            "value: 200\nunit: L\n---\nC.\n")
        rep = self.score(self.variant("attrfile", files))
        self.assertTrue(rep["valid"], rep["codes"])
        self.assertEqual(rep["strict"]["f1"], 1.0, rep["strict"]["classes"])

    def test_nested_features_equal_owned_usage_file(self):
        # A part usage with its own attribute: as a file under the owner, or inline with a
        # nested `features:` list. Both are the same claims.
        owner = ("---\ntype: PartDef\nname: Rig\nfeatures:\n"
                 "  - name: probe\n    type: Part\n    typedBy: Structure::Tank\n")
        filed = {"_index.md": "---\ntype: Package\nname: M\n---\nM.\n",
                 "Structure/_index.md": "---\ntype: Package\nname: Structure\n---\nS.\n",
                 "Structure/Tank.md": "---\ntype: PartDef\nname: Tank\n---\nT.\n",
                 "Structure/Rig/_index.md": "---\ntype: PartDef\nname: Rig\n---\nR.\n",
                 "Structure/Rig/probe.md": ("---\ntype: Part\nname: probe\ntypedBy: Structure::Tank\n"
                                            "features:\n  - name: depth\n    type: Attribute\n"
                                            "    typedBy: ScalarValues::Real\n    value: 3\n    unit: m\n---\nP.\n")}
        inline = dict(filed)
        inline.pop("Structure/Rig/_index.md")
        inline.pop("Structure/Rig/probe.md")
        inline["Structure/Rig.md"] = (owner + "    features:\n      - name: depth\n        type: Attribute\n"
                                      "        typedBy: ScalarValues::Real\n        value: 3\n"
                                      "        unit: m\n---\nR.\n")
        a = score.extract(score.load(SYSCRIBE, self.variant("filed", filed))[0])
        b = score.extract(score.load(SYSCRIBE, self.variant("inline", inline))[0])
        for c in ("feature", "relation", "value"):
            self.assertEqual(a[c], b[c], c)
        self.assertIn(("probe", "depth", "3", "m"), b["value"])

    def test_named_connection_usage_is_one_connection(self):
        files = dict(BASE)
        files.pop("Structure/System.md")
        files["Structure/System/_index.md"] = BASE["Structure/System.md"].replace(
            "  - from: tank.outlet", "  - name: feed\n    from: tank.outlet")
        files["Structure/System/feed.md"] = "---\ntype: Connection\nname: feed\n---\nF.\n"
        rep = self.score(self.variant("namedconn", files))
        self.assertEqual(rep["classes"]["feature"]["precision"], 1.0, rep["classes"]["feature"])
        self.assertEqual(rep["classes"]["connection"]["f1"], 1.0)

    def test_value_implies_scalar_type(self):
        files = dict(BASE)
        files["Structure/Tank.md"] = BASE["Structure/Tank.md"].replace(
            "  - name: capacity\n    type: ScalarValues::Real\n    value: 200\n",
            "  - name: capacity\n    value: 200.0\n")
        self.assertNotEqual(files["Structure/Tank.md"], BASE["Structure/Tank.md"])
        rep = self.score(self.variant("untyped", files))
        self.assertEqual(rep["classes"]["relation"]["f1"], 1.0)

    def test_usage_names_align_as_features(self):
        files = dict(BASE)
        files["Structure/System.md"] = BASE["Structure/System.md"].replace(
            "name: pump\n", "name: mainPump\n").replace("to: pump.inlet", "to: mainPump.inlet")
        rep = self.score(self.variant("usagealign", files))
        self.assertEqual(rep["f1"], 1.0, rep["classes"])
        self.assertIn(["mainPump", "pump"], rep["alignment"]["feature"])

    def test_invalid_model_loses_validf1(self):
        files = dict(BASE)
        files["Structure/Pump.md"] = BASE["Structure/Pump.md"].replace(
            "satisfies: [REQ-DEMO-001]", "satisfies: [REQ-DEMO-999]")
        rep = self.score(self.variant("invalid", files))
        self.assertFalse(rep["valid"])
        self.assertGreater(rep["errors"], 0)
        self.assertEqual(rep["validF1"], 0.0)
        self.assertGreater(rep["f1"], 0.0)

    def test_not_a_model_scores_zero(self):
        empty = os.path.join(self.tmp, "empty")
        os.makedirs(empty)
        p = subprocess.run([sys.executable, os.path.join(BENCH, "score.py"), "--json",
                            "--syscribe", SYSCRIBE, empty, self.ref],
                           capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        rep = json.loads(p.stdout)
        self.assertFalse(rep["loaded"])
        for c in score.CLASSES:
            self.assertEqual(rep["classes"][c]["f1"], 0.0, c)
        self.assertEqual(rep["validF1"], 0.0)

    def test_deterministic_json(self):
        cmd = [sys.executable, os.path.join(BENCH, "score.py"), "--json",
               "--syscribe", SYSCRIBE, self.ref, self.ref]
        a = subprocess.run(cmd, capture_output=True, text=True).stdout
        b = subprocess.run(cmd, capture_output=True, text=True).stdout
        self.assertTrue(a)
        self.assertEqual(a, b)


if __name__ == "__main__":
    unittest.main()
