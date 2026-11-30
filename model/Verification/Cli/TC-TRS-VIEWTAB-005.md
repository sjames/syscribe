---
id: TC-TRS-VIEWTAB-005
type: TestCase
testLevel: L3
status: active
name: "Verify rows: parameters lists the parameters of a FeatureModel's featureTree"
verifies:
  - REQ-TRS-VIEWTAB-005
sourceFile: repo:crates/syscribe/tests/view_table.rs
testFunctions:
  - parameter_rows_of_a_feature_model_tree
  - parameter_rows_of_a_directory_feature_model_without_duplicates
  - rows_naming_a_schema_list_no_exposed_element_has_is_w504
---

```gherkin
Feature: Verify rows: parameters lists the parameters of a FeatureModel's featureTree (TC-TRS-VIEWTAB-005)

  Scenario: Parameters of a single-file feature model
    Given a FeatureModel whose featureTree declares parameters, and a Configuration binding them
    When a view exposing the FeatureModel with rows: parameters is rendered with and without --config
    Then one row per parameter with its feature path and the bound values
```
