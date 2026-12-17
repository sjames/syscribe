//! Claim leases (GH #485, `ADR-SYS-HARNESS-001` decision 3, `REQ-TRS-HARNESS-003`).
//!
//! A `PlanningItem` claim (`claimedBy:`/`claimedAt:`, written by `syscribe claim`) lasts for
//! `[agents] claim_ttl` (default `24h`), measured from `claimedAt`. An expired claim no longer holds
//! the item: `next` offers it, `W311` does not count it as active work, and another agent's `claim`
//! takes it over. `release` and a same-claimant re-claim are unchanged, and there is no new field.
//!
//! ```toml
//! [agents]
//! claim_ttl = "8h"     # a positive whole number and one unit: s, m, h or d (as `[ids] reservation_ttl`)
//! ```
//!
//! A claim whose `claimedAt` is missing or does not parse is never expired: its age cannot be
//! measured, and taking over a claim nobody can date would be a guess (`I910` already flags such a
//! hand-edited claim).

use std::path::Path;

use crate::element::RawElement;
use crate::reserved_ids::{parse_rfc3339, parse_ttl};

/// The default `[agents] claim_ttl`: 24 hours, in seconds.
pub const DEFAULT_CLAIM_TTL_SECS: i64 = 24 * 60 * 60;

/// The state of an item's claim at a given time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claim<'a> {
    /// Claimed and within its lease (or its `claimedAt` cannot be dated).
    Live { by: &'a str, at: Option<&'a str> },
    /// Claimed, but `claimedAt + claim_ttl` is in the past.
    Expired { by: &'a str, at: &'a str },
}

impl<'a> Claim<'a> {
    pub fn by(&self) -> &'a str {
        match self {
            Claim::Live { by, .. } | Claim::Expired { by, .. } => by,
        }
    }

    pub fn is_expired(&self) -> bool {
        matches!(self, Claim::Expired { .. })
    }
}

/// The claim on `e` at `now` (seconds since the epoch) under a lease of `ttl` seconds; `None` when
/// the item carries no (non-blank) `claimedBy`.
pub fn claim(e: &RawElement, ttl: i64, now: i64) -> Option<Claim<'_>> {
    let by = e.frontmatter.claimed_by.as_deref().map(str::trim).filter(|s| !s.is_empty())?;
    let at = e.frontmatter.claimed_at.as_deref().map(str::trim).filter(|s| !s.is_empty());
    match at.and_then(parse_rfc3339) {
        Some(t) if t.saturating_add(ttl) < now => Some(Claim::Expired { by, at: at.unwrap_or_default() }),
        _ => Some(Claim::Live { by, at }),
    }
}

/// A live (unexpired) claimant of `e`, if any.
pub fn live_claimant(e: &RawElement, ttl: i64, now: i64) -> Option<&str> {
    claim(e, ttl, now).filter(|c| !c.is_expired()).map(|c| c.by())
}

/// The problem with a `claim_ttl` value, in the `[agents]` warning style (`W762`), or its seconds.
pub fn parse_value(v: &toml::Value) -> Result<i64, String> {
    v.as_str().and_then(parse_ttl).ok_or_else(|| {
        format!(
            "[agents] claim_ttl {v} is malformed (expected a positive whole number and a unit, as in \"24h\", \"30m\", \"7d\" or \"90s\") — the default of 24h applies"
        )
    })
}

/// The configured `[agents] claim_ttl` of the model at `model_root`, in seconds; the default when
/// it is absent or malformed (the malformed value is reported by `validate` as `W762`).
pub fn ttl_config(model_root: &Path) -> i64 {
    let Ok(text) = std::fs::read_to_string(model_root.join(".syscribe.toml")) else { return DEFAULT_CLAIM_TTL_SECS };
    let Ok(table) = text.parse::<toml::Table>() else { return DEFAULT_CLAIM_TTL_SECS };
    table
        .get("agents")
        .and_then(|a| a.as_table())
        .and_then(|a| a.get("claim_ttl"))
        .and_then(|v| parse_value(v).ok())
        .unwrap_or(DEFAULT_CLAIM_TTL_SECS)
}

/// `secs` as the shortest exact `claim_ttl` spelling (`86400` -> `24h`... `1d`; `90` -> `90s`).
pub fn format_ttl(secs: i64) -> String {
    for (unit, n) in [("d", 86_400), ("h", 3600), ("m", 60)] {
        if secs > 0 && secs % n == 0 {
            return format!("{}{unit}", secs / n);
        }
    }
    format!("{secs}s")
}

/// Seconds since the epoch, now.
pub fn now() -> i64 {
    crate::reserved_ids::now_epoch()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::RawElement;

    fn pi(fm: &str) -> RawElement {
        let yaml = format!("type: PlanningItem\nid: PI-L-001\nname: L\nstatus: todo\n{fm}");
        RawElement {
            qualified_name: "PI-L-001".into(),
            file_path: "PI-L-001.md".into(),
            frontmatter: serde_yaml::from_str(&yaml).expect("yaml parse"),
            doc: String::new(),
            parse_issue: None,
            derived: Default::default(),
            derive_findings: vec![],
            locale_docs: Default::default(),
            about_notes: Default::default(),
            imported: None,
        }
    }

    #[test]
    fn a_claim_expires_after_its_ttl() {
        let e = pi("claimedBy: a\nclaimedAt: \"2026-01-01T00:00:00Z\"\n");
        let t0 = parse_rfc3339("2026-01-01T00:00:00Z").unwrap();
        assert_eq!(claim(&e, 3600, t0 + 3600), Some(Claim::Live { by: "a", at: Some("2026-01-01T00:00:00Z") }));
        assert_eq!(claim(&e, 3600, t0 + 3601), Some(Claim::Expired { by: "a", at: "2026-01-01T00:00:00Z" }));
        assert_eq!(live_claimant(&e, 3600, t0 + 3601), None);
        assert_eq!(live_claimant(&e, 3600, t0), Some("a"));
    }

    #[test]
    fn an_undatable_claim_never_expires_and_no_claim_is_none() {
        let e = pi("claimedBy: a\n");
        assert_eq!(claim(&e, 1, i64::MAX / 2), Some(Claim::Live { by: "a", at: None }));
        let e = pi("claimedBy: a\nclaimedAt: yesterday\n");
        assert!(!claim(&e, 1, i64::MAX / 2).unwrap().is_expired());
        assert_eq!(claim(&pi(""), 1, 0), None);
        assert_eq!(claim(&pi("claimedBy: \"  \"\n"), 1, 0), None);
    }

    #[test]
    fn ttl_values_share_the_reservation_parser() {
        assert_eq!(parse_value(&toml::Value::String("8h".into())), Ok(8 * 3600));
        assert!(parse_value(&toml::Value::String("8 hours".into())).unwrap_err().contains("[agents] claim_ttl"));
        assert!(parse_value(&toml::Value::Integer(5)).is_err());
        assert_eq!(format_ttl(86_400), "1d");
        assert_eq!(format_ttl(7200), "2h");
        assert_eq!(format_ttl(90), "90s");
    }
}
