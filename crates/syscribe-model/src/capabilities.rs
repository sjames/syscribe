//! Model-format capabilities (GH #629, `ADR-SYS-CAPS-001`, `REQ-TRS-CAPS-002`): one registry of what each release
//! added that a model can say — fields, element types, `.syscribe.toml` keys, value forms — so that
//!
//! * `syscribe capabilities --json` reports it (`modelFormat`; presence means "this build reads it"),
//! * a model requires a capability by name (`[syscribe] requires = [...]`, [`crate::min_version::check`]), and
//! * `validate` warns `W329` when a model uses a capability it neither requires nor gets from its `minVersion`.
//!
//! There is no second list. A new entry is part of the definition of done of any change after which a model can
//! say something an older release ignores (the discoverability checklist, `docs/releases/process.md`).
//!
//! `covers` strings: `<Type>.<field>` (`*` for any type), `type:<Type>`, `config:[<table>] [<key>]`, and
//! `value:<path>` for a new value form of an existing key.

use crate::element::{ElementType, RawElement};
use serde_yaml::Value as Y;

/// One model-format capability.
pub struct Capability {
    /// camelCase, naming what an author can write — never an issue number.
    pub name: &'static str,
    /// The first release that reads it.
    pub since: &'static str,
    /// What it adds.
    pub covers: &'static [&'static str],
    /// The GH issue(s) or ADR.
    pub reference: &'static str,
    /// Does an element use it? `None` when no element field shows it.
    pub uses_element: Option<fn(&RawElement) -> bool>,
    /// Does `.syscribe.toml` use it? `None` when no key shows it.
    pub uses_config: Option<fn(&toml::Table) -> bool>,
}

impl Capability {
    /// `since` as numbers.
    pub fn since_version(&self) -> [u64; 3] {
        crate::min_version::parse_version(self.since).unwrap_or([0, 0, 0])
    }
}

fn table<'a>(t: &'a toml::Table, name: &str) -> Option<&'a toml::Table> {
    t.get(name).and_then(toml::Value::as_table)
}

fn has_key(t: &toml::Table, table_name: &str, keys: &[&str]) -> bool {
    table(t, table_name).is_some_and(|tb| keys.iter().any(|k| tb.contains_key(*k)))
}

fn evidence_has(e: &RawElement, key: &str) -> bool {
    e.frontmatter.evidence.iter().flatten().any(|v| v.as_mapping().is_some_and(|m| m.contains_key(Y::String(key.into()))))
}

/// A `LoopAction` with `loopKind: loop` anywhere in `list` or the blocks nested in it (GH #580).
fn has_unconditional_loop(list: &[Y]) -> bool {
    list.iter().filter_map(Y::as_mapping).any(|m| {
        m.get("loopKind").and_then(Y::as_str) == Some("loop")
            || ["then", "else", "body", "subActions"].iter().any(|k| m.get(*k).and_then(Y::as_sequence).is_some_and(|l| has_unconditional_loop(l)))
    })
}

/// A `features:` list (at any nesting) with a `{{…}}` value, or same-name entries gated by `appliesWhen:` (GH #601).
fn has_variant_value(list: &[Y]) -> bool {
    let mut gated_names: Vec<&str> = Vec::new();
    let mut names: Vec<&str> = Vec::new();
    for m in list.iter().filter_map(Y::as_mapping) {
        if m.get("value").and_then(Y::as_str).is_some_and(|v| v.contains("{{")) {
            return true;
        }
        if let Some(n) = m.get("name").and_then(Y::as_str) {
            if names.contains(&n) && (gated_names.contains(&n) || m.contains_key("appliesWhen")) {
                return true;
            }
            names.push(n);
            if m.contains_key("appliesWhen") {
                gated_names.push(n);
            }
        }
        if m.get("features").and_then(Y::as_sequence).is_some_and(|l| has_variant_value(l)) {
            return true;
        }
    }
    false
}

