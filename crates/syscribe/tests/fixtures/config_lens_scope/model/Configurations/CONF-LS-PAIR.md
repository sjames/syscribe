---
type: Configuration
id: CONF-LS-PAIR
name: "Approved, consolidates its twin CONF-LS-DRAFT"
status: approved
featureModel: Features
features:
  Features::Nav: true
subConfigurations:
  - CONF-LS-DRAFT
parameterBindings:
  Features::Brakes.maxBar: 180
---

Valid; the same selection as CONF-LS-DRAFT, which it consolidates (GH #633).
