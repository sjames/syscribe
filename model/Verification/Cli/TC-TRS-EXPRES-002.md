---
id: TC-TRS-EXPRES-002
type: TestCase
testLevel: L3
status: active
name: "Verify export --resolved lists every parameter of a FeatureModel, with --config values."
verifies:
  - REQ-TRS-EXPRES-002
sourceFile: repo:crates/syscribe/tests/export_resolved.rs
testFunctions:
  - a_feature_model_lists_every_parameter_of_its_features
  - with_config_a_feature_model_row_holds_that_configurations_value
---

```gherkin
Feature: Parameters of a FeatureModel in the resolved export (TC-TRS-EXPRES-002)

  Scenario: Single-file and directory feature models
    Given a FeatureModel with a featureTree and a FeatureModel whose features are files
    When the model is exported with --resolved, with and without --config
    Then each FeatureModel lists every parameter with its path, default and value
```
