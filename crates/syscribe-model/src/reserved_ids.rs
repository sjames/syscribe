//! Reserved stable ids (GH #432, REQ-TRS-IDRESERVE-001).
//!
//! `next-id <prefix> --reserve` records the ids it hands out, so two callers that ask before
//! either has written its element never get the same id. The store is one JSON file:
//!
//! - in a git repository, `<git common dir>/syscribe/reserved-ids.json` — shared by every worktree
//!   of the clone, and never committed;
//! - outside git, `<model root>/.syscribe/reserved-ids.json`.
//!
//! Reservations are kept per model root, keyed by the model root's path relative to the
//! repository's top level (`.` for the top level itself), because `next-id` numbers the ids of one
//! model. A read-modify-write holds an exclusive lock on `reserved-ids.json.lock` beside the store
//! and replaces the store by writing a temporary file and renaming it.
//!
//! A reservation ends when an element with its id exists, when it is released, or when it is older
//! than `[ids] reservation_ttl` (default 24 h); [`prune`] drops the first and the last on every
//! `next-id` run. `validate` reports an expired reservation with no element as `I012`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::element::RawElement;

/// The default `[ids] reservation_ttl`: 24 hours, in seconds.
pub const DEFAULT_TTL_SECS: i64 = 24 * 60 * 60;

/// The store's file name.
pub const STORE_FILE: &str = "reserved-ids.json";

/// A failure reading or writing the store.
#[derive(Debug, thiserror::Error)]
pub enum ReserveError {
    #[error("cannot {action} {path}: {source}")]
    Io { action: &'static str, path: String, source: std::io::Error },
    #[error("{path} is not a reservation store: {source}")]
    Parse { path: String, source: serde_json::Error },
}

fn io<'a>(action: &'static str, path: &'a Path) -> impl FnOnce(std::io::Error) -> ReserveError + 'a {
    move |source| ReserveError::Io { action, path: path.display().to_string(), source }
}

/// One reserved id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reservation {
    pub id: String,
    /// Who reserved it (`--by`), when given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// When it was reserved, RFC 3339 UTC.
    pub at: String,
}

impl Reservation {
    /// When it expires (seconds since the epoch), under `ttl`; `None` when `at` does not parse.
    pub fn expires(&self, ttl: i64) -> Option<i64> {
        parse_rfc3339(&self.at).map(|t| t.saturating_add(ttl))
    }

