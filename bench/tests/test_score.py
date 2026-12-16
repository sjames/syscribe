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
