//! The minimum syscribe version a model needs (GH #496, `REQ-TRS-MINVER-001`).
//!
//! `[syscribe] minVersion = "0.61.0"` (or `">=0.61.0"`) in `<model_root>/.syscribe.toml` declares the
//! oldest syscribe that understands the model. A syscribe older than that refuses to load it
//! ([`check`]): an older one would ignore the fields it does not know, so `validate` would pass and
//! `build-config` would silently export fewer variables. `validate` warns (`W329`) when the model
//! uses a feature newer than the declared minimum ([`findings`]), so the minimum is raised when the
//! feature starts being used.
//!
//! Versions older than the one that introduced the key cannot know it; the refusal protects every
//! raise from then on.
//!
//! GH #629 (`REQ-TRS-MINVER-002`): `[syscribe] requires = ["planningPriority", …]` names the model-format
//! capabilities ([`crate::capabilities`]) the model needs; a build without one refuses it the same way. `W329` then
//! advises `requires`, naming the capability.

use std::path::Path;

use crate::element::RawElement;
use crate::validator::{Finding, Severity};

/// A declared minimum, as written and as numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinVersion {
    pub declared: String,
    pub min: [u64; 3],
}

/// `1.2.3`, `1.2` or `v1.2.3` (a pre-release or build suffix is ignored) as numbers.
pub fn parse_version(text: &str) -> Option<[u64; 3]> {
    let t = text.trim().trim_start_matches('v');
    let core = t.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let mut out = [0u64; 3];
    for slot in out.iter_mut() {
        match parts.next() {
            Some(p) => *slot = p.parse().ok()?,
            None => break,
        }
    }
    if parts.next().is_some() || core.is_empty() {
        return None;
    }
    Some(out)
}

/// The `[syscribe] minVersion` of `<model_root>/.syscribe.toml`: `Ok(None)` when none is declared, an error
/// naming the file when the value is neither a version nor `>=<version>`.
pub fn load(model_root: &Path) -> Result<Option<MinVersion>, String> {
    let path = model_root.join(".syscribe.toml");
    let Ok(text) = std::fs::read_to_string(&path) else { return Ok(None) };
    let Ok(doc) = text.parse::<toml::Table>() else { return Ok(None) };
    let Some(table) = doc.get("syscribe").and_then(|v| v.as_table()) else { return Ok(None) };
    let Some(value) = table.get("minVersion").or_else(|| table.get("min_version")) else { return Ok(None) };
    let declared = value.as_str().map(str::to_string);
    let parsed = declared.as_deref().and_then(|d| parse_version(d.trim().strip_prefix(">=").unwrap_or(d.trim())));
    match (declared, parsed) {
        (Some(declared), Some(min)) => Ok(Some(MinVersion { declared, min })),
        _ => Err(format!(
            "{}: [syscribe] minVersion must be a version such as \"0.61.0\" or a requirement \">=0.61.0\"",
            path.display()
        )),
    }
}

/// The `[syscribe] requires` list of `<model_root>/.syscribe.toml` (GH #629): `Ok(None)` when none is declared, an
/// error naming the file when it is not a list of strings.
pub fn load_requires(model_root: &Path) -> Result<Option<Vec<String>>, String> {
    let path = model_root.join(".syscribe.toml");
    let Ok(text) = std::fs::read_to_string(&path) else { return Ok(None) };
    let Ok(doc) = text.parse::<toml::Table>() else { return Ok(None) };
    let Some(table) = doc.get("syscribe").and_then(|v| v.as_table()) else { return Ok(None) };
    let Some(value) = table.get("requires") else { return Ok(None) };
    let list = value.as_array().and_then(|a| a.iter().map(|v| v.as_str().map(str::to_string)).collect::<Option<Vec<_>>>());
    match list {
        Some(l) => Ok(Some(l)),
        None => Err(format!(
            "{}: [syscribe] requires must be a list of capability names such as [\"planningPriority\"] (`syscribe capabilities` lists them)",
            path.display()
        )),
    }
}