    /// True when it is older than `ttl` at `now`. A reservation whose time does not parse is expired.
    pub fn is_expired(&self, ttl: i64, now: i64) -> bool {
        self.expires(ttl).is_none_or(|e| e <= now)
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct StoreFile {
    #[serde(default)]
    version: u32,
    /// Model key → reservations, in the order made.
    #[serde(default)]
    models: BTreeMap<String, Vec<Reservation>>,
}

/// Where a model's reservations are stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// The store file.
    pub path: PathBuf,
    /// The model's key in it.
    pub key: String,
}

impl Location {
    fn lock_path(&self) -> PathBuf {
        let mut p = self.path.clone().into_os_string();
        p.push(".lock");
        PathBuf::from(p)
    }
}

/// Where the reservations of the model at `model_root` live (cached per model root).
pub fn locate(model_root: &Path) -> Location {
    static CACHE: Mutex<Option<HashMap<PathBuf, Location>>> = Mutex::new(None);
    let root = std::fs::canonicalize(model_root).unwrap_or_else(|_| model_root.to_path_buf());
    if let Ok(guard) = CACHE.lock() {
        if let Some(l) = guard.as_ref().and_then(|m| m.get(&root)) {
            return l.clone();
        }
    }
    let loc = locate_uncached(&root);
    if let Ok(mut guard) = CACHE.lock() {
        guard.get_or_insert_with(HashMap::new).insert(root, loc.clone());
    }
    loc
}

fn locate_uncached(root: &Path) -> Location {
    let fallback = || Location { path: root.join(".syscribe").join(STORE_FILE), key: ".".to_string() };
    let Some(out) = crate::config::git_output(root, &["rev-parse", "--path-format=absolute", "--show-toplevel", "--git-common-dir"]) else {
        return fallback();
    };
    let mut lines = out.lines();
    let (Some(top), Some(common)) = (lines.next(), lines.next()) else { return fallback() };
    let top = std::fs::canonicalize(top.trim()).unwrap_or_else(|_| PathBuf::from(top.trim()));
    let common = PathBuf::from(common.trim());
    let common = if common.is_absolute() { common } else { root.join(common) };
    let key = match root.strip_prefix(&top) {
        Ok(rel) if rel.as_os_str().is_empty() => ".".to_string(),
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => return fallback(),
    };
    Location { path: common.join("syscribe").join(STORE_FILE), key }
}

fn load(path: &Path) -> Result<StoreFile, ReserveError> {
    match std::fs::read_to_string(path) {
        Ok(text) if text.trim().is_empty() => Ok(StoreFile::default()),
        Ok(text) => serde_json::from_str(&text).map_err(|source| ReserveError::Parse { path: path.display().to_string(), source }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(StoreFile::default()),
        Err(e) => Err(io("read", path)(e)),
    }
}

/// The model's reservations, read without the lock (a reader never sees a partial file: writes
/// rename a complete one into place). Empty when there is no store.
pub fn read(loc: &Location) -> Result<Vec<Reservation>, ReserveError> {
    Ok(load(&loc.path)?.models.remove(&loc.key).unwrap_or_default())
}

/// Run `f` on the model's reservations under the store's exclusive lock and write the result back
/// when it changed. With `create` false and no store yet, `f` sees an empty list and nothing is
/// created (a plain `next-id` leaves no trace).
pub fn update<T>(loc: &Location, create: bool, f: impl FnOnce(&mut Vec<Reservation>) -> T) -> Result<T, ReserveError> {
    let dir = loc.path.parent().unwrap_or(Path::new("."));
    if !create && !loc.path.exists() {
        return Ok(f(&mut Vec::new()));
    }
    std::fs::create_dir_all(dir).map_err(io("create", dir))?;
    let lock_path = loc.lock_path();
    let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&lock_path).map_err(io("open", &lock_path))?;
    lock.lock().map_err(io("lock", &lock_path))?;
    let result = (|| {
        let mut store = load(&loc.path)?;
        let mut list = store.models.remove(&loc.key).unwrap_or_default();
        let before = list.clone();
        let out = f(&mut list);
        if list != before {
            if !list.is_empty() {
                store.models.insert(loc.key.clone(), list);
            }
            store.version = 1;
            write_atomic(&loc.path, &store)?;
        }
        Ok(out)
    })();
    let _ = lock.unlock();
    result
}

fn write_atomic(path: &Path, store: &StoreFile) -> Result<(), ReserveError> {
    let tmp = path.with_file_name(format!("{STORE_FILE}.tmp.{}", std::process::id()));
    let text = serde_json::to_string_pretty(store).map_err(|source| ReserveError::Parse { path: path.display().to_string(), source })?;
    let mut f = std::fs::File::create(&tmp).map_err(io("write", &tmp))?;
    f.write_all(text.as_bytes()).and_then(|_| f.write_all(b"\n")).and_then(|_| f.sync_all()).map_err(io("write", &tmp))?;
    drop(f);
    std::fs::rename(&tmp, path).map_err(io("replace", path))
}

/// Drop from `list` every reservation whose id is `taken` or that has expired; returns the dropped ones.
pub fn prune(list: &mut Vec<Reservation>, taken: &HashSet<&str>, ttl: i64, now: i64) -> Vec<Reservation> {
    let (gone, keep): (Vec<_>, Vec<_>) = std::mem::take(list).into_iter().partition(|r| taken.contains(r.id.as_str()) || r.is_expired(ttl, now));
    *list = keep;
    gone
}

/// `prefix` with exactly one trailing `-`.
pub fn dashed(prefix: &str) -> String {
    format!("{}-", prefix.trim_end_matches('-'))
}

/// The next number after every id in `ids` that is `prefix-<digits>`.
pub fn next_number<'a>(ids: impl IntoIterator<Item = &'a str>, prefix: &str) -> u32 {
    let p = dashed(prefix);
    ids.into_iter().filter_map(|id| id.strip_prefix(&p)?.parse::<u32>().ok()).max().unwrap_or(0) + 1
}

/// `prefix-<n>`, at least three digits.
pub fn format_id(prefix: &str, n: u32) -> String {
    format!("{}{:03}", dashed(prefix), n)
}

