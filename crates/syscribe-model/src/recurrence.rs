//! Recurring checks and expiry dates (`ADR-SYS-RECUR-001`, GH #638; `REQ-TRS-RECUR-000..008`).
//!
//! A `TestCase`, `PlanningItem`, `ReviewRecord` or an element of a user type declared with
//! `recurs = true` may carry `recurs:` — a period (`P6M`, `yearly`, `every 2 weeks`) or a map
//! `{every, on, since, grace, lead, until}`. Each type has its own done date (D4): the latest pass of
//! a TestCase (kept per record key as `lastPass` in the results sidecar), the latest `completions:`
//! entry with `outcome: done` of a PlanningItem or user type (or a declared `doneField`), the latest
//! closed record of a ReviewRecord's `repeats:` chain. Expiry dates (D5) come from user-type date fields
//! declared `expires = true`, `TestEnvironment.calibrationDue` and `ResidualRisk.expires`.
//!
//! Nothing here reads the clock except [`local_today`], which only the CLI (the default of `due`, a
//! person's question) and the results ingest (the `ingestedOn` stamp, at write time) call. `validate`
//! computes the agenda only when it is given an as-of date ([`crate::config::ValidateConfig::as_of`]).
//!
//! This module owns the date and period arithmetic, the `recurs:`/`completions:` parsers, the `[due]`
//! table, the agenda ([`agenda`]) and its findings (`E780`–`E782` shape, `W780`–`W783`/`I780`/`I781`
//! and the moved `W943` as of a date).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::Path;

use serde_yaml::Value as Y;

use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;
use crate::results::ResultsData;
use crate::validator::{Finding, Severity};

// ── Calendar dates ────────────────────────────────────────────────────────────

/// A proleptic Gregorian calendar date. No time of day and no time zone: once an as-of date is fixed,
/// every comparison is between calendar dates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub y: i32,
    pub m: u32,
    pub d: u32,
}

pub fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if is_leap(y) => 29,
        _ => 28,
    }
}

impl Date {
    pub fn new(y: i32, m: u32, d: u32) -> Option<Date> {
        ((1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m)).then_some(Date { y, m, d })
    }

    /// A strict `YYYY-MM-DD` date that exists in the calendar.
    pub fn parse(s: &str) -> Option<Date> {
        let s = s.trim();
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let digits = |r: std::ops::Range<usize>| s.get(r.clone()).filter(|x| x.bytes().all(|c| c.is_ascii_digit()));
        let y = digits(0..4)?.parse().ok()?;
        let m = digits(5..7)?.parse().ok()?;
        let d = digits(8..10)?.parse().ok()?;
        Date::new(y, m, d)
    }

    /// Days since 1970-01-01 (Howard Hinnant's `days_from_civil`).
    pub fn to_days(self) -> i64 {
        let y = i64::from(self.y) - i64::from(self.m <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(self.m);
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(self.d) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    pub fn from_days(days: i64) -> Date {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = (yoe + era * 400 + i64::from(m <= 2)) as i32;
        Date { y, m, d }
    }

    pub fn add_days(self, n: i64) -> Date {
        Date::from_days(self.to_days() + n)
    }

    /// `self + n` months, the day clamped to the target month's last day; `day` is the day to aim for
    /// (the anchor's), so a clamped result is never the base of the next step.
    pub fn add_months_on(self, n: i64, day: u32) -> Date {
        let idx = i64::from(self.y) * 12 + i64::from(self.m) - 1 + n;
        let y = idx.div_euclid(12) as i32;
        let m = idx.rem_euclid(12) as u32 + 1;
        Date { y, m, d: day.min(days_in_month(y, m)) }
    }

    /// Monday = 0 … Sunday = 6.
    pub fn weekday(self) -> u32 {
        // 1970-01-01 was a Thursday (3)
        (self.to_days() + 3).rem_euclid(7) as u32
    }

    /// Days from `self` to `other` (positive when `other` is later).
    pub fn days_until(self, other: Date) -> i64 {
        other.to_days() - self.to_days()
    }

    pub fn compact(self) -> String {
        format!("{:04}{:02}{:02}", self.y, self.m, self.d)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }
}

/// The calendar date of the machine's local time zone. The only clock read of this module; callers are
/// the CLI defaults (`due`, `set completion.add`) and the results ingest (`ingestedOn`).
pub fn local_today() -> Date {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    local_date_of(secs)
}

/// The local calendar date of a Unix timestamp (UTC where the platform has no local-time API).
pub fn local_date_of(unix_secs: i64) -> Date {
    #[cfg(unix)]
    // `libc::time_t` is deprecated on musl targets (its width changes with musl 1.2); it is still the type
    // `localtime_r` takes there, so the deprecation is allowed rather than worked around.
    #[allow(deprecated)]
    {
        let t: libc::time_t = unix_secs as libc::time_t;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        // SAFETY: `localtime_r` writes into the caller-owned `tm` and reads only `t`.
        let ok = unsafe { !libc::localtime_r(&t, &mut tm).is_null() };
        if ok {
            if let Some(d) = Date::new(tm.tm_year + 1900, (tm.tm_mon + 1) as u32, tm.tm_mday as u32) {
                return d;
            }
        }
    }
    Date::from_days(unix_secs.div_euclid(86_400))
}

/// Parse an as-of argument: `YYYY-MM-DD` or `today` (the local date).
pub fn parse_as_of(s: &str) -> Result<Date, String> {
    if s.trim().eq_ignore_ascii_case("today") {
        return Ok(local_today());
    }
    Date::parse(s).ok_or_else(|| format!("'{s}' is not a calendar date (YYYY-MM-DD or `today`)"))
}

/// The calendar date of an RFC 3339 timestamp in its own UTC offset: its first ten characters.
pub fn timestamp_date(ts: &str) -> Option<Date> {
    ts.get(..10).and_then(Date::parse)
}

// ── Periods ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Day,
    Week,
    Month,
    Year,
}

impl Unit {
    fn letter(self) -> char {
        match self {
            Unit::Day => 'D',
            Unit::Week => 'W',
            Unit::Month => 'M',
            Unit::Year => 'Y',
        }
    }
}

/// A single-unit ISO 8601 duration `P<n>D|W|M|Y`, `n` ≥ 1 (D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Period {
    pub n: u32,
    pub unit: Unit,
}

/// The accepted words and their exact durations (D2).
pub const WORDS: &[(&str, &str)] =
    &[("daily", "P1D"), ("weekly", "P1W"), ("monthly", "P1M"), ("quarterly", "P3M"), ("yearly", "P1Y"), ("annually", "P1Y")];

impl Period {
    pub const fn days(n: u32) -> Period {
        Period { n, unit: Unit::Day }
    }

    /// Parse an ISO period or one of the words (`daily` … `every <n> months`).
    pub fn parse(s: &str) -> Result<Period, String> {
        let t = s.trim();
        if let Some(p) = Self::parse_iso(t) {
            return p;
        }
        let lower = t.to_ascii_lowercase();
        if let Some((_, iso)) = WORDS.iter().find(|(w, _)| *w == lower) {
            return Self::parse_iso(iso).expect("built-in word");
        }
        if let Some(rest) = lower.strip_prefix("every ") {
            let mut parts = rest.split_whitespace();
            if let (Some(n), Some(u), None) = (parts.next(), parts.next(), parts.next()) {
                if let Ok(n) = n.parse::<u32>() {
                    let unit = match u {
                        "day" | "days" => Some(Unit::Day),
                        "week" | "weeks" => Some(Unit::Week),
                        "month" | "months" => Some(Unit::Month),
                        "year" | "years" => Some(Unit::Year),
                        _ => None,
                    };
                    if let Some(unit) = unit {
                        return if n >= 1 { Ok(Period { n, unit }) } else { Err(format!("'{s}': the count must be at least 1")) };
                    }
                }
            }
        }
        Err(format!(
            "'{s}' is not a period: write a single-unit ISO 8601 duration (P<n>D, P<n>W, P<n>M, P<n>Y, n ≥ 1) or one of {}, every <n> days|weeks|months|years",
            WORDS.iter().map(|(w, _)| *w).collect::<Vec<_>>().join(", ")
        ))
    }

