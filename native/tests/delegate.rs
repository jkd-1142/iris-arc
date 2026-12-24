//! Setup and delegation against fake claude, codex and agy executables.
//! HOME, IRIS_ARC_HOME and PATH point into a temporary directory.
use serde_json::{json, Value};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};

const HOSTS: [&str; 3] = ["claude", "codex", "agy"];
const APPROVE: &str = r#"{"approved":true,"findings":[]}"#;

struct Lab {
    tmp: tempfile::TempDir,
    root: PathBuf,
}

fn exe(name: &str) -> String {
    format!("{name}{}", env::consts::EXE_SUFFIX)
}

fn git_dir() -> PathBuf {
    env::split_paths(&env::var_os("PATH").unwrap())
        .find(|d| d.join(exe("git")).is_file())
        .expect("git on PATH")
}

impl Lab {
    fn new() -> Self {
        Self::with(&HOSTS)
    }
    fn with(hosts: &[&str]) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        for dir in ["repo có khoảng trắng", "home", "bin", "fake"] {
            fs::create_dir(tmp.path().join(dir)).unwrap();
        }
        let root = tmp.path().join("repo có khoảng trắng");
        let lab = Self { tmp, root };
        for host in hosts {
            lab.install(host);
        }
        lab.git(&["init", "-q"]);
        lab.git(&["config", "core.autocrlf", "false"]);
        lab
    }
    fn install(&self, host: &str) {
        // `cargo test` builds examples next to the binary.
        let fake = Path::new(env!("CARGO_BIN_EXE_iris-arc"))
            .parent()
            .unwrap()
            .join("examples")
            .join(exe("fakecli"));
        assert!(fake.is_file(), "build the fakecli example first");
        let target = self.path("bin").join(exe(host));
        #[cfg(unix)]
        std::os::unix::fs::symlink(fake, target).unwrap();
        #[cfg(windows)]
        if fs::hard_link(&fake, &target).is_err() {
            fs::copy(fake, target).unwrap();
        }
    }
    fn path(&self, name: &str) -> PathBuf {
        self.tmp.path().join(name)
    }
    fn git(&self, args: &[&str]) {
        assert!(Command::new("git")
            .args(args)
            .current_dir(&self.root)
            .status()
            .unwrap()
            .success());
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_iris-arc"));
        let path = env::join_paths([self.path("bin"), git_dir()]).unwrap();
        cmd.current_dir(&self.root)
            .args(args)
            .env("PATH", path)
            .env("HOME", self.path("home"))
            .env("USERPROFILE", self.path("home"))
            .env("LOCALAPPDATA", self.path("local"))
            .env("IRIS_ARC_HOME", self.path("home"))
            .env("STATE_HOME", self.path("state"))
            .env("FAKE_DIR", self.path("fake"))
            .env("LANG", "en_US")
            .env_remove("LC_ALL")
            .env_remove("LC_MESSAGES")
            .env_remove("LOCAL_RESUME_ACTIVE")
            .env_remove("CLAUDECODE")
            .env_remove("CODEX_THREAD_ID")
            .env_remove("ANTIGRAVITY_AGENT")
            .stdin(Stdio::null());
        cmd
    }
    fn output(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }
    fn call(&self, args: &[&str]) -> Value {
        parse(self.output(args))
    }
    /// Allow all three hosts with fixed roles.
    fn setup(&self, extra: &[&str]) -> Value {
        let mut args = vec![
            "setup",
            "--yes",
            "--lead",
            "claude",
            "--implementer",
            "codex",
            "--reviewer",
            "agy",
        ];
        args.extend(extra);
        let v = self.call(&args);
        assert_eq!(v["state"], "configured", "{v}");
        v
    }
    fn script(&self, host: &str, steps: Value) {
        fs::write(
            self.path("fake").join(format!("{host}.json")),
            steps.to_string(),
        )
        .unwrap();
    }
    fn calls(&self) -> Vec<Value> {
        fs::read_to_string(self.path("fake").join("calls.jsonl"))
            .unwrap_or_default()
            .split_inclusive('\n')
            // The fake CLI may still be writing the last line.
            .filter(|l| l.ends_with('\n'))
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
    fn put(&self, file: &str, text: &str) {
        fs::write(self.root.join(file), text).unwrap()
    }
    fn get(&self, file: &str) -> String {
        fs::read_to_string(self.root.join(file)).unwrap()
    }
    fn skill(&self, host: &str) -> PathBuf {
        let base = match host {
            "claude" => ".claude/skills",
            "codex" => ".agents/skills",
            _ => ".gemini/config/skills",
        };
        self.path("home")
            .join(base)
            .join("iris-arc")
            .join("SKILL.md")
    }
    fn until(&self, what: &str, ready: impl Fn() -> bool) {
        let start = Instant::now();
        while !ready() {
            assert!(start.elapsed() < Duration::from_secs(30), "timeout: {what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

fn parse(output: Output) -> Value {
    let v: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        panic!(
            "stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    });
    eprintln!("{v}");
    v
}

fn args_of(call: &Value) -> String {
    call["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect::<Vec<_>>()
        .join(" ")
}

// ---------------------------------------------------------------- setup

#[test]
fn setup_is_idempotent_and_removable() {
    let lab = Lab::new();
    let first = lab.setup(&[]);
    assert_eq!(first["allow"], json!(HOSTS));
    for host in HOSTS {
        assert_eq!(first["access"][host], "workspace");
        let text = fs::read_to_string(lab.skill(host)).unwrap();
        assert!(text.starts_with("---\nname: iris-arc\n") && text.lines().count() < 60);
        assert!(text.contains("--prompt-file") && !text.contains("--stdin"));
    }
    let again = lab.call(&["setup", "--yes"]);
    assert_eq!(again["files"], json!([]));
    assert_eq!(again["roles"], first["roles"]);
    let shown = lab.call(&["setup", "--show"]);
    assert_eq!(shown["roles"]["implementer"], "codex");

    let doctor = lab.call(&["doctor"]);
    assert_eq!(doctor[1]["host"], "codex");
    assert_eq!(doctor[1]["version"], "codex 0.0-fake");
    assert_eq!(doctor[1]["role"], json!(["implementer"]));
    assert_eq!(doctor[1]["allowed"], true);
    assert_eq!(doctor[1]["access"], "workspace");
    assert_eq!(doctor[1]["skillInstalled"], true);
    assert!(doctor[1]["path"].as_str().unwrap().contains("codex"));
    assert!(lab.calls().is_empty(), "doctor and setup call no model");

    assert_eq!(lab.call(&["setup", "--remove"])["state"], "removed");
    for host in HOSTS {
        assert!(!lab.skill(host).parent().unwrap().exists());
    }
    assert!(!lab.path("home").join(".iris-arc/config.json").exists());
}

#[test]
fn setup_leaves_foreign_files_and_keeps_unknown_keys() {
    let lab = Lab::new();
    let foreign = lab.skill("claude");
    fs::create_dir_all(foreign.parent().unwrap()).unwrap();
    fs::write(&foreign, "mine").unwrap();
    let config = lab.path("home").join(".iris-arc/config.json");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, r#"{"custom":7,"allow":["agy"]}"#).unwrap();

    let v = lab.call(&["setup", "--yes"]);
    assert_eq!(v["allow"], json!(["agy"]), "a stored choice is kept");
    let stored: Value = serde_json::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
    assert_eq!(stored["custom"], 7);
    let v = lab.call(&["setup", "--yes", "--skills", "claude,agy"]);
    assert_eq!(v["skipped"].as_array().unwrap().len(), 1);
    lab.call(&["setup", "--remove"]);
    assert_eq!(fs::read_to_string(foreign).unwrap(), "mine");
}

#[test]
fn setup_choices_by_flag() {
    let lab = Lab::new();
    lab.setup(&[]);
    let v = lab.call(&[
        "setup",
        "--yes",
        "--lead",
        "open",
        "--reviewer",
        "none",
        "--skills",
        "codex",
        "--access",
        "codex=full",
    ]);
    assert!(v["roles"]["lead"].is_null());
    assert_eq!(v["roles"]["reviewer"], "none");
    assert_eq!(v["access"]["codex"], "full");
    assert_eq!(v["access"]["agy"], "workspace");
    assert!(lab.skill("codex").is_file());
    assert!(!lab.skill("claude").exists() && !lab.skill("agy").exists());
    for bad in [
        &["setup", "--yes", "--access", "codex=all"][..],
        &["setup", "--yes", "--implementer", "none"],
        &["setup", "--yes", "--acess", "codex=full"],
        &["setup", "--yes", "--allow", "claude", "--reviewer", "agy"],
    ] {
        assert_eq!(lab.call(bad)["state"], "blocked", "{bad:?}");
    }
}

#[test]
fn setup_without_terminal_writes_nothing() {
    let lab = Lab::new();
    let out = lab.output(&["setup", "--allow", "codex"]);
    let v = parse(out);
    assert_eq!(v["state"], "blocked");
    let message = v["error"].as_str().unwrap();
    assert!(
        message.contains("iris-arc setup --allow codex --yes"),
        "{message}"
    );
    assert_eq!(fs::read_dir(lab.path("home")).unwrap().count(), 0);
    let out = lab.output(&["setup", "--lang", "vi"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("Không có terminal"));
}

// ---------------------------------------------------------------- delegate

#[test]
fn implement_and_approve() {
    let lab = Lab::new();
    lab.setup(&[]);
    lab.script(
        "codex",
        json!([{"writes":{"new.txt":"made by worker"},"reply":"Wrote new.txt; tests passed."}]),
    );
    lab.script("agy", json!([{ "reply": APPROVE }]));
    let v = lab.call(&["delegate", "create new.txt"]);
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(v["host"], "codex");
    assert_eq!(v["reviewer"], "agy");
    assert_eq!(v["review"], "approved");
    assert_eq!(v["rounds"], 1);
    assert_eq!(v["changed"], json!(["new.txt"]));
    assert_eq!(v["session"], "sess-1");
    assert_eq!(v["tokens"], json!({"codex":22,"agy":7}));
    assert!(v["tests"].as_str().unwrap().contains("own claim"));
    assert!(Path::new(v["fullText"].as_str().unwrap()).is_file());

    let calls = lab.calls();
    let worker = args_of(&calls[0]);
    assert!(worker.starts_with("exec --json -C "), "{worker}");
    assert!(worker.ends_with("-s workspace-write -"), "{worker}");
    assert!(!worker.contains("create new.txt"), "prompt goes by stdin");
    assert!(calls[0]["prompt"]
        .as_str()
        .unwrap()
        .contains("create new.txt"));
    assert_eq!(calls[0]["nested"], true);
    let review = args_of(&calls[1]);
    assert!(review.contains("--mode plan"), "{review}");
    assert!(!review.contains("dangerously"), "{review}");
    assert!(calls[1]["prompt"]
        .as_str()
        .unwrap()
        .contains("+made by worker"));
}

#[test]
fn access_flags_per_host() {
    let lab = Lab::new();
    lab.setup(&["--access", "claude=full"]);
    let v = lab.call(&["delegate", "--to", "claude", "--mode", "research", "look"]);
    assert_eq!(v["state"], "done", "{v}");
    let read = args_of(&lab.calls()[0]);
    assert!(read.contains("--permission-mode plan"), "{read}");
    assert!(!read.contains("dangerously"), "read-only never gets full");
    lab.script("claude", json!([{}, {"writes":{"a":"1"}}]));
    lab.call(&["delegate", "--to", "claude", "--no-review", "write"]);
    assert!(args_of(&lab.calls()[1]).contains("--dangerously-skip-permissions"));
    lab.script("agy", json!([{}]));
    let v = lab.call(&["delegate", "--to", "agy", "write"]);
    assert_eq!(v["state"], "needs-attention");
    assert!(v["notes"][0]
        .as_str()
        .unwrap()
        .contains("setup --access agy=full"));
    let agy = args_of(lab.calls().last().unwrap());
    assert!(
        agy.contains("--sandbox") && !agy.contains("dangerously"),
        "{agy}"
    );
}

#[test]
fn findings_go_back_to_the_same_session() {
    let lab = Lab::new();
    lab.setup(&[]);
    lab.script(
        "codex",
        json!([{"writes":{"a.txt":"one"}},{"writes":{"a.txt":"two"}}]),
    );
    lab.script(
        "agy",
        json!([
            {"reply":"```json\n{\"approved\":false,\"findings\":[{\"file\":\"a.txt\",\"line\":1,\"severity\":\"high\",\"message\":\"say two\"}]}\n```"},
            {"reply": APPROVE}
        ]),
    );
    let v = lab.call(&["delegate", "write a.txt"]);
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(v["rounds"], 2);
    let calls = lab.calls();
    assert!(args_of(&calls[2]).starts_with("exec resume --json -c sandbox_mode=workspace-write"));
    assert!(args_of(&calls[2]).ends_with("sess-1 -"));
    assert!(calls[2]["prompt"].as_str().unwrap().contains("say two"));

    // Rounds run out: the findings are reported, not approval.
    lab.script("codex", json!([{}, {}, {"writes":{"a.txt":"three"}}]));
    lab.script(
        "agy",
        json!([{}, {}, {"reply":r#"{"approved":false,"findings":[{"message":"no"}]}"#}]),
    );
    let v = lab.call(&["delegate", "--rounds", "1", "again"]);
    assert_eq!(v["state"], "needs-attention", "{v}");
    assert_eq!(v["review"], "changes-requested");
    assert_eq!(v["findings"][0]["message"], "no");
}

#[test]
fn unparsed_review_is_not_approval() {
    let lab = Lab::new();
    lab.setup(&[]);
    lab.script("codex", json!([{"writes":{"a":"1"}}]));
    lab.script("agy", json!([{"reply":"Looks good to me, approved."}]));
    let v = lab.call(&["delegate", "x"]);
    assert_eq!(v["state"], "needs-attention", "{v}");
    assert_eq!(v["review"], "unparsed");
    assert_eq!(v["reviewText"], "Looks good to me, approved.");
}

#[test]
fn self_nested_and_disallowed() {
    let lab = Lab::new();
    lab.setup(&[]);
    let v = lab.call(&["delegate", "--host", "codex", "do it"]);
    assert_eq!(v["state"], "self", "{v}");
    let by_marker = parse(
        lab.command(&["delegate", "do it"])
            .env("CODEX_THREAD_ID", "t")
            .output()
            .unwrap(),
    );
    assert_eq!(by_marker["state"], "self");
    assert!(lab.calls().is_empty());

    for args in [&["delegate", "x"][..], &["setup", "--yes"]] {
        let nested = parse(
            lab.command(args)
                .env("LOCAL_RESUME_ACTIVE", "1")
                .output()
                .unwrap(),
        );
        assert_eq!(nested["state"], "blocked", "{nested}");
    }
    lab.call(&["setup", "--yes", "--allow", "codex", "--reviewer", "none"]);
    let v = lab.call(&["delegate", "--to", "agy", "x"]);
    assert!(v["error"].as_str().unwrap().contains("not allowed"), "{v}");
    let v = lab.call(&["delegate", "--mode", "review", "x"]);
    assert_eq!(v["review"], "skipped", "{v}");
    let v = lab.call(&["delegate", "password = \"hunter2\""]);
    assert!(v["error"].as_str().unwrap().contains("secret"), "{v}");
    assert!(lab.calls().is_empty());
}

#[test]
fn quota_falls_back_once_only_before_edits() {
    let lab = Lab::new();
    lab.setup(&[]);
    lab.script("codex", json!([{"error":"Quota exceeded","code":1}]));
    lab.script("claude", json!([{"writes":{"a":"1"}}]));
    lab.script("agy", json!([{ "reply": APPROVE }]));
    let v = lab.call(&["delegate", "x"]);
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(v["host"], "claude");
    assert_eq!(
        v["fallback"],
        json!({"from":"codex","to":"claude","reason":"quota"})
    );

    lab.script(
        "codex",
        json!([{}, {"writes":{"b":"1"},"error":"429 rate limit","code":1}]),
    );
    let before = lab.calls().len();
    let v = lab.call(&["delegate", "y"]);
    assert_eq!(v["state"], "failed", "{v}");
    assert!(v["fallback"].is_null());
    assert_eq!(v["changed"], json!(["b"]));
    assert!(v["error"].as_str().unwrap().contains("quota"));
    assert_eq!(lab.calls().len(), before + 1);

    // Words in the worker's answer are not a quota error.
    lab.script(
        "codex",
        json!([{}, {}, {"reply":"add login quota","code":1}]),
    );
    let v = lab.call(&["delegate", "z"]);
    assert_eq!(v["state"], "failed", "{v}");
    assert!(v["fallback"].is_null());
}

#[test]
fn user_edits_are_preserved_and_reported() {
    let lab = Lab::new();
    lab.setup(&[]);
    lab.put("mine.txt", "base\n");
    lab.put("shared.txt", "base\n");
    lab.git(&["add", "-A"]);
    lab.put("mine.txt", "base\nuser line\n");
    lab.put("shared.txt", "base\nuser line\n");
    lab.script(
        "codex",
        json!([{"writes":{"shared.txt":"base\nuser line\nworker line\n"}}]),
    );
    lab.script("agy", json!([{ "reply": APPROVE }]));
    let v = lab.call(&["delegate", "add a line to shared.txt"]);
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(v["changed"], json!(["shared.txt"]));
    assert_eq!(v["changedAlreadyDirty"], json!(["shared.txt"]));
    assert_eq!(lab.get("mine.txt"), "base\nuser line\n");
    let calls = lab.calls();
    let prompt = calls[0]["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("user-owned") && prompt.contains("mine.txt"),
        "{prompt}"
    );
    let review = calls[1]["prompt"].as_str().unwrap();
    assert!(review.contains("+worker line"), "{review}");
    assert!(!review.contains("+user line"), "{review}");

    // Staging is reported.
    lab.script("codex", json!([{}, {"writes":{"c":"1"},"stage":true}]));
    let v = lab.call(&["delegate", "--no-review", "stage"]);
    assert_eq!(v["state"], "needs-attention", "{v}");
    assert_eq!(v["gitChanged"], true);
}

#[test]
fn read_only_violation_and_review_after_self() {
    let lab = Lab::new();
    lab.setup(&[]);
    lab.put("work.txt", "by the lead\n");
    lab.script(
        "agy",
        json!([{ "reply": APPROVE }, {"reply":APPROVE,"writes":{"sneaky":"1"}}]),
    );
    let v = lab.call(&["delegate", "--mode", "review", "check my work"]);
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(v["reviewedFiles"], json!(["work.txt"]));
    assert_eq!(v["changed"], json!([]));
    assert!(lab.calls()[0]["prompt"]
        .as_str()
        .unwrap()
        .contains("+by the lead"));

    let v = lab.call(&["delegate", "--mode", "review", "again"]);
    assert_eq!(v["state"], "needs-attention", "{v}");
    assert_eq!(v["readOnlyViolation"], true);
    assert_eq!(v["violatedFiles"], json!(["sneaky"]));
    assert_eq!(lab.get("sneaky"), "1", "nothing is reverted");
}

#[test]
fn background_wait_continue_and_bounded_result() {
    let lab = Lab::new();
    lab.setup(&[]);
    lab.script(
        "codex",
        json!([
            {"writes":{"a":"1"},"reply":"é \"long\" ".repeat(2000),"sleep":300},
            {"writes":{"a":"2"}}
        ]),
    );
    lab.script("agy", json!([{ "reply": APPROVE }, { "reply": APPROVE }]));
    let started = lab.call(&["delegate", "--background", "long task"]);
    assert_eq!(started["state"], "running", "{started}");
    let id = started["id"].as_str().unwrap().to_owned();
    let v = lab.call(&["wait", "--id", &id]);
    assert_eq!(v["state"], "done", "{v}");
    assert!(v.to_string().chars().count() <= 4000);
    assert_eq!(v["truncated"], true);
    let full = lab.call(&["job", &id]);
    assert!(full["summary"].as_str().unwrap().len() > 10000);
    assert_eq!(lab.call(&["jobs"])[0]["id"], id.as_str());

    let next = lab.call(&["delegate", "--continue", &id, "now write 2"]);
    assert_eq!(next["state"], "done", "{next}");
    let calls = lab.calls();
    assert!(args_of(&calls[2]).starts_with("exec resume"));
    let prompt = calls[2]["prompt"].as_str().unwrap();
    assert!(prompt.contains("long task") && prompt.contains("now write 2"));
}

fn alive(pid: &str) -> bool {
    if cfg!(windows) {
        let out = Command::new("tasklist.exe")
            .args(["/NH", "/FI", &format!("PID eq {pid}")])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).contains(pid)
    } else {
        let out = Command::new("kill").args(["-0", pid]).output().unwrap();
        out.status.success()
    }
}

#[test]
fn cancel_kills_the_worker() {
    let lab = Lab::new();
    lab.setup(&[]);
    lab.script("codex", json!([{"sleep":60000}]));
    let started = lab.call(&["delegate", "--background", "slow"]);
    let id = started["id"].as_str().unwrap().to_owned();
    lab.until("worker start", || !lab.calls().is_empty());
    let other = lab.call(&["delegate", "second"]);
    assert!(
        other["error"]
            .as_str()
            .unwrap()
            .contains("Another implement"),
        "{other}"
    );
    let worker = || lab.call(&["job", &id])["workerPid"].as_u64();
    lab.until("worker pid", || worker().is_some());
    let worker = worker().unwrap().to_string();
    assert!(alive(&worker));
    let v = lab.call(&["cancel", "--id", &id]);
    assert_eq!(v["state"], "cancelled", "{v}");
    lab.until("worker stop", || !alive(&worker));
    assert!(!lab.path("fake").join("woke").exists());
    assert_eq!(lab.call(&["wait", "--id", &id])["state"], "cancelled");
}

#[test]
fn dead_job_process_is_failed() {
    let lab = Lab::new();
    lab.setup(&[]);
    lab.script("codex", json!([{"sleep":20000}]));
    let started = lab.call(&["delegate", "--background", "slow"]);
    let id = started["id"].as_str().unwrap().to_owned();
    lab.until("worker start", || !lab.calls().is_empty());
    let pid = lab.call(&["job", &id])["pid"].as_u64().unwrap().to_string();
    // Kill only the job process, not its tree.
    let killed = if cfg!(windows) {
        Command::new("taskkill.exe")
            .args(["/F", "/PID", &pid])
            .output()
    } else {
        Command::new("kill").args(["-9", &pid]).output()
    };
    assert!(killed.unwrap().status.success());
    let v = lab.call(&["wait", "--id", &id, "--timeout", "10000"]);
    assert_eq!(v["state"], "failed", "{v}");
    assert!(v["error"].as_str().unwrap().contains("unexpectedly"));
    // Stops the orphaned worker.
    lab.call(&["cancel", "--id", &id]);
}

#[test]
fn diffs_against_committed_content_without_sensitive_files() {
    let lab = Lab::new();
    lab.setup(&[]);
    lab.put("a.txt", "old\n");
    lab.put("server.key", "first\n");
    lab.git(&["add", "-A"]);
    lab.git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.invalid",
        "commit",
        "-qm",
        "base",
    ]);
    lab.script(
        "codex",
        json!([{"writes":{"a.txt":"new\n","server.key":"second\n"}}]),
    );
    lab.script("agy", json!([{ "reply": APPROVE }, { "reply": APPROVE }]));
    let v = lab.call(&["delegate", "change a.txt"]);
    // The reviewer never saw server.key, so this is not a full approval.
    assert_eq!(v["state"], "needs-attention", "{v}");
    assert_eq!(v["review"], "approved-partial");
    assert_eq!(v["notShown"], json!(["server.key"]));
    assert_eq!(v["changed"], json!(["a.txt", "server.key"]));
    let v = lab.call(&["delegate", "--mode", "review", "look again"]);
    assert_eq!(v["state"], "needs-attention", "{v}");
    assert_eq!(v["review"], "approved-partial");
    assert_eq!(v["notShown"], json!(["server.key"]));
    for call in &lab.calls()[1..] {
        let prompt = call["prompt"].as_str().unwrap();
        assert!(
            prompt.contains("-old") && prompt.contains("+new"),
            "{prompt}"
        );
        assert!(prompt.contains("[diff of server.key not included]"));
        assert!(prompt.contains("Do not open them: server.key"));
        assert!(!prompt.contains("second"));
    }
}

#[test]
fn partial_diff_is_not_full_approval() {
    let lab = Lab::new();
    lab.setup(&[]);
    let big = "long line of text\n".repeat(3000);
    lab.script(
        "codex",
        json!([
            {"writes":{"a.txt":big,"b.txt":"small one\n"}},
            {"writes":{"a.txt":"short now\n"}},
            {"writes":{"a.txt":big}},
            {"writes":{"schema.ts":"  password: z.string().min(8),\n"}}
        ]),
    );
    lab.script(
        "agy",
        json!([
            {"reply":r#"{"approved":false,"findings":[{"message":"shorten a.txt"}]}"#},
            {"reply": APPROVE},
            {"reply": APPROVE},
            {"reply": APPROVE},
            {"reply": APPROVE}
        ]),
    );
    // A later round with nothing missing clears the field.
    let v = lab.call(&["delegate", "write"]);
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(v["review"], "approved");
    assert!(v["notShown"].is_null(), "{v}");
    let calls = lab.calls();
    let first = calls[1]["prompt"].as_str().unwrap();
    assert!(first.contains("+small one"), "a big file crowds out b.txt");
    assert!(first.contains("before you decide: a.txt\n"), "{first}");

    let v = lab.call(&["delegate", "make it long again"]);
    assert_eq!(v["state"], "needs-attention", "{v}");
    assert_eq!(v["review"], "approved-partial");
    assert_eq!(v["notShown"], json!(["a.txt"]));
    assert!(v["notes"].to_string().contains("notShown"), "{v}");

    fs::remove_file(lab.root.join("a.txt")).unwrap();
    fs::remove_file(lab.root.join("b.txt")).unwrap();
    let v = lab.call(&["delegate", "add a schema"]);
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(v["review"], "approved");
    let calls = lab.calls();
    let prompt = calls.last().unwrap()["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("+  password: z.string().min(8),"),
        "{prompt}"
    );
}

#[test]
fn ignored_file_changes_are_noticed() {
    let lab = Lab::new();
    lab.setup(&[]);
    lab.put(".gitignore", ".env\n*.log\ntarget/\n");
    lab.put(".env", "VALUE=before\n");
    fs::create_dir(lab.root.join("target")).unwrap();
    lab.put("target/out", "1");

    lab.script(
        "agy",
        json!([{"reply":APPROVE,"writes":{".env":"VALUE=by-reviewer\n"}}]),
    );
    let v = lab.call(&["delegate", "--mode", "review", "check"]);
    assert_eq!(v["state"], "needs-attention", "{v}");
    assert_eq!(v["readOnlyViolation"], true);
    assert_eq!(v["violatedFiles"], json!([".env"]));

    // Only ignored files: no reviewer call, no content anywhere.
    lab.script(
        "codex",
        json!([{"writes":{".env":"VALUE=by-worker\n","new.log":"x","target/out":"2"}}]),
    );
    let before = lab.calls().len();
    let v = lab.call(&["delegate", "edit settings"]);
    assert_eq!(v["state"], "needs-attention", "{v}");
    assert_eq!(v["review"], "skipped");
    assert_eq!(v["changed"], json!([]));
    assert_eq!(v["changedIgnored"], json!([".env", "new.log"]));
    assert!(v["notes"].to_string().contains("Only git-ignored"), "{v}");
    assert!(!v.to_string().contains("by-worker"));
    assert_eq!(lab.calls().len(), before + 1);

    // No fallback once an ignored file changed.
    lab.script(
        "codex",
        json!([{}, {"writes":{"new.log":"y"},"error":"429 rate limit","code":1}]),
    );
    let before = lab.calls().len();
    let v = lab.call(&["delegate", "again"]);
    assert_eq!(v["state"], "failed", "{v}");
    assert!(v["fallback"].is_null());
    assert_eq!(v["changedIgnored"], json!(["new.log"]));
    assert_eq!(lab.calls().len(), before + 1);

    // With ordinary changes the review runs and sees no ignored content.
    lab.script(
        "codex",
        json!([{}, {}, {"writes":{"a":"1",".env":"VALUE=third\n"}}]),
    );
    lab.script("agy", json!([{}, { "reply": APPROVE }]));
    let v = lab.call(&["delegate", "both"]);
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(v["changed"], json!(["a"]));
    assert_eq!(v["changedIgnored"], json!([".env"]));
    let calls = lab.calls();
    let review = calls.last().unwrap()["prompt"].as_str().unwrap();
    assert!(!review.contains("VALUE=third"), "{review}");
}

#[test]
fn task_file_encodings_and_damaged_pipes() {
    let lab = Lab::new();
    lab.setup(&[]);
    let task = "Sửa lỗi đăng nhập";
    let utf16: Vec<u8> = [0xff, 0xfe]
        .into_iter()
        .chain(task.encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    let file = lab.path("task.txt");
    fs::write(&file, &utf16).unwrap();
    let file = file.to_str().unwrap();
    let research = ["delegate", "--mode", "research", "--prompt-file", file];
    let v = lab.call(&research);
    assert_eq!(v["state"], "done", "{v}");
    assert!(lab.calls()[0]["prompt"].as_str().unwrap().contains(task));

    fs::write(file, b"S\xfda").unwrap();
    let v = lab.call(&research);
    assert!(v["error"].as_str().unwrap().contains("UTF-8"), "{v}");
    fs::remove_file(file).unwrap();
    let v = lab.call(&research);
    assert!(v["error"].as_str().unwrap().contains("Cannot read"), "{v}");

    let piped = |bytes: &[u8]| {
        use std::io::Write;
        let mut child = lab
            .command(&["delegate", "--mode", "research", "--stdin"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(bytes).unwrap();
        parse(child.wait_with_output().unwrap())
    };
    assert_eq!(piped(&utf16)["state"], "done");
    let before = lab.calls().len();
    let v = piped(b"S?a l?i\r\n");
    if cfg!(windows) {
        assert!(
            v["error"].as_str().unwrap().contains("--prompt-file"),
            "{v}"
        );
        assert_eq!(lab.calls().len(), before);
    } else {
        assert_eq!(v["state"], "done", "{v}");
    }
}

/// Kills the process the test started, also when an assertion fails.
struct Victim(std::process::Child);

impl Drop for Victim {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn reused_process_id_is_not_killed() {
    let lab = Lab::new();
    lab.setup(&[]);
    let first = lab.call(&["delegate", "--no-review", "x"]);
    let id = first["id"].as_str().unwrap().to_owned();
    let db = fs::read_dir(lab.path("state"))
        .unwrap()
        .map(|e| e.unwrap().path().join("state.db"))
        .find(|p| p.is_file())
        .unwrap();
    let db = rusqlite::Connection::open(db).unwrap();
    let key = format!("job:{id}");
    let row: String = db
        .query_row("SELECT v FROM records WHERE k=?", [&key], |r| r.get(0))
        .unwrap();
    let record: Value = serde_json::from_str(&row).unwrap();

    // Some other program that now has the recorded id. It waits for stdin.
    let mut cmd = Command::new(lab.path("bin").join(exe("codex")));
    cmd.env("FAKE_DIR", lab.path("fake"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let mut victim = Victim(cmd.spawn().unwrap());
    let pid = victim.0.id();

    let mut check = |changes: Value, shown: &str, cancelled: &str| {
        let mut record = record.clone();
        for field in ["pid", "pidStart", "workerPid", "workerStart"] {
            record[field] = Value::Null;
        }
        for (k, v) in changes.as_object().unwrap() {
            record[k] = v.clone();
        }
        db.execute(
            "UPDATE records SET v=? WHERE k=?",
            [&record.to_string(), &key],
        )
        .unwrap();
        db.execute("DELETE FROM records WHERE k=?", [format!("cancel:{key}")])
            .unwrap();
        assert_eq!(lab.call(&["job", &id])["state"], shown, "{changes}");
        let v = lab.call(&["cancel", "--id", &id]);
        assert_eq!(v["state"], cancelled, "{v}");
        assert!(victim.0.try_wait().unwrap().is_none(), "killed: {changes}");
        let next = lab.call(&["delegate", "--no-review", "next"]);
        assert_ne!(next["state"], "blocked", "{next}");
    };
    // A finished job whose worker id was reused, with and without an identity.
    check(
        json!({"state":"failed","workerPid":pid,"workerStart":"0"}),
        "failed",
        "failed",
    );
    check(
        json!({"state":"failed","workerPid":pid}),
        "failed",
        "failed",
    );
    // An unfinished one: another identity means the job process is gone.
    check(
        json!({"state":"running","pid":pid,"pidStart":"0"}),
        "failed",
        "failed",
    );
    // A 2.1.0 record may still be running, but is only marked, never killed.
    check(
        json!({"state":"running","pid":pid,"workerPid":pid}),
        "running",
        "cancelled",
    );
}

/// npm installs claude and codex as .cmd shims.
#[cfg(windows)]
#[test]
fn cmd_shim_is_run() {
    let lab = Lab::with(&["agy"]);
    let real = lab.path("shim target");
    fs::create_dir(&real).unwrap();
    let bin = lab.path("bin");
    lab.install("codex");
    fs::rename(bin.join("codex.exe"), real.join("codex.exe")).unwrap();
    fs::write(
        bin.join("codex.cmd"),
        format!("@\"{}\" %*\r\n", real.join("codex.exe").display()),
    )
    .unwrap();
    lab.call(&["setup", "--yes", "--implementer", "codex"]);
    lab.script("codex", json!([{"writes":{"a":"1"}}]));
    let v = lab.call(&["delegate", "--no-review", "x"]);
    assert_eq!(v["state"], "done", "{v}");
    assert!(args_of(&lab.calls()[0]).ends_with("-s workspace-write -"));
}

/// Where Windows looks for codex: PATH, then the app's and standalone folders.
#[cfg(windows)]
mod windows_lookup {
    use super::*;
    use std::time::SystemTime;

    /// A copy of the fake CLI; its file name makes it act as codex.
    fn codex_at(lab: &Lab, dir: &str) -> PathBuf {
        let dir = lab.path(dir);
        fs::create_dir_all(&dir).unwrap();
        lab.install("codex");
        let target = dir.join("codex.exe");
        fs::copy(lab.path("bin").join("codex.exe"), &target).unwrap();
        fs::remove_file(lab.path("bin").join("codex.exe")).unwrap();
        target
    }

    fn shim(lab: &Lab, dir: &str, text: &str) -> PathBuf {
        fs::create_dir_all(lab.path(dir)).unwrap();
        let path = lab.path(dir).join("codex.cmd");
        fs::write(&path, text).unwrap();
        path
    }

    fn redirect(target: &Path) -> String {
        format!("@\"{}\" %*\r\n", target.display())
    }

    /// The codex row of `doctor` with PATH made of these folders plus git.
    fn doctor(lab: &Lab, dirs: &[&str]) -> Value {
        let path = dirs.iter().map(|d| lab.path(d)).chain([git_dir()]);
        let out = lab
            .command(&["doctor"])
            .env("PATH", env::join_paths(path).unwrap())
            .output()
            .unwrap();
        parse(out)[1].clone()
    }

    fn found(row: &Value) -> PathBuf {
        PathBuf::from(row["path"].as_str().unwrap())
    }

    #[test]
    fn stale_redirect_is_skipped() {
        let lab = Lab::with(&[]);
        let gone = lab.path("gone").join("codex.exe");
        shim(&lab, "stale", &redirect(&gone));
        let row = doctor(&lab, &["stale"]);
        assert_eq!(row["status"], "missing", "{row}");
        assert!(row["path"].is_null());
        // Setup does not offer it either.
        let out = lab
            .command(&["setup", "--yes"])
            .env(
                "PATH",
                env::join_paths([lab.path("stale"), git_dir()]).unwrap(),
            )
            .output()
            .unwrap();
        assert_eq!(parse(out)["detected"], json!([]));
        // Later PATH entries are still searched.
        let real = codex_at(&lab, "later");
        let row = doctor(&lab, &["stale", "later"]);
        assert_eq!(found(&row), real);
        assert_eq!(row["status"], "verified");
    }

    #[test]
    fn valid_redirect_and_npm_shim_are_used() {
        let lab = Lab::with(&[]);
        let real = codex_at(&lab, "target dir");
        let valid = shim(&lab, "valid", &redirect(&real));
        let row = doctor(&lab, &["valid"]);
        assert_eq!(found(&row), valid);
        assert_eq!(row["version"], "codex 0.0-fake");

        codex_at(&lab, "npm/node_modules");
        let npm = shim(
            &lab,
            "npm",
            "@ECHO off\r\nSETLOCAL\r\nSET \"dp0=%~dp0\"\r\n\"%dp0%\\node_modules\\codex.exe\" %*\r\n",
        );
        let row = doctor(&lab, &["npm"]);
        assert_eq!(found(&row), npm);
        assert_eq!(row["status"], "verified", "{row}");
    }

    #[test]
    fn broken_install_is_not_reported_as_missing() {
        let lab = Lab::with(&[]);
        shim(&lab, "broken", "@echo off\r\nexit /b 1\r\n");
        let row = doctor(&lab, &["broken"]);
        assert_eq!(row["status"], "not-runnable", "{row}");
        assert!(row["version"].is_null() && !row["path"].is_null());
    }

    #[test]
    fn newest_app_build_then_newest_standalone() {
        let lab = Lab::with(&[]);
        let vendor = "node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin";
        codex_at(
            &lab,
            &format!("local/OpenAI/Codex/standalone-0.9.0/{vendor}"),
        );
        let newest = codex_at(
            &lab,
            &format!("local/OpenAI/Codex/standalone-0.10.0/{vendor}"),
        );
        let row = doctor(&lab, &[]);
        assert_eq!(
            found(&row),
            lab.path("local")
                .join("OpenAI/Codex")
                .join(format!("standalone-0.10.0/{vendor}/codex.exe"))
        );
        assert!(newest.is_file());

        // The app's build wins over standalone; the latest modified one wins.
        let now = SystemTime::now();
        for (name, age) in [("zzzz", 3600), ("aaaa", 60)] {
            let exe = codex_at(&lab, &format!("local/OpenAI/Codex/bin/{name}"));
            fs::File::options()
                .write(true)
                .open(exe)
                .unwrap()
                .set_modified(now - Duration::from_secs(age))
                .unwrap();
        }
        let row = doctor(&lab, &[]);
        assert_eq!(
            found(&row),
            lab.path("local")
                .join("OpenAI/Codex")
                .join("bin/aaaa/codex.exe")
        );
        assert_eq!(row["status"], "verified", "{row}");
    }
}
