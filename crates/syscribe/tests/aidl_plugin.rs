//! The reference AIDL import plugin (`examples/stdio-plugins/aidl/`, GH #372,
//! REQ-TRS-PLUGIN-001; TC-TRS-PLUGIN-001).
//!
//! Drives the real `syscribe` binary over the worked example, so the real
//! plugin runs through the stdio protocol (ADR-SYS-PLUGIN-002): the merged
//! elements validate with no errors and no plugin diagnostics, a few mapped
//! elements are checked against the documented mapping, and the plugin's own
//! standard-library unit tests are run. Skipped when `python3` is not on PATH.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn python3() -> bool {
    Command::new("python3").arg("--version").output().is_ok_and(|o| o.status.success())
}

fn example_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stdio-plugins/aidl")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let name = e.file_name();
        if name == "__pycache__" {
            continue;
        }
        let dest = to.join(&name);
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

/// A private copy of the example, so nothing the run writes lands in the tree.
fn example_copy(tag: &str) -> PathBuf {
    let tmp = std::env::temp_dir().join(format!("syscribe-aidl-example-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    copy_dir(&example_dir(), &tmp);
    tmp
}

fn run(model: &Path, args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe"))
        .arg("-m")
        .arg(model)
        .args(args)
        .output()
        .expect("spawn syscribe");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn envelope(model: &Path) -> Value {
    let (out, err, code) = run(model, &["plugins", "run", "aidl", "--dry-run"]);
    assert_eq!(code, 0, "dry run failed: {err}");
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("envelope is not JSON ({e}): {out}"))
}

fn element<'a>(env: &'a Value, qname: &str) -> &'a Value {
    env["elements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["qname"] == qname)
        .unwrap_or_else(|| panic!("no element {qname} in {env:#}"))
}

fn named<'a>(list: &'a Value, name: &str) -> &'a Value {
    list.as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == name)
        .unwrap_or_else(|| panic!("no entry {name} in {list:#}"))
}

#[test]
fn the_worked_example_validates_with_no_errors_through_the_real_plugin() {
    if !python3() {
        eprintln!("python3 not available; skipping the AIDL example");
        return;
    }
    let tmp = example_copy("validate");
    let model = tmp.join("model");
    let (out, err, code) = run(&model, &["validate", "--json"]);
    assert_eq!(code, 0, "validate failed:\n{out}\n{err}");
    let findings: Vec<Value> = serde_json::from_str(&out).unwrap();
    let errors: Vec<&Value> = findings.iter().filter(|f| f["severity"] == "error").collect();
    assert!(errors.is_empty(), "errors: {errors:#?}");
    // No plugin failure, diagnostic, dropped element or unknown type; no
    // unresolved operation type (W404) and no implementedBy problem (W023/W089).
    for code in ["W550", "W551", "W552", "W553", "W404", "W023", "W089", "E104", "E108"] {
        assert!(!findings.iter().any(|f| f["code"] == code), "{code} raised: {findings:#?}");
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn mapped_elements_match_the_documented_mapping() {
    if !python3() {
        eprintln!("python3 not available; skipping the AIDL example");
        return;
    }
    let tmp = example_copy("golden");
    let model = tmp.join("model");
    let env = envelope(&model);
    assert_eq!(env["diagnostics"], serde_json::json!([]), "the example parses cleanly");

    // `package com.example.car.media` -> nested Packages.
    assert_eq!(element(&env, "com::example::car::media")["type"], "Package");

    let svc = element(&env, "com::example::car::media::IMediaService");
    assert_eq!(svc["type"], "InterfaceDef");
    assert_eq!(svc["implementedBy"], "Interfaces/com/example/car/media/IMediaService.aidl#IMediaService");
    let ops = &svc["operations"];

    // A oneway method is an async operation; a two-way one is not.
    assert_eq!(named(ops, "seekTo")["isAsync"], true);
    assert!(named(ops, "play").get("isAsync").is_none());

    // An out parameter keeps its direction; inout too.
    let items = named(&named(ops, "readQueuePage")["parameters"], "items");
    assert_eq!(items["direction"], "out");
    assert_eq!(items["multiplicity"], "0..*");
    assert_eq!(named(&named(ops, "setVolume")["parameters"], "level")["direction"], "inout");

    // List<T> gives multiplicity 0..* on the element type, resolved through the import.
    let queue = named(&named(ops, "setQueue")["parameters"], "items");
    assert_eq!(queue["multiplicity"], "0..*");
    assert_eq!(queue["typedBy"], "Interfaces::com::example::car::media::MediaItem");

    // Return types; void has none.
    assert_eq!(named(ops, "readQueuePage")["returnType"], "ScalarValues::Integer");
    assert!(named(ops, "play").get("returnType").is_none());

    // `oneway interface` makes every method async.
    let cb = element(&env, "com::example::car::media::IMediaCallback");
    assert!(cb["operations"].as_array().unwrap().iter().all(|o| o["isAsync"] == true));

    // Parcelable -> ItemDef with features; @nullable -> 0..1; const -> isConstant + value.
    let item = element(&env, "com::example::car::media::MediaItem");
    assert_eq!(item["type"], "ItemDef");
    assert_eq!(named(&item["features"], "artist")["multiplicity"], "0..1");
    let max = named(&item["features"], "MAX_ARTWORK_BYTES");
    assert_eq!(max["isConstant"], true);
    assert_eq!(max["value"], 262144);

    // Enum -> EnumerationDef; implicit values count on from the last explicit one.
    let state = element(&env, "com::example::car::media::PlaybackState");
    assert_eq!(state["type"], "EnumerationDef");
    assert_eq!(named(&state["values"], "PAUSED")["value"], "3");

    // A cross-package import resolves by qualified name.
    let nav = element(&env, "com::example::car::nav::INavigationService");
    let notify = named(&nav["operations"], "notifyMediaState");
    assert_eq!(notify["isAsync"], true);
    assert_eq!(
        named(&notify["parameters"], "state")["typedBy"],
        "Interfaces::com::example::car::media::PlaybackState"
    );

    // Deterministic: the same files give the same envelope.
    assert_eq!(env, envelope(&model));
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn the_plugin_unit_tests_pass() {
    if !python3() {
        eprintln!("python3 not available; skipping the AIDL plugin unit tests");
        return;
    }
    let tmp = example_copy("unittest");
    let out = Command::new("python3")
        .arg("-B")
        .arg(tmp.join("test_aidl_plugin.py"))
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("spawn python3");
    assert!(
        out.status.success(),
        "python unit tests failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = std::fs::remove_dir_all(&tmp);
}