    /// `Some(result)` when `s` looks like an ISO duration (starts with `P`), `None` otherwise.
    fn parse_iso(s: &str) -> Option<Result<Period, String>> {
        let body = s.strip_prefix('P')?;
        if body.contains('T') {
            return Some(Err(format!("'{s}' has a time part: a recurrence has no sub-day resolution (use P<n>D)")));
        }
        let digits: String = body.chars().take_while(|c| c.is_ascii_digit()).collect();
        let rest = &body[digits.len()..];
        let unit = match rest {
            "D" => Unit::Day,
            "W" => Unit::Week,
            "M" => Unit::Month,
            "Y" => Unit::Year,
            _ => {
                return Some(Err(format!(
                    "'{s}' is not a single-unit period: write one of P<n>D, P<n>W, P<n>M, P<n>Y (a combined duration such as P1Y6M is P18M)"
                )))
            }
        };
        match digits.parse::<u32>() {
            Ok(n) if n >= 1 => Some(Ok(Period { n, unit })),
            _ => Some(Err(format!("'{s}': the count must be a whole number of at least 1"))),
        }
    }

    pub fn iso(&self) -> String {
        format!("P{}{}", self.n, self.unit.letter())
    }

    /// `date + k` periods, months and years computed from `date` itself with its own day clamped.
    pub fn add_k(&self, date: Date, k: i64) -> Date {
        let n = i64::from(self.n) * k;
        match self.unit {
            Unit::Day => date.add_days(n),
            Unit::Week => date.add_days(7 * n),
            Unit::Month => date.add_months_on(n, date.d),
            Unit::Year => date.add_months_on(12 * n, date.d),
        }
    }

    pub fn add(&self, date: Date) -> Date {
        self.add_k(date, 1)
    }

    pub fn sub(&self, date: Date) -> Date {
        self.add_k(date, -1)
    }

    /// The shortest length the period can have, in days.
    pub fn min_days(&self) -> i64 {
        let n = i64::from(self.n);
        match self.unit {
            Unit::Day => n,
            Unit::Week => 7 * n,
            Unit::Month => 28 * n,
            Unit::Year => 365 * n,
        }
    }

    /// The iCalendar `FREQ`/`INTERVAL` pair.
    fn rrule_freq(&self) -> String {
        let f = match self.unit {
            Unit::Day => "DAILY",
            Unit::Week => "WEEKLY",
            Unit::Month => "MONTHLY",
            Unit::Year => "YEARLY",
        };
        format!("FREQ={f};INTERVAL={}", self.n)
    }
}

impl fmt::Display for Period {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.iso())
    }
}

// ── recurs: ───────────────────────────────────────────────────────────────────

/// The fixed calendar point of an `on:` anchor (D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnPoint {
    /// `MM-DD`, for a period in years.
    MonthDay(u32, u32),
    /// `DD`, for a period in months.
    Day(u32),
    /// A weekday (Monday = 0), for a period in weeks.
    Weekday(u32),
}

const WEEKDAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const RRULE_DAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

impl OnPoint {
    fn text(&self) -> String {
        match self {
            OnPoint::MonthDay(m, d) => format!("{m:02}-{d:02}"),
            OnPoint::Day(d) => format!("{d:02}"),
            OnPoint::Weekday(w) => WEEKDAYS[*w as usize].to_string(),
        }
    }
}

/// A parsed `recurs:` value.
#[derive(Debug, Clone, PartialEq)]
pub struct Recurs {
    pub every: Period,
    /// The period as written (`every 6 months`, `P6M`).
    pub written: String,
    pub on: Option<OnPoint>,
    pub since: Option<Date>,
    pub grace: Option<Period>,
    pub lead: Option<Period>,
    pub until: Option<Date>,
}

/// The keys of the full form.
pub const RECURS_KEYS: &[&str] = &["every", "on", "since", "grace", "lead", "until"];