/// A `range:` with a `*` end that parses (GH #628): `AttributeDef.range`, or a `features:` entry's at any nesting.
fn has_one_sided_range(e: &RawElement) -> bool {
    fn one_sided(v: Option<&Y>) -> bool {
        v.and_then(Y::as_str).is_some_and(|r| r.contains('*') && crate::data_types::Interval::parse(r).is_some())
    }
    fn in_entries(list: &[Y]) -> bool {
        list.iter().filter_map(Y::as_mapping).any(|m| one_sided(m.get("range")) || m.get("features").and_then(Y::as_sequence).is_some_and(|l| in_entries(l)))
    }
    // Entries of these declare stereotype attributes or feature parameters, whose `range:` is another grammar.
    let exempt = matches!(e.frontmatter.element_type, Some(ElementType::MetadataDef | ElementType::FeatureDef | ElementType::FeatureModel));
    (e.frontmatter.element_type == Some(ElementType::AttributeDef) && one_sided(e.frontmatter.range.as_ref())) || (!exempt && e.frontmatter.features.as_deref().is_some_and(in_entries))
}

const fn cap(name: &'static str, since: &'static str, covers: &'static [&'static str], reference: &'static str) -> Capability {
    Capability { name, since, covers, reference, uses_element: None, uses_config: None }
}