/// Reserve the next `count` ids for `prefix` in `list`, after every `taken` id and every id already
/// in `list`; returns them.
pub fn allocate(list: &mut Vec<Reservation>, taken: &[String], prefix: &str, count: u32, by: Option<&str>, now: i64) -> Vec<String> {
    let first = next_number(taken.iter().map(String::as_str).chain(list.iter().map(|r| r.id.as_str())), prefix);
    let at = format_rfc3339(now);
    let ids: Vec<String> = (0..count).map(|i| format_id(prefix, first + i)).collect();
    list.extend(ids.iter().map(|id| Reservation { id: id.clone(), by: by.map(String::from), at: at.clone() }));
    ids
}

/// Every stable id in use: the elements' own and those named by overlays.
pub fn taken_ids(elements: &[RawElement]) -> Vec<String> {
    let mut ids: Vec<String> = elements.iter().filter_map(|e| e.frontmatter.id.clone()).collect();
    ids.extend(crate::overlay::named_ids(elements));
    ids
}

// ── [ids] reservation_ttl ────────────────────────────────────────────────────

/// A duration such as `24h`, `30m`, `7d` or `90s`, in seconds: a positive whole number and one unit.
pub fn parse_ttl(s: &str) -> Option<i64> {
    let s = s.trim();
    let unit = s.chars().last()?;
    let mult = match unit {
        's' => 1,
        'm' => 60,
        'h' => 3600,
        'd' => 86_400,
        _ => return None,
    };
    let n = &s[..s.len() - 1];
    if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    n.parse::<i64>().ok().filter(|n| *n > 0).and_then(|n| n.checked_mul(mult))
}

/// The configured `[ids] reservation_ttl` in seconds, and the problem with it when it is malformed
/// (the default then applies).
pub fn ttl_config(model_root: &Path) -> (i64, Option<String>) {
    let Ok(text) = std::fs::read_to_string(model_root.join(".syscribe.toml")) else { return (DEFAULT_TTL_SECS, None) };
    let Ok(table) = text.parse::<toml::Table>() else { return (DEFAULT_TTL_SECS, None) };
    let Some(ids) = table.get("ids").and_then(|v| v.as_table()) else { return (DEFAULT_TTL_SECS, None) };
    let Some(v) = ids.get("reservation_ttl").or_else(|| ids.get("reservationTtl")) else { return (DEFAULT_TTL_SECS, None) };
    match v.as_str().and_then(parse_ttl) {
        Some(secs) => (secs, None),
        None => (
            DEFAULT_TTL_SECS,
            Some(format!(
                "[ids] reservation_ttl {v} is malformed (expected a positive whole number and a unit, as in \"24h\", \"30m\", \"7d\" or \"90s\") — the default of 24h applies"
            )),
        ),
    }
}

// ── Validation (I012) ────────────────────────────────────────────────────────

/// `I012`: `(store file, message)` for each reservation of the model at `model_root` that has
/// expired while no element has its id. Reads the store only when it exists.
pub fn expired_findings(model_root: &Path, elements: &[RawElement]) -> Vec<(String, String)> {
    let loc = locate(model_root);
    if !loc.path.exists() {
        return Vec::new();
    }
    let Ok(list) = read(&loc) else { return Vec::new() };
    if list.is_empty() {
        return Vec::new();
    }
    let (ttl, _) = ttl_config(model_root);
    let taken = taken_ids(elements);
    let taken: HashSet<&str> = taken.iter().map(String::as_str).collect();
    let now = now_epoch();
    list.iter()
        .filter(|r| !taken.contains(r.id.as_str()) && r.is_expired(ttl, now))
        .map(|r| {
            (
                loc.path.display().to_string(),
                format!(
                    "reserved id {} ({}reserved {}) expired with no element of that id — the next `next-id` frees it; release it now with `next-id --release {}`",
                    r.id,
                    r.by.as_deref().map(|b| format!("by {b}, ")).unwrap_or_default(),
                    r.at,
                    r.id
                ),
            )
        })
        .collect()
}

// ── Time ─────────────────────────────────────────────────────────────────────

/// Seconds since the Unix epoch, now.
pub fn now_epoch() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `epoch` as RFC 3339 UTC, to the second (`2026-12-17T09:30:00Z`).
pub fn format_rfc3339(epoch: i64) -> String {
    let (days, secs) = (epoch.div_euclid(86_400), epoch.rem_euclid(86_400));
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", secs / 3600, secs % 3600 / 60, secs % 60)
}