fn scalar_text(v: &Y) -> Option<String> {
    match v {
        Y::String(s) => Some(s.clone()),
        Y::Number(n) => Some(n.to_string()),
        Y::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Parse `recurs:`; `Err` lists every defect (`E780`).
pub fn parse_recurs(v: &Y) -> Result<Recurs, Vec<String>> {
    let mut errs = Vec::new();
    let map = match v {
        Y::Mapping(m) => m.clone(),
        Y::String(_) | Y::Number(_) => {
            let s = scalar_text(v).unwrap_or_default();
            return Period::parse(&s).map(|every| Recurs { every, written: s.trim().to_string(), on: None, since: None, grace: None, lead: None, until: None }).map_err(|e| vec![e]);
        }
        _ => return Err(vec!["`recurs:` must be a period (`P6M`, `yearly`) or a map {every, on, since, grace, lead, until}".to_string()]),
    };
    let get = |k: &str| map.get(Y::String(k.to_string())).cloned();
    for key in map.keys() {
        match key.as_str() {
            Some(k) if RECURS_KEYS.contains(&k) => {}
            other => errs.push(format!("unknown key '{}' in `recurs:` (known: {})", other.map(str::to_string).unwrap_or_else(|| format!("{key:?}")), RECURS_KEYS.join(", "))),
        }
    }
    let every_raw = get("every");
    let (every, written) = match every_raw.as_ref().and_then(scalar_text) {
        Some(s) => match Period::parse(&s) {
            Ok(p) => (Some(p), s.trim().to_string()),
            Err(e) => {
                errs.push(format!("every: {e}"));
                (None, s)
            }
        },
        None => {
            errs.push("`recurs:` in the map form needs `every:` (the period)".to_string());
            (None, String::new())
        }
    };
    let period_key = |k: &str, errs: &mut Vec<String>, v: Option<Y>| -> Option<Period> {
        let s = scalar_text(&v?).unwrap_or_default();
        match Period::parse(&s) {
            Ok(p) => Some(p),
            Err(e) => {
                errs.push(format!("{k}: {e}"));
                None
            }
        }
    };
    let grace = period_key("grace", &mut errs, get("grace"));
    let lead = period_key("lead", &mut errs, get("lead"));
    let date_key = |k: &str, errs: &mut Vec<String>, v: Option<Y>| -> Option<Date> {
        let s = scalar_text(&v?).unwrap_or_default();
        match Date::parse(&s) {
            Some(d) => Some(d),
            None => {
                errs.push(format!("{k}: '{s}' is not a YYYY-MM-DD date"));
                None
            }
        }
    };
    let since = date_key("since", &mut errs, get("since"));
    let until = date_key("until", &mut errs, get("until"));
    if let (Some(s), Some(u)) = (since, until) {
        if u < s {
            errs.push(format!("until {u} is before since {s}"));
        }
    }
    let on = match (get("on"), every) {
        (None, _) => None,
        (Some(v), Some(p)) => match parse_on(&v, p) {
            Ok(o) => Some(o),
            Err(e) => {
                errs.push(e);
                None
            }
        },
        (Some(_), None) => None,
    };
    match every {
        Some(every) if errs.is_empty() => Ok(Recurs { every, written, on, since, grace, lead, until }),
        _ => Err(errs),
    }
}

fn parse_on(v: &Y, p: Period) -> Result<OnPoint, String> {
    let s = scalar_text(v).unwrap_or_default();
    let t = s.trim();
    match p.unit {
        Unit::Year => {
            let ok = t.len() == 5 && t.as_bytes()[2] == b'-';
            let m = t.get(..2).and_then(|x| x.parse::<u32>().ok());
            let d = t.get(3..).and_then(|x| x.parse::<u32>().ok());
            match (ok, m, d) {
                (true, Some(m), Some(d)) if (1..=12).contains(&m) && d >= 1 && d <= days_in_month(2000, m) => Ok(OnPoint::MonthDay(m, d)),
                _ => Err(format!("on: '{t}' does not fit a period in years — write \"MM-DD\" (quoted), e.g. \"03-01\"")),
            }
        }
        Unit::Month => match t.parse::<u32>() {
            Ok(d) if (1..=31).contains(&d) && !t.contains('-') => Ok(OnPoint::Day(d)),
            _ => Err(format!("on: '{t}' does not fit a period in months — write the day of the month \"DD\" (quoted), e.g. \"01\"")),
        },
        Unit::Week => {
            let l = t.to_ascii_lowercase();
            match WEEKDAYS.iter().position(|w| *w == l || w[..3] == *l) {
                Some(i) => Ok(OnPoint::Weekday(i as u32)),
                None => Err(format!("on: '{t}' does not fit a period in weeks — write a weekday (monday … sunday)")),
            }
        }
        Unit::Day => Err(format!("on: '{t}' does not fit a period in days — a daily recurrence has no calendar anchor; drop `on:`")),
    }
}

// ── completions: ──────────────────────────────────────────────────────────────

/// The outcomes of a `completions:` entry; only `done` resets the clock.
pub const OUTCOMES: &[&str] = &["done", "skipped", "failed"];
pub const COMPLETION_KEYS: &[&str] = &["date", "outcome", "by", "evidence", "note"];

#[derive(Debug, Clone, PartialEq)]
pub struct Completion {
    pub date: Date,
    pub outcome: String,
    pub by: Option<String>,
    pub note: Option<String>,
}

/// Parse `completions:`: the well-formed entries and an `E781` message per defect.
pub fn parse_completions(v: &Y, users: &HashMap<String, String>) -> (Vec<Completion>, Vec<String>) {
    let mut out = Vec::new();
    let mut errs = Vec::new();
    let list = match v {
        Y::Sequence(s) => s,
        Y::Null => return (out, errs),
        _ => return (out, vec!["`completions:` must be a list of {date, outcome?, by?, evidence?, note?} entries".to_string()]),
    };
    for (i, e) in list.iter().enumerate() {
        let n = i + 1;
        let Y::Mapping(m) = e else {
            errs.push(format!("completions entry {n} must be a map {{date, outcome?, by?, evidence?, note?}}"));
            continue;
        };
        let mut ok = true;
        for k in m.keys() {
            if !k.as_str().is_some_and(|k| COMPLETION_KEYS.contains(&k)) {
                errs.push(format!("completions entry {n}: unknown key {} (known: {})", k.as_str().unwrap_or("?"), COMPLETION_KEYS.join(", ")));
                ok = false;
            }
        }
        let get = |k: &str| m.get(Y::String(k.to_string()));
        let date = match get("date").and_then(scalar_text) {
            Some(s) => match Date::parse(&s) {
                Some(d) => Some(d),
                None => {
                    errs.push(format!("completions entry {n}: date '{s}' is not a YYYY-MM-DD date"));
                    None
                }
            },
            None => {
                errs.push(format!("completions entry {n} has no `date:`"));
                None
            }
        };
        let outcome = match get("outcome") {
            None | Some(Y::Null) => "done".to_string(),
            Some(v) => match scalar_text(v) {
                Some(o) if OUTCOMES.contains(&o.as_str()) => o,
                other => {
                    errs.push(format!("completions entry {n}: outcome '{}' is not one of {}", other.unwrap_or_default(), OUTCOMES.join(", ")));
                    ok = false;
                    String::new()
                }
            },
        };
        let by = match get("by") {
            None | Some(Y::Null) => None,
            Some(v) => {
                let b = scalar_text(v).unwrap_or_default();
                if !crate::resolver::is_valid_username(&b) {
                    errs.push(format!("completions entry {n}: by '{b}' is not a username (lowercase, starting with a letter or underscore)"));
                    ok = false;
                } else if !users.is_empty() && !users.contains_key(&b) {
                    errs.push(format!("completions entry {n}: by '{b}' is not in the [users] roster of .syscribe.toml"));
                    ok = false;
                }
                Some(b)
            }
        };
        if let Some(ev) = get("evidence") {
            if let Some(m) = evidence_defect(ev) {
                errs.push(format!("completions entry {n}: {m}"));
                ok = false;
            }
        }
        let note = get("note").and_then(scalar_text);
        if let (Some(date), true) = (date, ok) {
            out.push(Completion { date, outcome, by, note });
        }
    }
    (out, errs)
}

/// The `evidence:` shape of a completion: a list of `{ref | path | commit, rationale?}`.
fn evidence_defect(v: &Y) -> Option<String> {
    let Y::Sequence(list) = v else { return Some("evidence must be a list of {ref | path | commit, rationale?} entries".to_string()) };
    for e in list {
        let Y::Mapping(m) = e else { return Some("each evidence entry must be a map {ref | path | commit, rationale?}".to_string()) };
        let has = ["ref", "path", "commit"].iter().filter(|k| m.get(Y::String(k.to_string())).and_then(scalar_text).is_some_and(|s| !s.trim().is_empty())).count();
        if has != 1 {
            return Some("each evidence entry names exactly one of ref, path or commit".to_string());
        }
        if let Some(k) = m.keys().filter_map(|k| k.as_str()).find(|k| !["ref", "path", "commit", "rationale"].contains(k)) {
            return Some(format!("evidence entry has unknown key '{k}'"));
        }
    }
    None
}

/// The latest `done` completion date.
pub fn latest_done(cs: &[Completion]) -> Option<Date> {
    cs.iter().filter(|c| c.outcome == "done").map(|c| c.date).max()
}

fn earliest_done(cs: &[Completion]) -> Option<Date> {
    cs.iter().filter(|c| c.outcome == "done").map(|c| c.date).min()
}

// ── [due] ─────────────────────────────────────────────────────────────────────

/// The `[due]` table of `.syscribe.toml` (D8).
#[derive(Debug, Clone, PartialEq)]
pub struct DueConfig {
    /// The default "due soon" window (`within`, default `P30D`).
    pub within: Period,
    /// Per type, the statuses that keep an element on the agenda (overriding the default rule).
    pub active_statuses: BTreeMap<String, Vec<String>>,
    /// Malformed entries, reported as `E780` on `.syscribe.toml`.
    pub problems: Vec<String>,
}

impl Default for DueConfig {
    fn default() -> Self {
        DueConfig { within: Period::days(30), active_statuses: BTreeMap::new(), problems: Vec::new() }
    }
}

impl DueConfig {
    pub fn load(model_root: &Path) -> Self {
        std::fs::read_to_string(model_root.join(".syscribe.toml")).map(|t| Self::from_toml_str(&t)).unwrap_or_default()
    }

    pub fn from_toml_str(text: &str) -> Self {
        let mut cfg = DueConfig::default();
        let Ok(root) = toml::from_str::<toml::Table>(text) else { return cfg };
        let Some(t) = root.get("due") else { return cfg };
        let Some(t) = t.as_table() else {
            cfg.problems.push("[due] must be a table (within, active_statuses) — ignored".to_string());
            return cfg;
        };
        for (k, v) in t {
            match k.as_str() {
                "within" => match v.as_str().map(Period::parse) {
                    Some(Ok(p)) => cfg.within = p,
                    Some(Err(e)) => cfg.problems.push(format!("[due] within: {e} — the default P30D applies")),
                    None => cfg.problems.push("[due] within must be a period string such as \"P30D\" — the default P30D applies".to_string()),
                },
                "active_statuses" | "activeStatuses" => match v.as_table() {
                    Some(m) => {
                        for (ty, list) in m {
                            match list.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>()) {
                                Some(l) => {
                                    cfg.active_statuses.insert(ty.clone(), l);
                                }
                                None => cfg.problems.push(format!("[due.active_statuses] {ty} must be a list of statuses — ignored")),
                            }
                        }
                    }
                    None => cfg.problems.push("[due] active_statuses must be a table `<Type> = [statuses]` — ignored".to_string()),
                },
                other => cfg.problems.push(format!("[due] unknown key '{other}' (known: within, active_statuses) — ignored")),
            }
        }
        cfg
    }
}

// ── Which elements take what ──────────────────────────────────────────────────

/// The built-in types that admit `recurs:` (D1); a user type admits it with `recurs = true`.
pub fn builtin_hosts_recurs(t: Option<&ElementType>) -> bool {
    matches!(t, Some(ElementType::TestCase | ElementType::PlanningItem | ElementType::ReviewRecord))
}

/// The built-in type that admits `completions:` (D4).
pub fn builtin_hosts_completions(t: Option<&ElementType>) -> bool {
    matches!(t, Some(ElementType::PlanningItem))
}

/// Whether an element's type admits `recurs:`.
pub fn hosts_recurs(e: &RawElement, reg: &crate::user_types::UserTypeRegistry) -> bool {
    builtin_hosts_recurs(e.frontmatter.element_type.as_ref()) || reg.of(e.frontmatter.element_type.as_ref()).is_some_and(|d| d.recurs)
}

// ── The agenda ────────────────────────────────────────────────────────────────

/// The state of an agenda item (D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Overdue,
    Due,
    Soon,
    Ok,
    Never,
    Failing,
    Expired,
    Expiring,
    Ended,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Overdue => "overdue",
            State::Due => "due",
            State::Soon => "soon",
            State::Ok => "ok",
            State::Never => "never",
            State::Failing => "failing",
            State::Expired => "expired",
            State::Expiring => "expiring",
            State::Ended => "ended",
        }
    }

    pub const ALL: [State; 9] =
        [State::Overdue, State::Due, State::Soon, State::Ok, State::Never, State::Failing, State::Expired, State::Expiring, State::Ended];

    /// Whether `due --overdue` trips on it.
    pub fn trips_gate(self) -> bool {
        matches!(self, State::Overdue | State::Never | State::Expired)
    }
}