/// Every model-format capability this build reads, oldest first within the backfill (GH #629 decision 7).
pub const REGISTRY: &[Capability] = &[
    Capability {
        uses_element: Some(|e| e.frontmatter.amendments.is_some()),
        ..cap("amendments", "0.59.0", &["ADR.amendments", "Requirement.amendments"], "GH #454")
    },
    Capability {
        uses_element: Some(|e| {
            e.frontmatter.element_type == Some(ElementType::FeatureDef)
                && e.frontmatter.parameters.iter().flatten().any(|p| p.get("derivedFrom").and_then(Y::as_str).is_some())
        }),
        ..cap("parameterDerivedFrom", "0.61.0", &["FeatureDef.parameters[].derivedFrom"], "GH #490")
    },
    Capability {
        uses_element: Some(|e| e.frontmatter.element_type == Some(ElementType::CalculationDef) && e.frontmatter.build_var.is_some()),
        ..cap("calculationBuildVar", "0.61.0", &["CalculationDef.buildVar"], "GH #492")
    },
    Capability {
        uses_element: Some(|e| e.frontmatter.link_provenance.is_some() || e.frontmatter.element_link_provenance.is_some()),
        uses_config: Some(|t| has_key(t, "traceability", &["require_reviewed_links", "requireReviewedLinks", "unattributed_links", "unattributedLinks"])),
        ..cap(
            "linkProvenance",
            "0.67.0",
            &["*.linkProvenance", "*.elementLinkProvenance", "config:[traceability] require_reviewed_links", "config:[traceability] unattributed_links"],
            "GH #552, #575",
        )
    },
    Capability { uses_element: Some(|e| e.frontmatter.element_baselines.is_some()), ..cap("filelessBaselines", "0.67.0", &["Package.elementBaselines"], "GH #573") },
    Capability {
        uses_element: Some(|e| e.frontmatter.references.is_some() || e.frontmatter.crosses.is_some()),
        ..cap("usageSubsetting", "0.67.0", &["*.references", "*.crosses"], "GH #580")
    },
    Capability {
        uses_element: Some(|e| e.frontmatter.sub_actions.as_deref().is_some_and(has_unconditional_loop)),
        ..cap("unconditionalLoop", "0.67.0", &["value:subActions[].loopKind=loop"], "GH #580")
    },
    Capability { uses_config: Some(|t| t.contains_key("units")), ..cap("unitTable", "0.67.0", &["config:[units]"], "GH #559, #562") },
    Capability { uses_element: Some(|e| e.frontmatter.budget_checks.is_some()), ..cap("budgetVerification", "0.67.0", &["Requirement.budgetChecks"], "GH #565") },
    Capability { uses_element: Some(|e| evidence_has(e, "repo")), ..cap("commitEvidenceRepo", "0.67.0", &["PlanningItem.evidence[].repo"], "GH #588") },
    Capability {
        uses_element: Some(|e| {
            e.frontmatter.ears_pattern.is_some()
                || e.frontmatter.lint_waivers.is_some()
                || matches!(e.frontmatter.element_type, Some(ElementType::Term) | Some(ElementType::Glossary))
        }),
        uses_config: Some(|t| t.contains_key("reqLint") || t.contains_key("req_lint")),
        ..cap(
            "requirementLint",
            "0.67.0",
            &[
                "Requirement.earsPattern",
                "Requirement.lintWaivers",
                "type:Term",
                "type:Glossary",
                "Term.synonyms",
                "Term.acronym",
                "Term.avoid",
                "Term.replacedBy",
                "Glossary.terms",
                "config:[reqLint]",
            ],
            "GH #586",
        )
    },
    Capability { uses_config: Some(|t| has_key(t, "results", crate::evidence_transfer::KEYS)), ..cap("evidenceTransfer", "0.67.0", &["config:[results] transfer"], "GH #584") },
    Capability { uses_config: Some(|t| has_key(t, "agents", &["claim_ttl"])), ..cap("claimLease", "0.67.0", &["config:[agents] claim_ttl"], "GH #485") },
    Capability {
        uses_element: Some(|e| e.frontmatter.blocked_by.iter().flatten().any(|b| b.contains("#Q"))),
        ..cap("blockedByQuestion", "0.67.0", &["value:PlanningItem.blockedBy[]=PI-X#Qn"], "GH #595")
    },
    Capability { uses_element: Some(|e| e.frontmatter.is_complete.is_some()), ..cap("usageCompleteness", "0.67.0", &["*.isComplete"], "GH #599, #614") },
    Capability {
        uses_element: Some(|e| e.frontmatter.features.as_deref().is_some_and(has_variant_value)),
        ..cap("entryValuePlaceholders", "0.67.0", &["value:features[].value{{}}", "value:features[] same-name entries gated by appliesWhen"], "GH #601, #625")
    },
    Capability {
        uses_element: Some(|e| e.frontmatter.element_type == Some(ElementType::PlanningItem) && e.frontmatter.priority.is_some()),
        ..cap("planningPriority", "0.67.0", &["PlanningItem.priority"], "GH #622")
    },
    Capability {
        uses_element: Some(|e| e.frontmatter.acceptance.is_some() || evidence_has(e, "criterion")),
        ..cap("planningAcceptance", "0.67.0", &["PlanningItem.acceptance", "PlanningItem.evidence[].criterion"], "GH #624")
    },
    Capability {
        uses_element: Some(has_one_sided_range),
        ..cap("oneSidedRange", "0.67.0", &["value:AttributeDef.range=[lo, *)|(*, hi]|lo..*|*..hi", "value:features[].range=[lo, *)|(*, hi]|lo..*|*..hi"], "GH #628")
    },
    Capability {
        uses_config: Some(|t| has_key(t, "variability", &["residual_constraints", "residualConstraints"])),
        ..cap("residualConstraints", "0.67.0", &["config:[variability] residual_constraints"], "GH #632")
    },
    Capability {
        // GH #649: an older syscribe keeps a gated sub-state or transition in every product (0.68.0 and 0.69.0
        // say so with `W047`, earlier ones say nothing).
        uses_element: Some(|e| crate::variant_values::state_entries_gated(&e.frontmatter)),
        ..cap("stateEntryConditions", "0.70.0", &["value:subStates[].appliesWhen", "value:transitions[].appliesWhen"], "GH #649")
    },
    Capability {
        // GH #644: before 0.69.0 the annotation was read on a part and a requirement only, so an older
        // syscribe keeps these elements and connections in every product.
        uses_element: Some(|e| {
            let sysml = e.file_path.ends_with(".sysml") || e.file_path.ends_with(".kerml");
            let read_before = matches!(
                e.frontmatter.element_type,
                Some(ElementType::PartDef | ElementType::Part | ElementType::RequirementDef | ElementType::Requirement)
            );
            sysml
                && (e.frontmatter.applies_when.is_some() && !read_before
                    || e.frontmatter.connections.iter().flatten().any(|c| c.as_mapping().is_some_and(|m| m.contains_key("appliesWhen"))))
        }),
        ..cap(
            "sysmlFeatureConditions",
            "0.69.0",
            &["value:@SyscribeFeature in any definition, usage or package of a SysML submodel", "value:@SyscribeFeature in a connect statement"],
            "GH #644",
        )
    },
    Capability {
        uses_config: Some(|t| has_key(t, "variability", &["interaction_coverage", "interactionCoverage"])),
        ..cap("interactionCoverage", "0.68.0", &["config:[variability] interaction_coverage"], "GH #620, ADR-SYS-SAMPLE-001")
    },
    Capability {
        uses_element: Some(|e| e.frontmatter.element_type == Some(ElementType::TestCase) && crate::sm_scen::uses_action_steps(&e.doc)),
        ..cap(
            "actionRanSteps",
            "0.67.0",
            &[
                "step:Then action <A> ran|did not run|ran <n> times",
                "step:Then the actions <A>, <B> ran in this order",
                "step:Then <part> ran action <A>|did not run action <A>|ran action <A> <n> times",
                "step:Then <part> ran the actions <A>, <B> in this order",
            ],
            "GH #635",
        )
    },
    Capability {
        uses_element: Some(|e| e.frontmatter.element_type == Some(ElementType::Configuration) && e.frontmatter.overrides.is_some()),
        ..cap("configurationOverrides", "0.67.0", &["Configuration.overrides"], "GH #626")
    },
    // A change of meaning, not a key: nothing in a model shows it, so it is only ever named in `requires`.
    cap("effectiveSelection", "0.67.0", &["value:Configuration.features implied ancestors and mandatory members"], "GH #623"),
    Capability {
        uses_element: Some(|e| {
            e.frontmatter.element_type == Some(ElementType::FeatureDef)
                && e.frontmatter.parameters.iter().flatten().any(|p| p.as_mapping().is_some_and(|m| m.contains_key("drives")))
        }),
        ..cap("parameterDrives", "0.67.0", &["FeatureDef.parameters[].drives"], "GH #618, ADR-SYS-HPLE-002")
    },
    // Only a peer model shows it, so it is only ever named in `requires`.
    cap(
        "crossTierConstraints",
        "0.67.0",
        &["value:FeatureDef.requires|excludes naming a FeatureDef of a subConfigurations: lower tier", "value:FeatureModel.crossTreeConstraints[] naming a FeatureDef of a subConfigurations: lower tier"],
        "GH #618, ADR-SYS-HPLE-002",
    ),
    Capability {
        uses_element: Some(|e| matches!(e.frontmatter.element_type, Some(ElementType::Package | ElementType::LibraryPackage)) && e.frontmatter.exports.is_some()),
        ..cap("featureExports", "0.67.0", &["Package.exports", "LibraryPackage.exports"], "GH #618, ADR-SYS-HPLE-002")
    },
    // An older release reports W047 on every `realisedAt:` and W757 on `[variability] build_stage`, and checks no
    // build variable against the binding windows (ADR-SYS-BT-003).
    Capability {
        uses_element: Some(|e| e.frontmatter.realised_at.is_some()),
        uses_config: Some(|t| has_key(t, "variability", &["build_stage", "buildStage"])),
        ..cap("realisationStage", "0.67.0", &["*.realisedAt", "config:[variability] build_stage"], "GH #616, ADR-SYS-BT-003")
    },
    // An older release accepts any `status:` on a FeatureDef without reading it (a retired feature stays selectable,
    // no E246/W236), and reports W047 on `replacedBy:` (ADR-SYS-FEATLIFE-001).
    Capability {
        uses_element: Some(|e| {
            e.frontmatter.element_type == Some(crate::element::ElementType::FeatureDef)
                && (e.frontmatter.status.is_some() || e.frontmatter.replaced_by.is_some())
        }),
        ..cap(
            "featureLifecycle",
            "0.67.0",
            &["FeatureDef.status", "FeatureDef.replacedBy", "FeatureModel.featureTree[].status", "FeatureModel.featureTree[].replacedBy"],
            "GH #620, ADR-SYS-FEATLIFE-001",
        )
    },
    // Nothing in a model shows it: a model whose generator reads `variability.guards[]` names it in `requires`, so an
    // older release, which sends no guards and checks nothing at run time, is refused (ADR-SYS-GEN-003).
    cap(
        "runtimeGuards",
        "0.67.0",
        &["value:generator request variability.guards[]", "value:params check --json findings[].guard"],
        "GH #620, ADR-SYS-GEN-003",
    ),
    // A model that declares element types needs a release that reads `[types]`; an older one reports E005 on
    // every element of them (ADR-SYS-USERTYPE-001 D6).
    Capability {
        uses_config: Some(|t| t.contains_key("types")),
        ..cap(
            "userTypes",
            "0.67.0",
            &[
                "config:[types]",
                "type:<declared type>",
                "value:custom_fields typed by [types.<Name>.fields]",
                "value:[linkTypes].sourceTypes|targetTypes naming a declared type",
                "value:[ids.prefixes] keyed by a declared type",
            ],
            "GH #637, ADR-SYS-USERTYPE-001",
        )
    },
    // Recurring checks and expiry dates (ADR-SYS-RECUR-001): an older release reports W047 on `recurs:`/
    // `completions:`/`repeats:` and W770 on the `[types]` keys, and has no `due`.
    Capability {
        uses_element: Some(|e| e.frontmatter.recurs.is_some() || e.frontmatter.completions.is_some() || e.frontmatter.repeats.is_some()),
        uses_config: Some(|t| {
            t.contains_key("due")
                || t.get("types").and_then(|v| v.as_table()).is_some_and(|types| {
                    types.values().filter_map(|d| d.as_table()).any(|d| {
                        d.contains_key("recurs")
                            || d.contains_key("doneField")
                            || d.get("fields").and_then(|f| f.as_table()).is_some_and(|f| f.values().filter_map(|x| x.as_table()).any(|x| x.contains_key("expires")))
                    })
                })
        }),
        ..cap(
            "recurrence",
            "0.67.0",
            &[
                "TestCase.recurs",
                "PlanningItem.recurs",
                "PlanningItem.completions",
                "ReviewRecord.recurs",
                "ReviewRecord.repeats",
                "config:[due]",
                "config:[types.<Name>] recurs|doneField",
                "config:[types.<Name>.fields.<f>] expires|lead",
                "value:<declared type>.recurs|completions",
            ],
            "GH #638, ADR-SYS-RECUR-001",
        )
    },
];

