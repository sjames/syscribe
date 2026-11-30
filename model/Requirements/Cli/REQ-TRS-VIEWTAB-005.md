---
type: Requirement
id: REQ-TRS-VIEWTAB-005
name: "rows: parameters on a FeatureModel lists the parameters of every featureTree entry"
status: approved
reqDomain: software
reqClass: system
tags:
  - cli
  - documents
  - view
---

A table view with `rows: parameters` shall list the parameters a single-file `FeatureModel` declares in `featureTree:` (GH #535).

1. {#rows} An exposed `FeatureModel` gives one row per parameter of each `FeatureDef` under it — declared in its `featureTree:` or as files of its directory — after its own rows, features in qualified-name order and parameters in file order. A feature that is itself exposed is not listed twice.
2. {#feature} A `parameters` row answers to `feature`: the feature's dotted path under its `FeatureModel` (`Heater`, `Heater.Fan`), or the feature's name for a feature that is its own element. `key`, `effectiveValue` and `quantity` behave as for any parameter row, `--config` giving the bound values.
3. {#w504} `rows: <list>` that none of the exposed elements (with a FeatureModel's features, for `parameters`) carries is warning `W504`, for a list the schema knows (`parameters`, `questions`) as for any other.