/// One line of the agenda: a recurrence or an expiry date of one element.
#[derive(Debug, Clone)]
pub struct AgendaItem {
    pub id: String,
    pub qualified_name: String,
    pub name: String,
    pub element_type: String,
    pub file: String,
    pub status: Option<String>,
    pub draft: bool,
    /// `None` for a recurrence; the field for an expiry date (`expiresOn`, `calibrationDue`, `expires`).
    pub field: Option<String>,
    pub recurs: Option<Recurs>,
    pub last_done: Option<Date>,
    /// Where the done date came from: `completions`, `finishedAt`, `startedAt`, `ingested`, `reviewDate`, a
    /// `doneField` name.
    pub done_source: Option<String>,
    pub next_due: Option<Date>,
    pub grace_until: Option<Date>,
    /// The state; `failing` and `ended` replace the schedule state, which `base` keeps.
    pub state: State,
    pub base: State,
    pub days_left: Option<i64>,
    /// Why the done date cannot be determined (`W782`).
    pub undetermined: Option<String>,
    /// For an expiry date: the authored `calibrationStatus` of a TestEnvironment.
    pub calibration_status: Option<String>,
}

impl AgendaItem {
    pub fn is_expiry(&self) -> bool {
        self.field.is_some()
    }

    /// What falls due: `P1M on 01`, `weekly (P1W)`, `expiresOn expires`.
    pub fn what(&self) -> String {
        match (&self.field, &self.recurs) {
            (Some(f), _) => format!("{f} expires"),
            (None, Some(r)) => {
                let mut w = if r.written == r.every.iso() { r.every.iso() } else { format!("{} ({})", r.written, r.every.iso()) };
                if let Some(o) = r.on {
                    w.push_str(&format!(" on {}", o.text()));
                }
                w
            }
            _ => String::new(),
        }
    }

    /// The days left as shown (`—` when ended or undetermined).
    pub fn days_text(&self) -> String {
        match (self.state, self.days_left) {
            (State::Ended, _) => "—".to_string(),
            (_, Some(d)) => d.to_string(),
            _ => "—".to_string(),
        }
    }

    /// The last done date with its source (`2026-12-01 (completions)`), `never`, or `—` for an expiry date.
    pub fn last_done_text(&self) -> String {
        match (&self.last_done, &self.done_source) {
            (Some(d), Some(src)) => format!("{d} ({src})"),
            (Some(d), None) => d.to_string(),
            _ if self.is_expiry() => "—".to_string(),
            _ => "never".to_string(),
        }
    }

    pub fn kind(&self) -> &'static str {
        if self.is_expiry() {
            "expiry"
        } else {
            "recurring"
        }
    }

    /// The iCalendar RRULE of a recurrence (`FREQ=MONTHLY;INTERVAL=1;BYMONTHDAY=1`).
    pub fn rrule(&self) -> Option<String> {
        let r = self.recurs.as_ref()?;
        let mut s = r.every.rrule_freq();
        match r.on {
            Some(OnPoint::MonthDay(m, d)) => s.push_str(&format!(";BYMONTH={m};BYMONTHDAY={d}")),
            Some(OnPoint::Day(d)) => s.push_str(&format!(";BYMONTHDAY={d}")),
            Some(OnPoint::Weekday(w)) => s.push_str(&format!(";BYDAY={}", RRULE_DAYS[w as usize])),
            None => {}
        }
        if let Some(u) = r.until {
            s.push_str(&format!(";UNTIL={}", u.compact()));
        }
        Some(s)
    }

    pub fn to_json(&self) -> serde_json::Value {
        let r = self.recurs.as_ref();
        serde_json::json!({
            "id": self.id,
            "qualifiedName": self.qualified_name,
            "name": self.name,
            "type": self.element_type,
            "file": self.file,
            "status": self.status,
            "kind": self.kind(),
            "field": self.field,
            "recurs": r.map(|r| r.written.clone()),
            "every": r.map(|r| r.every.iso()),
            "anchor": r.map(|r| if r.on.is_some() { "fixed" } else { "floating" }),
            "on": r.and_then(|r| r.on.map(|o| o.text())),
            "grace": r.and_then(|r| r.grace.map(|g| g.iso())),
            "lead": r.and_then(|r| r.lead.map(|g| g.iso())),
            "until": r.and_then(|r| r.until.map(|d| d.to_string())),
            "lastDone": self.last_done.map(|d| d.to_string()),
            "doneSource": self.done_source,
            "nextDue": self.next_due.map(|d| d.to_string()),
            "graceUntil": self.grace_until.map(|d| d.to_string()),
            "state": self.state.name(),
            "scheduleState": self.base.name(),
            "daysLeft": self.days_left,
            "draft": self.draft,
            "rrule": self.rrule(),
            "undetermined": self.undetermined,
        })
    }
}

/// What the agenda needs besides the elements.
pub struct AgendaContext<'a> {
    pub user_types: &'a crate::user_types::UserTypeRegistry,
    pub due: &'a DueConfig,
    pub results: Option<&'a ResultsData>,
    pub users: &'a HashMap<String, String>,
    pub as_of: Date,
    /// `due --within`: widens the "soon" window over `[due] within` for this run.
    pub within: Option<Period>,
}

impl AgendaContext<'_> {
    fn within(&self) -> Period {
        self.within.unwrap_or(self.due.within)
    }
}

/// The type name an element is listed under.
fn type_name(e: &RawElement) -> String {
    e.frontmatter.element_type.as_ref().map(|t| t.name().to_string()).unwrap_or_default()
}

fn label(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

/// Whether an element's status keeps it on the agenda (D5). `None` = off the agenda; `Some(true)` = the
/// recurrence has ended (a recurring PlanningItem set `done`).
fn on_agenda(e: &RawElement, ctx: &AgendaContext) -> Option<bool> {
    let status = e.frontmatter.status.as_deref();
    let ty = type_name(e);
    if let (Some(list), Some(s)) = (ctx.due.active_statuses.get(&ty), status) {
        return list.iter().any(|x| x == s).then_some(false);
    }
    match e.frontmatter.element_type.as_ref() {
        Some(ElementType::TestCase) | Some(ElementType::TestEnvironment) => (status != Some("retired")).then_some(false),
        Some(ElementType::PlanningItem) => Some(status == Some("done")),
        Some(ElementType::ReviewRecord) => (status != Some("waived")).then_some(false),
        Some(ElementType::ResidualRisk) => (!matches!(status, Some("rejected" | "mitigated"))).then_some(false),
        Some(ElementType::User(_)) => {
            let decl = ctx.user_types.of(e.frontmatter.element_type.as_ref())?;
            let Some(s) = status else { return Some(false) };
            let s = decl.canonical_status(s).map(|(n, _)| n).unwrap_or(s);
            let first = decl.statuses.first().map(String::as_str);
            // the default lifecycle draft → active → retired keeps its working status too
            let second = if first == Some("draft") { decl.statuses.get(1).map(String::as_str) } else { None };
            (Some(s) == first || Some(s) == second).then_some(false)
        }
        _ => Some(false),
    }
}

fn is_draft(e: &RawElement) -> bool {
    e.frontmatter.status.as_deref() == Some("draft")
}

/// The agenda of `elements` as of `ctx.as_of`, sorted by due date then id.
pub fn agenda(elements: &[RawElement], ctx: &AgendaContext) -> Vec<AgendaItem> {
    let resolver = Resolver::new(elements);
    let chains = review_chains(elements, &resolver);
    let mut out = Vec::new();
    for e in elements {
        out.extend(evaluate(e, elements, &chains, ctx));
    }
    out.sort_by(|a, b| {
        let key = |i: &AgendaItem| i.next_due.unwrap_or(Date { y: 9999, m: 12, d: 31 });
        key(a).cmp(&key(b)).then_with(|| a.id.cmp(&b.id)).then_with(|| a.field.cmp(&b.field))
    });
    out
}

/// The agenda items of one element (the web detail panel's "Next due").
pub fn element_agenda(e: &RawElement, elements: &[RawElement], ctx: &AgendaContext) -> Vec<AgendaItem> {
    let resolver = Resolver::new(elements);
    let chains = review_chains(elements, &resolver);
    evaluate(e, elements, &chains, ctx)
}

/// The recurring `ReviewRecord` heads, each with the records whose `repeats:` names it.
fn review_chains<'a>(elements: &'a [RawElement], resolver: &Resolver) -> HashMap<String, Vec<&'a RawElement>> {
    let mut out: HashMap<String, Vec<&RawElement>> = HashMap::new();
    for e in elements.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::ReviewRecord)) {
        if let Some(r) = e.frontmatter.repeats.as_deref() {
            if let Some(head) = resolver.resolve_ref(elements, r) {
                out.entry(head.qualified_name.clone()).or_default().push(e);
            }
        }
    }
    out
}