/// The capability called `name`.
pub fn find(name: &str) -> Option<&'static Capability> {
    REGISTRY.iter().find(|c| c.name == name)
}

/// Every capability name.
pub fn names() -> impl Iterator<Item = &'static str> {
    REGISTRY.iter().map(|c| c.name)
}

/// `modelFormat` of `capabilities --json`: `{ <name>: { since, covers, ref } }`.
pub fn model_format_json() -> serde_json::Value {
    let mut m = serde_json::Map::new();
    for c in REGISTRY {
        m.insert(c.name.to_string(), serde_json::json!({ "since": c.since, "covers": c.covers, "ref": c.reference }));
    }
    serde_json::Value::Object(m)
}

/// The closest capability name to `word`, when it is a plausible typo.
pub fn did_you_mean(word: &str) -> Option<&'static str> {
    let lower = word.to_lowercase();
    names()
        .map(|n| (crate::hints::edit_distance(&lower, &n.to_lowercase()), n))
        .filter(|(d, _)| *d <= (word.chars().count() / 3).max(2))
        .min_by_key(|(d, _)| *d)
        .map(|(_, n)| n)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TC-TRS-CAPS-004 (`REQ-TRS-CAPS-004`): a `since` above this binary's own core version is a contradiction (it
    /// is what made `W329` advise 0.67.0 on a 0.66.0 main).
    #[test]
    fn no_capability_is_newer_than_this_binary() {
        let me = crate::min_version::parse_version(env!("CARGO_PKG_VERSION")).unwrap();
        for c in REGISTRY {
            assert!(crate::min_version::parse_version(c.since).is_some(), "{}: since {:?} is a version", c.name, c.since);
            assert!(c.since_version() <= me, "{} claims since {} but this is {}", c.name, c.since, env!("CARGO_PKG_VERSION"));
        }
    }

    #[test]
    fn names_are_unique_camel_case_and_entries_complete() {
        let mut seen = std::collections::HashSet::new();
        for c in REGISTRY {
            assert!(seen.insert(c.name), "duplicate {}", c.name);
            assert!(c.name.starts_with(|ch: char| ch.is_ascii_lowercase()) && c.name.chars().all(|ch| ch.is_ascii_alphanumeric()), "{}", c.name);
            assert!(!c.covers.is_empty() && !c.reference.is_empty(), "{}", c.name);
        }
        assert_eq!(did_you_mean("planningPriorty"), Some("planningPriority"));
        assert_eq!(did_you_mean("zzzzzzzzzzzzzzzzzz"), None);
    }

    /// TC-TRS-CAPS-004 (`REQ-TRS-CAPS-004`): the definition of done names the capability entry.
    #[test]
    fn the_checklist_and_release_template_name_the_capability_entry() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/releases/process.md");
        let doc = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        let checklist = doc.split("## Discoverability checklist").nth(1).expect("a discoverability checklist section");
        assert!(checklist.contains("modelFormat") && checklist.contains("capabilities.rs"), "the checklist names the capability entry");
        assert!(doc.contains("Capabilities:"), "the release-notes template has a Capabilities line");
    }
}
