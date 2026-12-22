//! Integration tests for the MCP server's tolerance of messages sent before
//! `initialize` (GH #615). Realises TC-TRS-MCP-054 (REQ-TRS-MCP-051).
//!
//! GitHub Copilot CLI opens every stdio MCP server with a `server/discover`
//! request. The server must answer it with JSON-RPC error -32601 (method not
//! found), ignore stray notifications, keep waiting for `initialize`, and then
//! serve normally — and an unknown method after the handshake must get -32601
//! too, never end the server.

mod common;
use common::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// Spawn `syscribe mcp --no-watch -m <root>`, write `lines` to stdin, close it,
/// and return (every JSON-RPC message the server wrote, exit success).
fn run_session(lines: &[Value]) -> (Vec<Value>, bool) {
    let model = fixture_copy();
    let mut child = Command::new(env!("CARGO_BIN_EXE_syscribe"))
        .args(["mcp", "--no-watch", "-m"])
        .arg(&model)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn syscribe mcp");
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();

    // Read stdout on a thread so a full pipe never blocks the server.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if let Ok(v) = serde_json::from_str::<Value>(line.trim()) {
                out.push(v);
            }
        }
        let _ = tx.send(out);
    });

    for l in lines {
        writeln!(stdin, "{}", serde_json::to_string(l).unwrap()).unwrap();
        stdin.flush().unwrap();
        // Let each message be handled in order before the next arrives, so a
        // request answered asynchronously is not overtaken by EOF.
        std::thread::sleep(Duration::from_millis(150));
    }
    drop(stdin);

    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break Some(s);
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let out = rx.recv_timeout(Duration::from_secs(10)).unwrap_or_default();
    let mut err = String::new();
    let _ = stderr.read_to_string(&mut err);
    let ok = status.map(|s| s.success()).unwrap_or(false);
    if !ok {
        eprintln!("server stderr:\n{err}");
    }
    (out, ok)
}

fn by_id(out: &[Value], id: i64) -> &Value {
    out.iter()
        .find(|v| v.get("id").and_then(|x| x.as_i64()) == Some(id))
        .unwrap_or_else(|| panic!("no reply for id {id} in {out:#?}"))
}

fn assert_method_not_found(out: &[Value], id: i64) {
    let v = by_id(out, id);
    let code = v.pointer("/error/code").and_then(|c| c.as_i64());
    assert_eq!(code, Some(-32601), "id {id} answered with -32601, got {v}");
}

fn initialize(id: i64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18",
        "capabilities": {},
        "clientInfo": {"name": "syscribe-test", "version": "0"}
    }})
}

fn initialized() -> Value {
    json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
}

fn tools_list(id: i64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/list", "params": {}})
}

fn discover(id: i64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "server/discover", "params": {}})
}

fn assert_tools(out: &[Value], id: i64) {
    let tools = by_id(out, id)
        .pointer("/result/tools")
        .and_then(|t| t.as_array())
        .unwrap_or_else(|| panic!("tools/list id {id} returned tools: {out:#?}"));
    assert!(tools.iter().any(|t| t["name"] == "get_element"), "get_element listed");
}

#[test]
fn a_request_before_initialize_gets_method_not_found_and_the_session_proceeds() {
    // The issue's reproduction followed by a normal Copilot-style handshake.
    let (out, ok) = run_session(&[discover(0), initialize(1), initialized(), tools_list(2)]);
    assert_method_not_found(&out, 0);
    assert!(by_id(&out, 1).pointer("/result/serverInfo").is_some(), "initialize answered: {out:#?}");
    assert_tools(&out, 2);
    assert!(ok, "server exits 0 when stdin closes");
}

#[test]
fn notifications_and_several_requests_before_initialize_are_tolerated() {
    let (out, ok) = run_session(&[
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 99}}),
        discover(0),
        tools_list(5),
        json!({"jsonrpc": "2.0", "id": 6, "method": "ping"}),
        initialize(1),
        initialized(),
        tools_list(2),
    ]);
    assert_method_not_found(&out, 0);
    assert_method_not_found(&out, 5);
    assert!(by_id(&out, 6).get("result").is_some(), "ping before initialize is answered: {out:#?}");
    assert!(by_id(&out, 1).pointer("/result/serverInfo").is_some());
    assert_tools(&out, 2);
    assert!(ok);
}

#[test]
fn an_unknown_method_after_initialize_gets_method_not_found_and_the_server_keeps_serving() {
    let (out, ok) = run_session(&[initialize(1), initialized(), discover(2), tools_list(3)]);
    assert_method_not_found(&out, 2);
    assert_tools(&out, 3);
    assert!(ok);
}

#[test]
fn stdin_closing_before_initialize_is_a_clean_exit() {
    // Exactly the issue's command: one `server/discover`, then EOF.
    let (out, ok) = run_session(&[discover(0)]);
    assert_method_not_found(&out, 0);
    assert!(ok, "no `initialize` ever arrived; the server still exits 0");
}