/// The agenda items of one element.
pub fn evaluate(e: &RawElement, elements: &[RawElement], chains: &HashMap<String, Vec<&RawElement>>, ctx: &AgendaContext) -> Vec<AgendaItem> {
    let fm = &e.frontmatter;
    let mut out = Vec::new();
    let Some(ended) = on_agenda(e, ctx) else { return out };
    let decl = ctx.user_types.of(fm.element_type.as_ref());
    let base_item = |field: Option<String>| AgendaItem {
        id: label(e),
        qualified_name: e.qualified_name.clone(),
        name: fm.name.clone().unwrap_or_default(),
        element_type: type_name(e),
        file: e.file_path.clone(),
        status: fm.status.clone(),
        draft: is_draft(e),
        field,
        recurs: None,
        last_done: None,
        done_source: None,
        next_due: None,
        grace_until: None,
        state: State::Ok,
        base: State::Ok,
        days_left: None,
        undetermined: None,
        calibration_status: None,
    };

    // Recurrence (D1–D4). A ReviewRecord that repeats another is an occurrence of that chain, not a head.
    let hosts = builtin_hosts_recurs(fm.element_type.as_ref()) || decl.is_some_and(|d| d.recurs);
    let repeat_of_chain = fm.element_type == Some(ElementType::ReviewRecord) && fm.repeats.is_some();
    if let (true, false, Some(Ok(r))) = (hosts, repeat_of_chain, fm.recurs.as_ref().map(parse_recurs)) {
        let mut item = base_item(None);
        let mut failing = false;
        let mut earliest: Option<Date> = None;
        match fm.element_type.as_ref() {
            Some(ElementType::TestCase) => {
                let t = testcase_done(e, elements, ctx.results);
                item.last_done = t.date;
                item.done_source = t.source;
                item.undetermined = t.undetermined;
                failing = t.failing;
                earliest = t.date;
            }
            Some(ElementType::ReviewRecord) => {
                let mut dates: Vec<Date> = std::iter::once(e)
                    .chain(chains.get(&e.qualified_name).into_iter().flatten().copied())
                    .filter(|r| r.frontmatter.status.as_deref() == Some("closed"))
                    .filter_map(|r| r.frontmatter.review_date.as_deref().and_then(Date::parse))
                    .collect();
                dates.sort();
                item.last_done = dates.last().copied();
                earliest = dates.first().copied();
                item.done_source = item.last_done.map(|_| "reviewDate".to_string());
            }
            _ => match decl.and_then(|d| d.done_field.clone()) {
                Some(f) => {
                    match fm.custom_fields.get(&f).and_then(scalar_text).and_then(|s| Date::parse(&s)) {
                        Some(d) => {
                            item.last_done = Some(d);
                            earliest = Some(d);
                            item.done_source = Some(f);
                        }
                        None => item.undetermined = Some(format!("its done field `custom_fields.{f}` is unset")),
                    }
                }
                None => {
                    let (cs, _) = fm.completions.as_ref().map(|v| parse_completions(v, ctx.users)).unwrap_or_default();
                    item.last_done = latest_done(&cs);
                    earliest = earliest_done(&cs);
                    item.done_source = item.last_done.map(|_| "completions".to_string());
                }
            },
        }
        let sched = schedule(&r, item.last_done, earliest, ctx.as_of, ctx.due.within, ctx.within());
        item.next_due = sched.next_due;
        item.grace_until = sched.grace_until;
        item.base = sched.state;
        item.state = if ended || sched.ended {
            State::Ended
        } else if failing {
            State::Failing
        } else {
            sched.state
        };
        if ended {
            item.base = State::Ended;
        }
        item.days_left = item.next_due.filter(|_| item.state != State::Ended).map(|d| ctx.as_of.days_until(d));
        item.recurs = Some(r);
        out.push(item);
    }
    if ended {
        return out;
    }

    // Expiry dates (D5).
    let mut expiries: Vec<(String, Date, Option<Period>)> = Vec::new();
    if let Some(d) = decl {
        for f in d.fields.iter().filter(|f| f.expires) {
            let lead = f.lead.as_deref().and_then(|l| Period::parse(l).ok());
            match fm.custom_fields.get(&f.name) {
                Some(Y::Sequence(list)) => {
                    for v in list {
                        if let Some(date) = scalar_text(v).and_then(|s| Date::parse(&s)) {
                            expiries.push((f.name.clone(), date, lead));
                        }
                    }
                }
                Some(v) => {
                    if let Some(date) = scalar_text(v).and_then(|s| Date::parse(&s)) {
                        expiries.push((f.name.clone(), date, lead));
                    }
                }
                None => {}
            }
        }
    }
    match fm.element_type.as_ref() {
        Some(ElementType::TestEnvironment) => {
            if let Some(d) = fm.calibration_due.as_deref().and_then(Date::parse) {
                expiries.push(("calibrationDue".to_string(), d, None));
            }
        }
        Some(ElementType::ResidualRisk) => {
            if let Some(d) = fm.expires.as_deref().and_then(Date::parse) {
                expiries.push(("expires".to_string(), d, None));
            }
        }
        _ => {}
    }
    for (field, date, lead) in expiries {
        let mut item = base_item(Some(field));
        let window = ctx.within();
        let start = [Some(window.sub(date)), lead.map(|l| l.sub(date))].into_iter().flatten().min().unwrap_or(date);
        item.next_due = Some(date);
        item.state = if ctx.as_of > date {
            State::Expired
        } else if ctx.as_of >= start {
            State::Expiring
        } else {
            State::Ok
        };
        item.base = item.state;
        item.days_left = Some(ctx.as_of.days_until(date));
        item.calibration_status = fm.calibration_status.clone();
        out.push(item);
    }
    out
}

/// The schedule of one recurrence.
#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    pub next_due: Option<Date>,
    pub grace_until: Option<Date>,
    pub state: State,
    /// No occurrence falls due after `until:`.
    pub ended: bool,
}

/// The next due date and state of `r` (D3). `last` is the latest done date, `earliest` the first (it phases
/// a fixed grid with no `since:`); `within` is `[due] within` (the default lead), `soon` the soon window of
/// this run (`--within`, else `within`).
pub fn schedule(r: &Recurs, last: Option<Date>, earliest: Option<Date>, as_of: Date, within: Period, soon: Period) -> Schedule {
    let next: Option<Date>;
    let mut never = false;
    match r.on {
        None => {
            next = match (last, r.since) {
                (Some(l), _) => Some(r.every.add(l)),
                (None, Some(s)) => Some(s),
                (None, None) => {
                    never = true;
                    Some(as_of)
                }
            };
        }
        Some(on) => {
            let reference = r.since.or(earliest).unwrap_or(as_of);
            let g0 = first_on_or_after(on, reference);
            let grid = |k: i64| grid_point(on, r.every, g0, k);
            next = match last {
                Some(l) => {
                    // the occurrence a completion is for: the latest grid point whose lead window has opened by then
                    let lead_end = r.lead.unwrap_or(within).add(l);
                    let cap = l.add_days((r.every.min_days() - 1).max(0));
                    let x = lead_end.min(cap);
                    let mut k = (g0.days_until(x)).div_euclid(r.every.min_days().max(1)) + 1;
                    while grid(k) > x {
                        k -= 1;
                    }
                    while grid(k + 1) <= x {
                        k += 1;
                    }
                    if r.since.is_some() && k < 0 {
                        Some(g0)
                    } else {
                        Some(grid(k + 1))
                    }
                }
                None if r.since.is_some() => Some(g0),
                None => {
                    never = true;
                    Some(first_on_or_after(on, as_of))
                }
            };
        }
    }
    let ended = matches!((next, r.until), (Some(n), Some(u)) if n > u);
    let grace_until = next.map(|n| r.grace.map(|g| g.add(n)).unwrap_or(n));
    let state = match (never, next, grace_until) {
        (true, _, _) => State::Never,
        (_, Some(n), Some(g)) => {
            let start = [Some(soon.sub(n)), r.lead.map(|l| l.sub(n))].into_iter().flatten().min().unwrap_or(n);
            if as_of > g {
                State::Overdue
            } else if as_of >= n {
                State::Due
            } else if as_of >= start {
                State::Soon
            } else {
                State::Ok
            }
        }
        _ => State::Ok,
    };
    Schedule { next_due: next, grace_until, state, ended }
}

