use serde_json::Value;
use std::{fs, path::PathBuf, process::Command};
struct Repo {
    _tmp: tempfile::TempDir,
    root: PathBuf,
}
impl Repo {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo có khoảng trắng");
        fs::create_dir(&root).unwrap();
        assert!(Command::new("git")
            .args(["init", "-q"])
            .current_dir(&root)
            .status()
            .unwrap()
            .success());
        Self { _tmp: tmp, root }
    }
    fn call(&self, args: &[&str]) -> Value {
        let result = Command::new(env!("CARGO_BIN_EXE_iris-arc"))
            .current_dir(&self.root)
            .env("STATE_HOME", self._tmp.path().join("state"))
            .env("LOCALAPPDATA", self._tmp.path().join("local"))
            .args(args)
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&result.stdout)
            .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&result.stderr)));
        eprintln!("{v}");
        v
    }
    fn put(&self, f: &str, s: &str) {
        fs::write(self.root.join(f), s).unwrap()
    }
    fn init(&self) {
        self.put("f.js", "module.exports=(a,b)=>a-b");
        self.put(
            "f.test.js",
            "require('node:test')('sum',()=>require('node:assert').equal(require('./f')(4,2),6))",
        )
    }
}
const RUN: &[&str] = &[
    "run",
    "--file",
    "f.js",
    "--test",
    "f.test.js",
    "--from",
    "a-b",
    "--to",
    "a+b",
    "--id",
    "add",
    "--preview",
];
#[test]
fn area() {
    let r = Repo::new();
    assert_eq!(
        r.call(&["code", "area(3,4) => 12; area(8,5) => 40", "--id", "area"])["evidence"]["pass"],
        2
    );
    r.put("new.txt", "a");
    assert_eq!(r.call(&["status", "--id", "area"])["state"], "stale");
    assert_eq!(r.call(&["làm típ"])["state"], "verified");
    assert_eq!(r.call(&["recheck", "--id", "area"])["state"], "verified")
}
#[test]
fn conflict() {
    let r = Repo::new();
    r.init();
    assert_eq!(r.call(RUN)["state"], "preview");
    r.put("f.js", "manual");
    assert_eq!(r.call(&["resume", "--apply"])["state"], "blocked");
    assert_eq!(fs::read_to_string(r.root.join("f.js")).unwrap(), "manual")
}
#[test]
fn background() {
    let r = Repo::new();
    r.init();
    assert_eq!(r.call(RUN)["state"], "preview");
    r.call(&["resume", "--id", "add", "--apply", "--background"]);
    assert_eq!(r.call(&["wait", "--id", "add"])["state"], "verified")
}
#[test]
fn infer() {
    let r = Repo::new();
    r.init();
    assert_eq!(
        r.call(&[
            "code",
            "fix sum",
            "--test",
            "f.test.js",
            "--engine",
            "search"
        ])["state"],
        "verified"
    )
}
#[test]
fn no_false_verified_without_engine_search() {
    let r = Repo::new();
    r.init();
    let v = r.call(&["code", "Add a login form", "--test", "f.test.js"]);
    assert_eq!(v["state"], "blocked");
    let err = v["error"].as_str().unwrap();
    assert!(err.contains("--adapter cli"), "{err}");
    assert!(err.contains("--allow-host"), "{err}");
    assert!(err.contains("--engine search"), "{err}");
    assert_eq!(
        fs::read_to_string(r.root.join("f.js")).unwrap(),
        "module.exports=(a,b)=>a-b"
    );
}
#[test]
fn missing_module_requires_goal_mention_or_search() {
    let r = Repo::new();
    r.put(
        "module.test.mjs",
        r#"import test from 'node:test'
import assert from 'node:assert/strict'
import {unique} from './src/unique.mjs'
test('arrays',()=>{
 assert.deepEqual(unique([1,2,1]), [1,2])
 assert.deepEqual(unique([4,1,3,4]), [4,1,3])
})
"#,
    );
    let blocked = r.call(&["code", "Add a login form"]);
    assert_eq!(blocked["state"], "blocked");
    assert!(!r.root.join("src/unique.mjs").exists());
    assert_eq!(
        r.call(&["code", "Add a login form", "--engine", "search"])["state"],
        "verified"
    );
}
#[test]
fn blind_approval_refused_without_include_source() {
    let r = Repo::new();
    r.init();
    let v = r.call(&[
        "run",
        "--file",
        "f.js",
        "--test",
        "f.test.js",
        "--from",
        "a-b",
        "--to",
        "a+b",
        "--adapter",
        "cli",
        "--host",
        "agy",
        "--allow-host",
        "agy",
    ]);
    assert_eq!(v["state"], "blocked");
    let err = v["error"].as_str().unwrap();
    assert!(err.contains("--include-source"), "{err}");
    assert!(err.to_lowercase().contains("excerpt"), "{err}");
    assert!(v["unresolved"].is_null());
}
#[test]
fn resume_missing_allow_host_prints_flag_without_unresolved() {
    let r = Repo::new();
    r.init();
    let v = r.call(&[
        "run",
        "--file",
        "f.js",
        "--test",
        "f.test.js",
        "--from",
        "a-b",
        "--to",
        "a+b",
        "--id",
        "consent",
        "--adapter",
        "cli",
        "--host",
        "agy",
    ]);
    assert_eq!(v["state"], "blocked");
    let err = v["error"].as_str().unwrap();
    assert!(err.contains("--allow-host agy"), "{err}");
    assert!(v["unresolved"].is_null());
    let resumed = r.call(&["resume", "--id", "consent", "--host", "claude"]);
    assert_eq!(resumed["state"], "blocked");
    let rerr = resumed["error"].as_str().unwrap();
    assert!(rerr.contains("--allow-host claude"), "{rerr}");
    assert!(resumed["unresolved"].is_null());
}
#[test]
fn resume_with_host_moves_unpinned_implementer_and_quota_auth_roles() {
    let r = Repo::new();
    r.init();
    // Establish agy as lead via connect.
    assert_eq!(r.call(&["connect", "--agent", "agy"])["lead"], "agy");
    // Create a task with preview so no provider call happens.
    let created = r.call(&[
        "run",
        "--file",
        "f.js",
        "--test",
        "f.test.js",
        "--from",
        "a-b",
        "--to",
        "a+b",
        "--id",
        "handoff",
        "--preview",
        "--host",
        "agy",
    ]);
    assert_eq!(created["effective"]["lead"], "agy");
    assert_eq!(created["effective"]["implementer"], "agy");
    // Resume with --host claude: unpinned implementer moves to claude; lead stays agy.
    let resumed = r.call(&["resume", "--id", "handoff", "--host", "claude", "--apply"]);
    assert_eq!(resumed["state"], "verified");
    assert_eq!(resumed["owner"], "claude");
    assert_eq!(resumed["effective"]["implementer"], "claude");
    assert_eq!(resumed["effective"]["lead"], "agy");
    assert_eq!(r.call(&["roles"])["lead"], "agy");
}
#[test]
fn retry_unresolved_requires_id_and_records_history() {
    let r = Repo::new();
    r.init();
    r.call(RUN);
    // Inject unresolved directly into sqlite state.db.
    let state_dir = r.call(&["state-dir"]);
    let db_path = PathBuf::from(state_dir.as_str().unwrap()).join("state.db");
    let conn = rusqlite::Connection::open(&db_path).unwrap();
    let raw: String = conn
        .query_row("SELECT v FROM records WHERE k='task:add'", [], |row| {
            row.get(0)
        })
        .unwrap();
    let mut task: Value = serde_json::from_str(&raw).unwrap();
    task["unresolved"] = serde_json::json!({"host":"agy","digest":"abc","id":"old-job"});
    task["jobs"] = serde_json::json!({
        "old-job": {"id":"old-job","host":"agy","role":"reviewer","state":"running"}
    });
    conn.execute(
        "UPDATE records SET v=? WHERE k='task:add'",
        [task.to_string()],
    )
    .unwrap();
    drop(conn);

    // Without --retry-unresolved, stays blocked and error mentions the command.
    let blocked = r.call(&["resume", "--id", "add"]);
    assert_eq!(blocked["state"], "blocked");
    assert!(blocked["error"]
        .as_str()
        .unwrap()
        .contains("--retry-unresolved"));

    // Without --id, refused.
    let no_id = r.call(&["resume", "--retry-unresolved"]);
    assert_eq!(no_id["state"], "blocked");
    assert!(no_id["error"].as_str().unwrap().contains("--id"));

    // With --id and --retry-unresolved, clears unresolved, abandons old job, records history.
    let ok = r.call(&["resume", "--id", "add", "--retry-unresolved", "--apply"]);
    assert_eq!(ok["state"], "verified");
    assert!(ok["unresolved"].is_null());
    assert_eq!(ok["jobs"]["old-job"]["state"], "abandoned");
    assert!(ok["history"]
        .as_array()
        .unwrap()
        .iter()
        .any(|h| h["event"] == "retry-unresolved"));

    // Repeating resume after verified must stay verified (legacy() must not revive abandoned job).
    let again = r.call(&["resume", "--id", "add"]);
    assert_eq!(again["state"], "verified");
    assert!(again["unresolved"].is_null());
}
#[test]
fn definitive_quota_auth_handoff_moves_pinned_roles_not_lead_or_override() {
    let r = Repo::new();
    r.init();
    assert_eq!(r.call(&["connect", "--agent", "agy"])["lead"], "agy");
    // Pin implementer and reviewer to agy, create preview task.
    let created = r.call(&[
        "run",
        "--file",
        "f.js",
        "--test",
        "f.test.js",
        "--from",
        "a-b",
        "--to",
        "a+b",
        "--id",
        "quota-move",
        "--preview",
        "--roles",
        r#"{"implementer":"agy","reviewer":"agy"}"#,
    ]);
    assert_eq!(created["state"], "preview");
    // Simulate a definitive provider quota error on agy.
    let state_dir = r.call(&["state-dir"]);
    let db_path = PathBuf::from(state_dir.as_str().unwrap()).join("state.db");
    let conn = rusqlite::Connection::open(&db_path).unwrap();
    let raw: String = conn
        .query_row(
            "SELECT v FROM records WHERE k='task:quota-move'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let mut task: Value = serde_json::from_str(&raw).unwrap();
    task["reason"] = serde_json::json!({
        "state": "quota",
        "source": "provider",
        "host": "agy",
        "role": "implementer"
    });
    task["unresolved"] = Value::Null;
    conn.execute(
        "UPDATE records SET v=? WHERE k='task:quota-move'",
        [task.to_string()],
    )
    .unwrap();
    drop(conn);

    // Resume on claude with explicit --override keeping reviewer on codex.
    let resumed = r.call(&[
        "resume",
        "--id",
        "quota-move",
        "--host",
        "claude",
        "--override",
        r#"{"reviewer":"codex"}"#,
        "--apply",
    ]);
    assert_eq!(resumed["state"], "verified");
    assert_eq!(resumed["effective"]["implementer"], "claude");
    assert_eq!(resumed["effective"]["reviewer"], "codex");
    assert_eq!(resumed["effective"]["lead"], "agy");
    assert_eq!(r.call(&["roles"])["lead"], "agy");

    // Clear reason (simulating subsequent success/overwrite) and confirm persisted takeover
    // stays on claude while the one-off --override for reviewer was NOT persisted.
    let conn = rusqlite::Connection::open(&db_path).unwrap();
    let raw: String = conn
        .query_row(
            "SELECT v FROM records WHERE k='task:quota-move'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let mut task: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(task["roles"]["implementer"], "claude");
    assert_eq!(task["roles"]["reviewer"], "agy");
    assert!(task["roles"]["lead"].is_null());
    task["reason"] = Value::Null;
    task["state"] = serde_json::json!("preview");
    conn.execute(
        "UPDATE records SET v=? WHERE k='task:quota-move'",
        [task.to_string()],
    )
    .unwrap();
    drop(conn);

    let next = r.call(&["resume", "--id", "quota-move", "--host", "claude"]);
    assert_eq!(next["effective"]["implementer"], "claude");
    assert_eq!(next["effective"]["reviewer"], "agy");
    assert_eq!(next["effective"]["lead"], "agy");
}
#[test]
fn stop() {
    let r = Repo::new();
    r.init();
    r.call(RUN);
    assert_eq!(r.call(&["cancel", "--id", "add"])["state"], "cancelled");
    assert_eq!(r.call(&["resume"])["state"], "idle")
}
#[test]
fn hooks() {
    let r = Repo::new();
    r.put("AGENTS.md", "original");
    for args in [
        ["connect", ""],
        ["connect", ""],
        ["hooks", "remove"],
        ["hosts", "remove"],
    ] {
        assert!(r.call(&args)["error"].is_null())
    }
    assert_eq!(
        fs::read_to_string(r.root.join("AGENTS.md")).unwrap(),
        "original"
    )
}
#[test]
fn protected() {
    let r = Repo::new();
    r.put(".env", "a-b");
    assert_eq!(
        r.call(&[
            "run",
            "--file",
            ".env",
            "--from",
            "a-b",
            "--to",
            "a+b",
            "--test",
            "f.test.js"
        ])["state"],
        "blocked"
    );
    assert_eq!(fs::read_to_string(r.root.join(".env")).unwrap(), "a-b")
}
#[test]
fn via() {
    for h in ["claude", "codex", "agy"] {
        let r = Repo::new();
        r.init();
        r.call(RUN);
        assert_eq!(
            r.call(&["via", h, "làm tiếp", "--apply"])["state"],
            "verified"
        )
    }
}
#[test]
fn missing_consent() {
    let r = Repo::new();
    r.init();
    let mut args = RUN[..RUN.len() - 1].to_vec();
    args.extend(["--adapter", "native"]);
    assert_eq!(r.call(&args)["state"], "blocked");
    assert_eq!(
        fs::read_to_string(r.root.join("f.js")).unwrap(),
        "module.exports=(a,b)=>a-b"
    )
}
#[test]
fn review() {
    let r = Repo::new();
    r.init();
    let mut args = RUN[..RUN.len() - 1].to_vec();
    args.extend([
        "--adapter",
        "mock",
        "--roles",
        r#"{"implementer":"codex","reviewer":"claude"}"#,
        "--regression",
    ]);
    let v = r.call(&args);
    assert_eq!(v["state"], "verified");
    assert_eq!(v["jobs"][v["review"].as_str().unwrap()]["host"], "claude");
    assert_eq!(r.call(&["memory", "list"])[0]["verified"], "red-green")
}
#[test]
fn no_evidence() {
    let r = Repo::new();
    r.init();
    r.put(
        "f.test.js",
        "require('node:test')('bad',()=>{throw Error()})",
    );
    assert_eq!(r.call(RUN)["state"], "failed");
    assert_eq!(
        fs::read_to_string(r.root.join("f.js")).unwrap(),
        "module.exports=(a,b)=>a-b"
    )
}
#[test]
fn scope() {
    let r = Repo::new();
    r.init();
    assert_eq!(
        r.call(&["code", "fix", "--scope", "other/"])["state"],
        "blocked"
    )
}
#[test]
fn traversal() {
    let r = Repo::new();
    r.init();
    let outside = r._tmp.path().join("outside.js");
    fs::write(&outside, "a-b").unwrap();
    assert_eq!(
        r.call(&[
            "run",
            "--file",
            "../outside.js",
            "--from",
            "a-b",
            "--to",
            "a+b",
            "--test",
            "f.test.js"
        ])["state"],
        "blocked"
    );
    assert_eq!(fs::read_to_string(outside).unwrap(), "a-b")
}
#[test]
fn generated_modules() {
    let r = Repo::new();
    r.put(
        "module.test.mjs",
        r#"import test from 'node:test'
import assert from 'node:assert/strict'
import {unique} from './src/unique.mjs'
test('arrays',()=>{
 assert.deepEqual(unique([1,2,1]), [1,2])
 assert.deepEqual(unique([4,1,3,4]), [4,1,3])
})
"#,
    );
    assert_eq!(r.call(&["code", "unique"])["state"], "verified")
}
#[test]
fn direct_events() {
    use sha2::{Digest, Sha256};
    use std::io::Write;
    use std::process::Stdio;
    for host in ["claude", "codex", "agy"] {
        let r = Repo::new();
        r.init();
        r.call(&["connect"]);
        assert_eq!(r.call(&RUN[..RUN.len() - 1])["state"], "verified");
        r.put("note.md", "changed");
        let root = fs::canonicalize(&r.root).unwrap();
        let raw = root.to_string_lossy();
        let binding = format!(
            "{:x}",
            Sha256::digest(raw.trim_start_matches(r"\\?\").as_bytes())
        );
        let mut child = Command::new(env!("CARGO_BIN_EXE_iris-arc"))
            .current_dir(&r.root)
            .env("STATE_HOME", r._tmp.path().join("state"))
            .env("LOCALAPPDATA", r._tmp.path().join("local"))
            .env_remove("LOCAL_RESUME_ACTIVE")
            .args(["hook", host, &binding])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let event = serde_json::json!({"cwd":r.root,"hookEventName":"PreInvocation","lastUserInput":"làm tiếp","hook_event_name":"UserPromptSubmit","prompt":"làm tiếp"});
        child
            .stdin
            .take()
            .unwrap()
            .write_all(event.to_string().as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        assert!(String::from_utf8(output.stdout)
            .unwrap()
            .contains("verified"));
        let after = r.call(&["status", "--id", "add"]);
        assert_eq!(after["owner"], host);
        assert_eq!(after["generation"], 2);
    }
}
#[test]
fn explicit_reopen() {
    let r = Repo::new();
    r.init();
    r.call(RUN);
    r.call(&["cancel", "--id", "add"]);
    let blocked = r.call(&["resume", "--id", "add"]);
    assert!(blocked["error"]
        .as_str()
        .unwrap()
        .contains("--retry-cancelled"));
    assert_eq!(
        r.call(&["resume", "--id", "add", "--retry-cancelled"])["state"],
        "preview"
    );
    assert_eq!(
        r.call(&["resume", "--id", "add", "--apply"])["state"],
        "verified"
    );
}
#[test]
fn hook_diagnostics() {
    use std::{io::Write, process::Stdio};
    let r = Repo::new();
    for (prompt, ok) in [("làm tiếp", true), ("không làm tiếp", false)] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_iris-arc"))
            .current_dir(&r.root)
            .env_remove("LOCAL_RESUME_ACTIVE")
            .args(["hook", "claude", "--diagnose"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let event =
            serde_json::json!({"cwd":r.root,"hook_event_name":"UserPromptSubmit","prompt":prompt});
        write!(child.stdin.take().unwrap(), "{}", event).unwrap();
        let v: Value = serde_json::from_slice(&child.wait_with_output().unwrap().stdout).unwrap();
        assert_eq!(v["matched"], ok);
    }
    assert_eq!(r.call(&["status"]), serde_json::json!([]));
}

#[test]
fn first_agent_and_explicit_lead() {
    for first in ["claude", "codex", "agy"] {
        let repo = Repo::new();
        assert_eq!(repo.call(&["connect", "--agent", first])["lead"], first);
        let next = if first == "agy" { "codex" } else { "agy" };
        assert_eq!(repo.call(&["connect", "--agent", next])["lead"], first);
        assert_eq!(repo.call(&["roles", "--host", next])["lead"], first);
        assert_eq!(
            repo.call(&["roles", "say", &format!("{next} lead"), "--save"])["lead"],
            next
        );
        assert_eq!(repo.call(&["roles", "--host", first])["lead"], next);
    }
}

#[test]
fn first_task_sets_lead_without_connect() {
    let repo = Repo::new();
    repo.init();
    let mut args = RUN.to_vec();
    args.extend(["--host", "agy"]);
    assert_eq!(repo.call(&args)["owner"], "agy");
    assert_eq!(repo.call(&["roles", "--host", "claude"])["lead"], "agy");
    assert_eq!(
        repo.call(&["resume", "--id", "add", "--host", "claude", "--apply"])["owner"],
        "claude"
    );
    assert_eq!(repo.call(&["roles"])["lead"], "agy");
}

#[test]
fn always_on_without_plugin_or_prompt() {
    let repo = Repo::new();
    repo.init();
    let skills = repo.call(&["skills", "list"]);
    for name in ["caveman", "ponytail"] {
        assert!(skills
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["name"] == name && x["mode"] == "always" && x["builtin"] == true));
        assert_eq!(repo.call(&["skills", "disable", name])["state"], "blocked");
    }
    repo.call(&["connect"]);
    for f in ["AGENTS.md", "CLAUDE.md"] {
        let text = fs::read_to_string(repo.root.join(f)).unwrap();
        for name in ["caveman", "ponytail"] {
            assert!(text.contains(repo.call(&["skills", "inspect", name]).as_str().unwrap()));
        }
    }
    let mut args = RUN.to_vec();
    args.extend(["--skills", "skip"]);
    assert_eq!(repo.call(&args)["state"], "preview");
    let b = repo.call(&["status", "--id", "add"]);
    let full = repo.call(&["status", "--id", "add", "--full"]);
    assert!(b.to_string().len() < full.to_string().len());
    assert_eq!(
        b["builtinSkills"],
        serde_json::json!(["auto-complete", "caveman", "ponytail"])
    );
    assert_eq!(b["history"], serde_json::Value::Null);
    assert!(full["history"].is_array());
}

#[test]
fn destructive_relative_test_only_touches_temporary_copies() {
    let r = Repo::new();
    r.init();
    fs::create_dir(r.root.join("data")).unwrap();
    r.put("data/db.json", "original");
    r.put(
        "f.test.js",
        r#"const fs=require('node:fs');
require('node:test')('sum',()=>{
 require('node:assert').strictEqual(process.env.NODE_ENV,"test");
 require('node:assert').strictEqual(fs.readFileSync('data/db.json','utf8'),'original');
 fs.unlinkSync('data/db.json');
 require('node:assert').strictEqual(require('./f')(4,2),6);
});"#,
    );
    let check = || {
        assert_eq!(
            fs::read_to_string(r.root.join("data/db.json")).unwrap(),
            "original"
        )
    };
    let args = [
        "code",
        "fix sum",
        "--file",
        "f.js",
        "--test",
        "f.test.js",
        "--id",
        "add",
        "--engine",
        "search",
        "--preview",
    ];
    assert_eq!(r.call(&args)["state"], "preview");
    check();
    assert_eq!(
        r.call(&["resume", "--apply", "--id", "add"])["state"],
        "verified"
    );
    check();
    assert_eq!(r.call(&["recheck", "--id", "add"])["state"], "verified");
    check();
}

#[test]
fn manual_connection_does_not_install_resume_handlers() {
    let r = Repo::new();
    r.put("AGENTS.md", "user");
    assert_eq!(
        r.call(&["connect", "--manual", "--agent", "agy"])["lead"],
        "agy"
    );
    for f in [
        ".agents/hooks.json",
        ".codex/hooks.json",
        ".claude/settings.local.json",
        "CLAUDE.md",
    ] {
        assert!(!r.root.join(f).exists());
    }
    r.call(&["connect"]);
    let result = r.call(&["connect", "--manual"]);
    assert!(result["hooks"]
        .as_array()
        .unwrap()
        .iter()
        .all(|v| v["installed"] == false));
    assert_eq!(
        fs::read_to_string(r.root.join("AGENTS.md")).unwrap(),
        "user"
    );
}