/// An RFC 3339 date-time (`Z` or a `±HH:MM` offset, optional fraction) as seconds since the epoch.
pub fn parse_rfc3339(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b't' | b' ') || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i64> { s.get(r).filter(|t| t.bytes().all(|c| c.is_ascii_digit())).and_then(|t| t.parse().ok()) };
    let (y, mo, d, h, mi, se) = (num(0..4)?, num(5..7)?, num(8..10)?, num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    let mut rest = &s[19..];
    if let Some(frac) = rest.strip_prefix('.') {
        let n = frac.bytes().take_while(u8::is_ascii_digit).count();
        if n == 0 {
            return None;
        }
        rest = &frac[n..];
    }
    let offset = match rest {
        "Z" | "z" => 0,
        _ => {
            let ob = rest.as_bytes();
            if ob.len() != 6 || !matches!(ob[0], b'+' | b'-') || ob[3] != b':' {
                return None;
            }
            let oh: i64 = rest[1..3].parse().ok()?;
            let om: i64 = rest[4..6].parse().ok()?;
            let sign = if ob[0] == b'-' { -1 } else { 1 };
            sign * (oh * 3600 + om * 60)
        }
    };
    Some(days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + se - offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(id: &str, at: &str) -> Reservation {
        Reservation { id: id.into(), by: None, at: at.into() }
    }

    #[test]
    fn ttl_forms() {
        assert_eq!(parse_ttl("24h"), Some(86_400));
        assert_eq!(parse_ttl("30m"), Some(1800));
        assert_eq!(parse_ttl("7d"), Some(7 * 86_400));
        assert_eq!(parse_ttl("90s"), Some(90));
        for bad in ["", "h", "0h", "-1h", "1.5h", "24", "24 h", "1w", "soon"] {
            assert_eq!(parse_ttl(bad), None, "{bad}");
        }
    }

    #[test]
    fn rfc3339_round_trip() {
        for t in [0, 1_765_000_000, 1_798_000_123, 951_782_400] {
            assert_eq!(parse_rfc3339(&format_rfc3339(t)), Some(t));
        }
        assert_eq!(format_rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(parse_rfc3339("1970-01-01T01:00:00+01:00"), Some(0));
        assert_eq!(parse_rfc3339("1970-01-01T00:00:01.5Z"), Some(1));
        assert_eq!(parse_rfc3339("yesterday"), None);
    }

    #[test]
    fn allocation_skips_taken_and_reserved_and_pruning_frees() {
        let now = 1_000_000;
        let mut list = vec![r("REQ-A-004", &format_rfc3339(now - 10))];
        let taken = vec!["REQ-A-001".to_string(), "REQ-A-002".to_string(), "REQ-B-009".to_string()];
        assert_eq!(allocate(&mut list, &taken, "REQ-A", 2, Some("x"), now), ["REQ-A-005", "REQ-A-006"]);
        assert_eq!(list.len(), 3);
        assert_eq!(list[1].by.as_deref(), Some("x"));
        // REQ-A-004 is older than a 5 s ttl; REQ-A-005 now exists
        let taken: HashSet<&str> = ["REQ-A-005"].into_iter().collect();
        let gone = prune(&mut list, &taken, 5, now);
        assert_eq!(gone.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["REQ-A-004", "REQ-A-005"]);
        assert_eq!(list.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["REQ-A-006"]);
        assert!(r("X-001", "garbage").is_expired(DEFAULT_TTL_SECS, now));
    }

    #[test]
    fn update_is_locked_atomic_and_keyed() {
        let dir = std::env::temp_dir().join(format!("syscribe-resids-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = Location { path: dir.join("s").join(STORE_FILE), key: "a".into() };
        let b = Location { key: "b".into(), ..a.clone() };
        // no store, not creating: nothing is created
        update(&a, false, |l| l.push(r("X-001", "1970-01-01T00:00:00Z"))).unwrap();
        assert!(!dir.exists());
        update(&a, true, |l| l.push(r("X-001", "1970-01-01T00:00:00Z"))).unwrap();
        update(&b, true, |l| l.push(r("X-002", "1970-01-01T00:00:00Z"))).unwrap();
        assert_eq!(read(&a).unwrap().len(), 1);
        assert_eq!(read(&b).unwrap()[0].id, "X-002");
        // emptying a key removes it
        update(&a, false, |l| l.clear()).unwrap();
        let text = std::fs::read_to_string(&a.path).unwrap();
        assert!(!text.contains("\"a\"") && text.contains("X-002"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