/// Refuse a model that needs a newer syscribe than `running` (`minVersion`) or a capability this build does not
/// have (`requires`, GH #629): the message names the versions, or each missing capability with a did-you-mean.
pub fn check(model_root: &Path, running: &str) -> Result<Option<MinVersion>, String> {
    let declared = load(model_root)?;
    let requires = load_requires(model_root)?;
    if let (Some(m), Some(now)) = (&declared, parse_version(running)) {
        if now < m.min {
            return Err(format!(
                "this model requires syscribe {} but this is syscribe {running} (minVersion in {}); upgrade syscribe",
                m.declared,
                model_root.join(".syscribe.toml").display()
            ));
        }
    }
    let missing: Vec<&String> = requires.iter().flatten().filter(|n| crate::capabilities::find(n).is_none()).collect();
    if !missing.is_empty() {
        let named: Vec<String> = missing
            .iter()
            .map(|n| match crate::capabilities::did_you_mean(n) {
                Some(near) => format!("{n} (did you mean {near}?)"),
                None => n.to_string(),
            })
            .collect();
        return Err(format!(
            "this model requires the {} {}, which syscribe {running} does not have (requires in {}); upgrade syscribe, or run `syscribe capabilities` for the names this one knows",
            if missing.len() == 1 { "capability" } else { "capabilities" },
            named.join(", "),
            model_root.join(".syscribe.toml").display()
        ));
    }
    Ok(declared)
}

/// `W329` — an element, or `.syscribe.toml`, uses a model-format capability ([`crate::capabilities::REGISTRY`]) that
/// the model neither lists in `[syscribe] requires` nor gets from its `minVersion` (a capability whose `since` is at
/// most the declared minimum). Nothing when the model declares neither (both keys are opt-in).
pub fn findings(elements: &[RawElement], model_root: &Path) -> Vec<Finding> {
    let min = load(model_root).ok().flatten();
    let requires = load_requires(model_root).ok().flatten();
    if min.is_none() && requires.is_none() {
        return Vec::new();
    }
    let floor = min.as_ref().map(|m| m.min).unwrap_or([0, 0, 0]);
    let listed = |n: &str| requires.iter().flatten().any(|r| r == n);
    let due: Vec<&crate::capabilities::Capability> =
        crate::capabilities::REGISTRY.iter().filter(|c| c.since_version() > floor && !listed(c.name)).collect();
    let basis = match &min {
        Some(m) => format!("newer than minVersion {}", m.declared),
        None => "and declares no minVersion".to_string(),
    };
    let advice = |c: &crate::capabilities::Capability| {
        format!(
            "uses `{}` (since {}: {}) but .syscribe.toml does not require it ({basis}) — add \"{}\" to [syscribe] requires so a syscribe without it refuses the model",
            c.name,
            c.since,
            c.covers.join(", "),
            c.name
        )
    };
    let mut out = Vec::new();
    let toml_path = model_root.join(".syscribe.toml");
    if let Some(doc) = std::fs::read_to_string(&toml_path).ok().and_then(|t| t.parse::<toml::Table>().ok()) {
        for c in due.iter().filter(|c| c.uses_config.is_some_and(|f| f(&doc))) {
            out.push(Finding { code: "W329", file: toml_path.display().to_string(), message: format!(".syscribe.toml {}", advice(c)), severity: Severity::Warning });
        }
    }
    for e in elements {
        for c in due.iter().filter(|c| c.uses_element.is_some_and(|f| f(e))) {
            out.push(Finding { code: "W329", file: e.file_path.clone(), message: format!("'{}' {}", e.qualified_name, advice(c)), severity: Severity::Warning });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_parse_and_order() {
        assert_eq!(parse_version("0.61.0"), Some([0, 61, 0]));
        assert_eq!(parse_version("v1.2"), Some([1, 2, 0]));
        assert_eq!(parse_version("1.2.3-rc.1"), Some([1, 2, 3]));
        assert_eq!(parse_version("1.2.3.4"), None);
        assert_eq!(parse_version("x"), None);
        assert!(parse_version("0.60.9") < parse_version("0.61.0"));
        assert!(parse_version("0.100.0") > parse_version("0.61.0"));
        // GH #629: pre-release and build metadata never take part in a comparison.
        assert_eq!(parse_version("0.67.0-dev"), Some([0, 67, 0]));
        assert_eq!(parse_version("0.67.0-dev+9cf454ce.dirty"), Some([0, 67, 0]));
        assert_eq!(parse_version("0.67.0+9cf454ce"), Some([0, 67, 0]));
    }
}