/// The first date on or after `d` that matches `on`.
fn first_on_or_after(on: OnPoint, d: Date) -> Date {
    match on {
        OnPoint::MonthDay(m, day) => {
            let c = Date { y: d.y, m, d: day.min(days_in_month(d.y, m)) };
            if c >= d {
                c
            } else {
                Date { y: d.y + 1, m, d: day.min(days_in_month(d.y + 1, m)) }
            }
        }
        OnPoint::Day(day) => {
            let c = Date { y: d.y, m: d.m, d: day.min(days_in_month(d.y, d.m)) };
            if c >= d {
                c
            } else {
                d.add_months_on(1, day)
            }
        }
        OnPoint::Weekday(w) => d.add_days(i64::from((w + 7 - d.weekday()) % 7)),
    }
}

/// Grid point `k` of a fixed schedule starting at `g0` (always computed from `g0` and the `on:` day).
fn grid_point(on: OnPoint, every: Period, g0: Date, k: i64) -> Date {
    let n = i64::from(every.n) * k;
    match (on, every.unit) {
        (OnPoint::MonthDay(_, day), _) => g0.add_months_on(12 * n, day),
        (OnPoint::Day(day), _) => g0.add_months_on(n, day),
        (OnPoint::Weekday(_), _) => g0.add_days(7 * n),
    }
}

// ── TestCase done dates ──────────────────────────────────────────────────────

/// The done date of a recurring TestCase.
#[derive(Debug, Default)]
pub struct TcDone {
    pub date: Option<Date>,
    pub source: Option<String>,
    pub failing: bool,
    pub undetermined: Option<String>,
}

/// The pass date of one stored record: its tool-kept `lastPass`, else (for a passing record of an older
/// sidecar) its own timestamp.
fn record_pass(results: &ResultsData, r: &crate::result_records::ResultRecord) -> Result<Option<(Date, String)>, String> {
    if let Some(lp) = results.record_dates.get(&crate::results::record_key_string(r)).and_then(|d| d.last_pass.as_ref()) {
        return Ok(Date::parse(&lp.date).map(|d| (d, lp.source.clone())));
    }
    if r.verdict != crate::results::Verdict::Pass {
        return Ok(None);
    }
    match crate::results::record_timestamp_date(r) {
        Some((d, s)) => Ok(Some((d, s.to_string()))),
        None => Err(format!("its pass on {} carries no date (no finishedAt, startedAt or ingestedOn)", r.scenario.as_deref().unwrap_or("the TestCase"))),
    }
}

/// D4: the latest pass of the TestCase (the oldest of the per-scenario and per-rig latest passes).
pub fn testcase_done(tc: &RawElement, elements: &[RawElement], results: Option<&ResultsData>) -> TcDone {
    let mut out = TcDone::default();
    let Some(results) = results else { return out };
    let Some(id) = tc.frontmatter.id.as_deref() else { return out };
    let unhealthy = crate::result_join::unhealthy_environments(elements);
    let envs = tc.frontmatter.runs_on.clone().unwrap_or_default();
    out.failing = if envs.is_empty() {
        crate::results::testcase_verdict(tc, Some(results)) == crate::safety_case::Verdict::Fail
    } else {
        crate::results::testcase_verdict_in_envs(tc, results, &envs, &unhealthy) == crate::safety_case::Verdict::Fail
    };
    let scenarios = crate::results::gherkin_scenario_titles(&tc.doc);
    // the latest pass among `records` (already restricted to one rig when `runsOn:` is given)
    let latest = |records: &[&crate::result_records::ResultRecord], undetermined: &mut Option<String>| -> Option<(Date, String)> {
        let mut whole: Option<(Date, String)> = None;
        let mut per: BTreeMap<String, (Date, String)> = BTreeMap::new();
        for r in records {
            match record_pass(results, r) {
                Ok(Some(p)) => {
                    let slot = match &r.scenario {
                        None => &mut whole,
                        Some(s) => {
                            let cur = per.entry(s.clone()).or_insert_with(|| p.clone());
                            if p.0 > cur.0 {
                                *cur = p;
                            }
                            continue;
                        }
                    };
                    if slot.as_ref().is_none_or(|w| p.0 > w.0) {
                        *slot = Some(p);
                    }
                }
                Ok(None) => {}
                Err(m) => *undetermined = Some(m),
            }
        }
        // scenario-level passes count only when every scenario has one: the oldest of them
        let scen = if scenarios.is_empty() {
            per.values().max_by_key(|p| p.0).cloned()
        } else if scenarios.iter().all(|s| per.contains_key(s)) {
            scenarios.iter().filter_map(|s| per.get(s)).min_by_key(|p| p.0).cloned()
        } else {
            None
        };
        [whole, scen].into_iter().flatten().max_by_key(|p| p.0)
    };
    let all: Vec<&crate::result_records::ResultRecord> = results.records.iter().filter(|r| r.test_case == id).collect();
    let mut undetermined = None;
    let found = if envs.is_empty() {
        latest(&all, &mut undetermined)
    } else {
        // every rig must have been re-tested: the oldest of the per-rig latest passes
        let mut per_rig = Vec::new();
        for env in &envs {
            if unhealthy.contains(env) {
                per_rig.push(None);
                continue;
            }
            let on: Vec<&crate::result_records::ResultRecord> = all.iter().copied().filter(|r| r.provenance.as_ref().and_then(|p| p.environment.as_deref()) == Some(env.as_str())).collect();
            per_rig.push(latest(&on, &mut undetermined));
        }
        if per_rig.iter().all(Option::is_some) {
            per_rig.into_iter().flatten().min_by_key(|p| p.0)
        } else {
            None
        }
    };
    match found {
        Some((d, s)) => {
            out.date = Some(d);
            out.source = Some(s);
        }
        None if all.is_empty() => {
            // function-level or session-log evidence carries no per-test date: the date of that ingest
            if crate::results::testcase_verdict(tc, Some(results)) == crate::safety_case::Verdict::Pass {
                let at = results.leaf_meta.as_ref().or(results.scenario_meta.as_ref()).map(|m| m.ingested_at_unix).unwrap_or(results.ingested_at_unix);
                out.date = Some(local_date_of(at as i64));
                out.source = Some("ingested".to_string());
            }
        }
        None => {}
    }
    if out.date.is_none() {
        out.undetermined = undetermined;
    }
    out
}

// ── Findings ──────────────────────────────────────────────────────────────────

fn finding(code: &'static str, file: &str, message: String) -> Finding {
    let severity = match code.as_bytes()[0] {
        b'E' => Severity::Error,
        b'I' => Severity::Info,
        _ => Severity::Warning,
    };
    Finding { code, file: file.to_string(), message, severity }
}

