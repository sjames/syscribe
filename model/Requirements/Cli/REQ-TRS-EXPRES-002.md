---
type: Requirement
id: REQ-TRS-EXPRES-002
name: "export --resolved lists every parameter a FeatureModel declares"
status: approved
reqDomain: software
reqClass: system
tags:
  - cli
  - documents
  - export
---

`export --resolved` shall give a `FeatureModel` the parameters its features declare, so a document that tables every parameter of the product line needs no loop over `featureTree:` (GH #535).

1. {#rows} A `FeatureModel` carries `parameters`: one row per parameter of each `FeatureDef` under it, declared in its `featureTree:` or as files of its directory, whether or not a Configuration binds it; features in qualified-name order, parameters in file order. It is absent when there are none, and the plain export is unchanged.
2. {#members} A row has `key`, `feature`, `featureId`, `name`, `path` (the feature's dotted path under the model), `unit`, `type`, `range` (`{min, max}`), `bindingTime`, `latestBindingTime`, `description`, `default` and `expression` (a `derivedFrom:`), each when declared.
3. {#value} `value` is the value in the `--config` Configuration, else the fixed, derived or default value, and `null` when the parameter has none.