/// The plain-validate shape checks (`E780`, `E781`, `E782`) and the `[due]` problems.
pub fn shape_findings(elements: &[RawElement], resolver: &Resolver, reg: &crate::user_types::UserTypeRegistry, users: &HashMap<String, String>, due: &DueConfig, cfg_file: Option<&str>) -> Vec<Finding> {
    let mut out = Vec::new();
    if let Some(f) = cfg_file {
        for p in &due.problems {
            out.push(finding("E780", f, p.clone()));
        }
    }
    for e in elements {
        let fm = &e.frontmatter;
        let who = label(e);
        let decl = reg.of(fm.element_type.as_ref());
        let hosts = hosts_recurs(e, reg);
        if let (Some(v), true) = (fm.recurs.as_ref(), hosts) {
            if let Err(errs) = parse_recurs(v) {
                for m in errs {
                    out.push(finding("E780", &e.file_path, format!("{who}: malformed `recurs:` — {m}")));
                }
            }
        }
        let takes_completions = builtin_hosts_completions(fm.element_type.as_ref()) || decl.is_some_and(|d| d.recurs && d.done_field.is_none());
        if let (Some(v), true) = (fm.completions.as_ref(), takes_completions) {
            let (_, errs) = parse_completions(v, users);
            for m in errs {
                out.push(finding("E781", &e.file_path, format!("{who}: {m}")));
            }
        }
        if let (Some(r), Some(ElementType::ReviewRecord)) = (fm.repeats.as_deref(), fm.element_type.as_ref()) {
            match resolver.resolve_ref(elements, r) {
                None => out.push(finding("E782", &e.file_path, format!("{who}: `repeats: {r}` resolves to no element — it names the first ReviewRecord of the chain, the one carrying `recurs:`"))),
                Some(h) if h.frontmatter.element_type != Some(ElementType::ReviewRecord) || h.frontmatter.recurs.is_none() => out.push(finding(
                    "E782",
                    &e.file_path,
                    format!("{who}: `repeats: {r}` is not a ReviewRecord with `recurs:` — name the first record of the chain, the one carrying `recurs:`"),
                )),
                Some(h) if h.qualified_name == e.qualified_name => {
                    out.push(finding("E782", &e.file_path, format!("{who}: `repeats:` names the record itself")))
                }
                _ => {}
            }
        }
    }
    out
}

/// The as-of findings (`W780`–`W783`, `I780`, `I781`, `W943`) of an agenda. Draft elements raise none.
pub fn agenda_findings(items: &[AgendaItem], as_of: Date) -> Vec<Finding> {
    let mut out = Vec::new();
    for i in items {
        let who = &i.id;
        if i.is_expiry() {
            let field = i.field.as_deref().unwrap_or("");
            let date = i.next_due.map(|d| d.to_string()).unwrap_or_default();
            let rr = i.element_type == "ResidualRisk";
            // W943 (GH #341) keeps its own code and condition, now under --as-of; never draft-suppressed.
            if rr {
                if i.state == State::Expired {
                    out.push(finding("W943", &i.file, format!("the decision expired on {date}: review it and set a new `expires`")));
                } else if i.state == State::Expiring && !i.draft {
                    out.push(finding("I781", &i.file, format!("{who}: `expires` {date} falls within the lead window as of {as_of}")));
                }
                continue;
            }
            if i.draft {
                continue;
            }
            match i.state {
                State::Expired if i.element_type == "TestEnvironment" && i.calibration_status.as_deref() == Some("valid") => out.push(finding(
                    "W783",
                    &i.file,
                    format!("{who}: calibrationDue {date} has passed as of {as_of} but calibrationStatus is still `valid` — recalibrate and set a new calibrationDue, or set calibrationStatus: expired"),
                )),
                State::Expired => out.push(finding("W781", &i.file, format!("{who}: {field} {date} has passed as of {as_of} — renew it"))),
                State::Expiring => out.push(finding("I781", &i.file, format!("{who}: {field} {date} falls within the lead window as of {as_of} ({} day(s) left)", i.days_left.unwrap_or(0)))),
                _ => {}
            }
            continue;
        }
        if i.draft || i.state == State::Ended {
            continue;
        }
        let every = i.recurs.as_ref().map(|r| r.every.iso()).unwrap_or_default();
        let due = i.next_due.map(|d| d.to_string()).unwrap_or_default();
        let last = i.last_done.map(|d| format!("last done {d}")).unwrap_or_else(|| "never done".to_string());
        if let Some(why) = &i.undetermined {
            out.push(finding("W782", &i.file, format!("{who}: the done date of this {every} recurrence cannot be determined — {why}")));
        }
        match i.base {
            State::Overdue => out.push(finding(
                "W780",
                &i.file,
                format!("{who}: overdue as of {as_of} — due {due}{} ({last}, every {every}){}", grace_note(i), if i.state == State::Failing { "; its latest run failed" } else { "" }),
            )),
            State::Never => out.push(finding("W780", &i.file, format!("{who}: never done and due as of {as_of} (every {every}); record the first occurrence or give `since:`"))),
            State::Due | State::Soon => out.push(finding("I780", &i.file, format!("{who}: {} {due} as of {as_of} ({last}, every {every})", if i.base == State::Due { "due" } else { "falls due" }))),
            _ => {}
        }
    }
    out
}

fn grace_note(i: &AgendaItem) -> String {
    match (i.grace_until, i.next_due) {
        (Some(g), Some(n)) if g != n => format!(", grace until {g}"),
        _ => String::new(),
    }
}

// ── Rendering ─────────────────────────────────────────────────────────────────

/// The `due --json` document.
pub fn agenda_json(items: &[AgendaItem], as_of: Date, within: Period) -> serde_json::Value {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for i in items {
        *counts.entry(i.state.name()).or_default() += 1;
    }
    serde_json::json!({
        "schemaVersion": "1.0",
        "asOf": as_of.to_string(),
        "within": within.iso(),
        "items": items.iter().map(AgendaItem::to_json).collect::<Vec<_>>(),
        "counts": counts,
    })
}

/// The `due` text report.
pub fn agenda_text(items: &[AgendaItem], as_of: Date, within: Period) -> String {
    let mut s = format!("# Due as of {as_of} (soon window {within})\n\n");
    if items.is_empty() {
        s.push_str("Nothing recurs or expires in this model (`recurs:` on a TestCase, PlanningItem, ReviewRecord or a type declared `recurs = true`; `expires = true` on a date field).\n");
        return s;
    }
    s.push_str("| State | Due | Days | Element | What | Last done |\n|---|---|---|---|---|---|\n");
    for i in items {
        let what = i.what();
        let days = i.days_text();
        let last = i.last_done_text();
        let name = if i.name.is_empty() { String::new() } else { format!(" {}", i.name) };
        s.push_str(&format!(
            "| {}{} | {} | {} | {}{} | {} | {} |\n",
            i.state.name(),
            if i.draft { " (draft)" } else { "" },
            i.next_due.map(|d| d.to_string()).unwrap_or_else(|| "—".into()),
            days,
            i.id,
            name,
            what,
            last
        ));
    }
    let n = |st: State| items.iter().filter(|i| i.state == st).count();
    s.push_str(&format!(
        "\n{} item(s): {} overdue, {} due, {} soon, {} never done, {} failing, {} expired, {} expiring.\n",
        items.len(),
        n(State::Overdue),
        n(State::Due),
        n(State::Soon),
        n(State::Never),
        n(State::Failing),
        n(State::Expired),
        n(State::Expiring)
    ));
    s
}

fn ics_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n")
}

/// Fold an iCalendar content line at 75 octets (RFC 5545 §3.1).
fn ics_fold(line: &str, out: &mut String) {
    let mut cur = 0usize;
    let mut first = true;
    let mut buf = String::new();
    for ch in line.chars() {
        let w = ch.len_utf8();
        let limit = if first { 75 } else { 74 };
        if cur + w > limit {
            out.push_str(&buf);
            out.push_str("\r\n ");
            buf.clear();
            cur = 0;
            first = false;
        }
        buf.push(ch);
        cur += w;
    }
    out.push_str(&buf);
    out.push_str("\r\n");
}

/// The `due --format ics` calendar: one `VTODO` per item (RFC 5545).
pub fn agenda_ics(items: &[AgendaItem], as_of: Date) -> String {
    let mut out = String::new();
    for l in ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//syscribe//due//EN", "CALSCALE:GREGORIAN"] {
        ics_fold(l, &mut out);
    }
    for i in items.iter().filter(|i| i.next_due.is_some() && i.state != State::Ended) {
        let due = i.next_due.expect("filtered");
        let uid = match &i.field {
            Some(f) => format!("{}-{f}@syscribe", i.id.replace("::", "-")),
            None => format!("{}@syscribe", i.id.replace("::", "-")),
        };
        let summary = match &i.field {
            Some(f) => format!("{} {}: {f} expires", i.id, i.name),
            None => format!("{} {}", i.id, i.name),
        };
        let mut lines = vec![
            "BEGIN:VTODO".to_string(),
            format!("UID:{uid}"),
            format!("DTSTAMP:{}T000000Z", as_of.compact()),
            format!("SUMMARY:{}", ics_escape(summary.trim())),
            format!("DTSTART;VALUE=DATE:{}", due.compact()),
            format!("DUE;VALUE=DATE:{}", due.compact()),
        ];
        if let Some(r) = i.rrule() {
            lines.push(format!("RRULE:{r}"));
        }
        let mut desc = format!("state {} as of {as_of}", i.state.name());
        if let Some(d) = i.last_done {
            desc.push_str(&format!("; last done {d}"));
        }
        desc.push_str(&format!("; {}", i.file));
        lines.push(format!("DESCRIPTION:{}", ics_escape(&desc)));
        lines.push("STATUS:NEEDS-ACTION".to_string());
        lines.push("END:VTODO".to_string());
        for l in lines {
            ics_fold(&l, &mut out);
        }
    }
    ics_fold("END:VCALENDAR", &mut out);
    out
}

/// The `next` tie-break of a recurring PlanningItem (D7): `Some(rank)` when it is offered (0 overdue or never,
/// 1 due, 2 soon), `None` when it is not yet within its window.
pub fn next_rank(state: State) -> Option<u8> {
    match state {
        State::Overdue | State::Never | State::Failing => Some(0),
        State::Due => Some(1),
        State::Soon => Some(2),
        _ => None,
    }
}

/// A set of the qualified names with a parseable `recurs:` (for readers that only need to know).
pub fn recurring_qnames(elements: &[RawElement], reg: &crate::user_types::UserTypeRegistry) -> HashSet<String> {
    elements
        .iter()
        .filter(|e| hosts_recurs(e, reg) && e.frontmatter.recurs.as_ref().is_some_and(|v| parse_recurs(v).is_ok()))
        .map(|e| e.qualified_name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Date {
        Date::parse(s).unwrap()
    }

    #[test]
    fn dates_round_trip_and_reject_impossible_days() {
        for s in ["1970-01-01", "2000-02-29", "2026-12-23", "1899-12-31", "2400-02-29"] {
            assert_eq!(Date::from_days(d(s).to_days()).to_string(), s);
        }
        assert!(Date::parse("2026-02-29").is_none());
        assert!(Date::parse("2026-13-01").is_none());
        assert!(Date::parse("2026-1-01").is_none());
        assert_eq!(d("2026-12-23").weekday(), 2); // a Wednesday
        assert_eq!(timestamp_date("2026-03-01T23:30:00-05:00"), Some(d("2026-03-01")));
    }

    #[test]
    fn month_arithmetic_clamps_from_the_anchor() {
        let m1 = Period::parse("P1M").unwrap();
        let m2 = Period::parse("P2M").unwrap();
        assert_eq!(m1.add(d("2026-01-31")), d("2026-02-28"));
        assert_eq!(m2.add(d("2026-01-31")), d("2026-03-31"));
        assert_eq!(Period::parse("P1Y").unwrap().add(d("2028-02-29")), d("2029-02-28"));
        assert_eq!(m1.sub(d("2026-03-31")), d("2026-02-28"));
        assert_eq!(Period::parse("P2W").unwrap().add(d("2026-12-23")), d("2027-01-06"));
    }

    #[test]
    fn the_period_grammar() {
        for (s, iso) in [("P6M", "P6M"), ("every 6 months", "P6M"), ("quarterly", "P3M"), ("annually", "P1Y"), ("every 1 day", "P1D"), ("Weekly", "P1W")] {
            assert_eq!(Period::parse(s).unwrap().iso(), iso, "{s}");
        }
        for s in ["P1Y6M", "P0D", "fortnightly", "PT8H", "P", "every 0 weeks", "every six months", "P-1M"] {
            assert!(Period::parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn the_on_point_must_fit_the_unit() {
        let y = |s: &str| serde_yaml::from_str::<Y>(s).unwrap();
        assert!(parse_recurs(&y("{every: P1Y, on: \"03-01\"}")).is_ok());
        assert!(parse_recurs(&y("{every: P1M, on: \"01\"}")).is_ok());
        assert!(parse_recurs(&y("{every: P1M, on: 15}")).is_ok());
        assert!(parse_recurs(&y("{every: P2W, on: fri}")).is_ok());
        for bad in ["{every: P1W, on: \"03-01\"}", "{every: P1D, on: monday}", "{every: P1Y, on: \"02-30\"}", "{every: P1M, on: \"32\"}", "{on: \"01\"}", "{every: P1M, since: 2026-05-01, until: 2026-01-01}"] {
            assert!(parse_recurs(&y(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn floating_and_fixed_schedules() {
        let r = parse_recurs(&serde_yaml::from_str("{every: P1Y, grace: P30D}").unwrap()).unwrap();
        let w = Period::days(30);
        let s = |as_of: &str| schedule(&r, Some(d("2026-04-11")), None, d(as_of), w, w);
        assert_eq!(s("2027-03-15").state, State::Soon);
        assert_eq!(s("2027-04-20").state, State::Due);
        assert_eq!(s("2027-05-12").state, State::Overdue);
        assert_eq!(s("2027-05-11").state, State::Due);
        let f = parse_recurs(&serde_yaml::from_str("{every: P1M, on: \"01\", lead: P3D}").unwrap()).unwrap();
        let next = |done: &str| schedule(&f, Some(d(done)), Some(d(done)), d("2026-12-20"), w, w).next_due.unwrap();
        assert_eq!(next("2026-11-29"), d("2027-01-01"), "early completion counts for the upcoming occurrence");
        assert_eq!(next("2026-12-01"), d("2027-01-01"));
        assert_eq!(next("2026-12-15"), d("2027-01-01"), "a late completion does not skip the next");
        let q = parse_recurs(&serde_yaml::from_str("{every: P3M, on: \"15\", since: 2026-01-01}").unwrap()).unwrap();
        assert_eq!(schedule(&q, None, None, d("2025-12-01"), w, w).next_due, Some(d("2026-01-15")));
        assert_eq!(schedule(&q, Some(d("2026-01-14")), None, d("2026-02-01"), w, w).next_due, Some(d("2026-04-15")));
        let wk = parse_recurs(&serde_yaml::from_str("{every: P1W, on: monday}").unwrap()).unwrap();
        assert_eq!(schedule(&wk, Some(d("2026-12-21")), Some(d("2026-12-21")), d("2026-12-23"), w, w).next_due, Some(d("2026-12-28")));
    }

    #[test]
    fn completions_need_a_date_and_a_known_outcome() {
        let y: Y = serde_yaml::from_str("[{date: 2026-10-01}, {date: 2026-11-01, outcome: skipped}, {date: x}, {date: 2026-10-02, outcome: maybe}, {date: 2026-10-03, by: Ana}]").unwrap();
        let (ok, errs) = parse_completions(&y, &HashMap::new());
        assert_eq!(ok.len(), 2);
        assert_eq!(errs.len(), 3, "{errs:?}");
        assert_eq!(latest_done(&ok), Some(d("2026-10-01")));
    }

    #[test]
    fn appending_a_completion_changes_neither_the_suspect_projection_nor_the_seal() {
        let parse = |text: &str| {
            let (yaml, body) = crate::frontmatter::split_frontmatter(text);
            RawElement {
                qualified_name: "PI-X-001".into(),
                file_path: "x.md".into(),
                frontmatter: crate::frontmatter::parse_frontmatter(yaml.unwrap()).unwrap(),
                doc: body.to_string(),
                parse_issue: None,
                derived: HashMap::new(),
                derive_findings: Vec::new(),
                locale_docs: Default::default(),
                about_notes: Default::default(),
                imported: None,
            }
        };
        let base = "---\ntype: PlanningItem\nid: PI-X-001\nname: Chore\nstatus: todo\nrecurs: P1M\n---\n\nBody.\n";
        let more = "---\ntype: PlanningItem\nid: PI-X-001\nname: Chore\nstatus: todo\nrecurs: P1M\ncompletions:\n  - date: 2026-12-01\n---\n\nBody.\n";
        let changed = "---\ntype: PlanningItem\nid: PI-X-001\nname: Chore\nstatus: todo\nrecurs: P2M\n---\n\nBody.\n";
        let (a, b, c) = (parse(base), parse(more), parse(changed));
        assert_eq!(crate::suspect::projection_hash(&a), crate::suspect::projection_hash(&b));
        assert_eq!(crate::suspect::content_hash(&a), crate::suspect::content_hash(&b));
        assert_ne!(crate::suspect::projection_hash(&a), crate::suspect::projection_hash(&c), "recurs: is normative");
    }
}
