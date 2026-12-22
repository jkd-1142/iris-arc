use super::*;
pub fn change(f: &str, next: &str) -> Result<V> {
    let old = if safe(f)?.try_exists()? {
        json!(hash(read(f)?))
    } else {
        V::Null
    };
    ensure!(next.len() < 2_000_000 && !secret(next), "Nội dung bị chặn");
    Ok(json!({"file":f,"next":next,"before":old,"after":hash(next)}))
}
pub fn examples(t: &mut V) -> Result<Vec<V>> {
    let re = regex::Regex::new(r"^([a-zA-Z_]\w*)\((.*)\)\s*(?:=>|->|→)\s*(.+)$")?;
    let mut name = String::new();
    let mut cases = vec![];
    for part in s(&t["goal"]).split([';', '\n']) {
        if let Some(m) = re.captures(part.trim()) {
            ensure!(name.is_empty() || name == m[1], "Cần một hàm");
            name = m[1].into();
            let args: Vec<V> = serde_json::from_str(&format!("[{}]", &m[2]))?;
            let out: V = serde_json::from_str(&m[3])?;
            cases.push((args, out))
        }
    }
    if cases.is_empty() {
        return Ok(vec![]);
    }
    ensure!(cases.len() >= 2 && cases.len() <= 50, "Cần 2–50 ví dụ");
    let target = if s(&t["target"]).is_empty() {
        format!("src/{name}.mjs")
    } else {
        s(&t["target"]).to_owned()
    };
    ensure!(local::permitted(t, &target), "Ngoài phạm vi");
    safe(&target)?;
    ensure!(
        target.ends_with(".mjs") && !Path::new(&target).exists(),
        "Đích cần là tệp .mjs mới"
    );
    let test = format!("tests/{name}.test.mjs");
    ensure!(!Path::new(&test).exists(), "Test đã tồn tại");
    let mut suite=format!("import test from 'node:test';\nimport assert from 'node:assert/strict';\nimport {{ {name} }} from {};\n",json!(format!("../{target}")));
    for (i, (args, out)) in cases.iter().enumerate() {
        suite += &format!(
            "test('{name} {}',()=>assert.deepStrictEqual({name}(...{}),{}));\n",
            i + 1,
            json!(args),
            out
        )
    }
    let expr = [
        "a*b",
        "a+b",
        "a-b",
        "a/b",
        "b-a",
        "Math.max(a,b)",
        "Math.min(a,b)",
        "a**b",
        "a%b",
        "a*b/2",
        "2*(a+b)",
        "a*a",
        "a*2",
        "a+1",
        "Math.abs(a)",
        "a.length",
        "a.trim()",
        "a.toUpperCase()",
        "a.toLowerCase()",
        "[...a].reverse().join('')",
        "[...new Set(a)]",
        "a.reduce((x,y)=>x+y,0)",
        "a.trim().toLowerCase().replace(/[^a-z0-9]+/g,'-').replace(/^-|-$/g,'')",
    ];
    let body="const cases=JSON.parse(require('fs').readFileSync(0,'utf8'));for(const [i,f] of [".to_owned()+&expr.map(|x|format!("(a,b)=>{x}")).join(",")+ "].entries()){try{if(cases.every(([args,y])=>require('util').isDeepStrictEqual(f(...args),y))){console.log(i);break}}catch{}}";
    let (_, out, _) = capture(
        process("node").args(["-e", &body]),
        &json!(cases).to_string(),
        10,
        || false,
    )?;
    let i = out
        .trim()
        .parse::<usize>()
        .context("Không tìm thấy công thức khớp")?;
    let body = format!(
        "export function {name}(arg1, arg2) {{\n  return {};\n}}\n",
        match *expr.get(i).context("Sai công thức")? {
            "a*b" => "arg1 * arg2".to_string(),
            e => regex::Regex::new(r"\b([ab])\b")?
                .replace_all(e, |m: &regex::Captures| if &m[1] == "a" {
                    "arg1"
                } else {
                    "arg2"
                })
                .to_string(),
        }
    );
    t["target"] = json!(target);
    t["test"] = json!(test);
    Ok(vec![change(&target, &body)?, change(&test, &suite)?])
}
fn test(dir: &tempfile::TempDir, t: &V, cancel: &impl Fn() -> bool) -> Result<V> {
    test_worker(dir, t, cancel, None)
}
fn test_worker(
    copy: &tempfile::TempDir,
    t: &V,
    cancel: &impl Fn() -> bool,
    store: Option<(&Store, &str)>,
) -> Result<V> {
    let dir = copy.path();
    ensure!(
        !normal(dir)?.starts_with(normal(Path::new("."))?),
        "Test directory inside project"
    );
    let f = s(&t["test"]);
    let rust = f == "Cargo.toml" || f.is_empty() && dir.join("Cargo.toml").is_file();
    let mut c = if rust {
        let mut c = process("cargo");
        c.args(["test", "--offline", "--locked"]);
        c
    } else {
        let mut c = process("node");
        c.args(["--test", "--test-reporter=tap"]);
        if !f.is_empty() {
            for file in split(f) {
                ensure!(dir.join(safe(file)?).is_file(), "Thiếu test");
                c.arg(file);
            }
        }
        c
    };
    if !rust {
        // Do not inherit app database paths or account secrets in Node tests.
        c.env_clear();
        for k in [
            "PATH",
            "SystemRoot",
            "WINDIR",
            "ComSpec",
            "PATHEXT",
            "SystemDrive",
            "LANG",
            "TZ",
        ] {
            if let Some(v) = env::var_os(k) {
                c.env(k, v);
            }
        }
        let home = tempfile::tempdir_in(dir)?;
        for k in [
            "HOME",
            "USERPROFILE",
            "LOCALAPPDATA",
            "APPDATA",
            "TEMP",
            "TMP",
            "TMPDIR",
        ] {
            c.env(k, home.path());
        }
        c.env("NODE_ENV", "test");
        let _ = home.keep();
    }
    c.env("PWD", dir)
        .env("INIT_CWD", dir)
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH")
        .env_remove("STATE_HOME");
    let (code, out, _) = capture_child(
        c.current_dir(dir),
        "",
        120,
        cancel,
        store.is_some(),
        |pid| {
            if let Some((db, key)) = store {
                let mut record = db.get(key)?;
                record["worker"] = json!(pid);
                db.put(key, &record)?;
                #[cfg(debug_assertions)]
                if env::var("TEST_CUT").as_deref() == Ok("test") {
                    std::process::exit(79)
                }
            }
            Ok(())
        },
    )?;
    let re = regex::Regex::new(if rust {
        r"(?m)^test result: \w+\. (\d+) passed"
    } else {
        r"(?m)^# pass (\d+)"
    })?;
    let pass: u64 = re
        .captures_iter(&out)
        .filter_map(|m| m[1].parse::<u32>().ok())
        .map(u64::from)
        .sum();
    let fail: u64 = regex::Regex::new(if rust {
        r"(?m)^test result: \w+\. \d+ passed; (\d+) failed"
    } else {
        r"(?m)^# fail (\d+)"
    })?
    .captures_iter(&out)
    .filter_map(|m| m[1].parse::<u32>().ok())
    .map(u64::from)
    .sum();
    Ok(json!({"code":code,"fail":fail,"pass":pass,"ok":code==0&&pass>0}))
}
fn sandbox() -> Result<tempfile::TempDir> {
    let temp = tempfile::tempdir()?;
    ensure!(
        !normal(temp.path())?.starts_with(normal(Path::new("."))?),
        "Temporary directory inside repository"
    );
    let mut total = 0;
    for f in files()? {
        let Ok(p) = safe(&f) else { continue };
        if !p.is_file() {
            continue;
        }
        total += p.metadata()?.len();
        ensure!(total < 100_000_000, "Repo quá lớn");
        let dest = temp.path().join(&p);
        fs::create_dir_all(dest.parent().unwrap())?;
        fs::copy(p, dest)?;
    }
    Ok(temp)
}
fn infer(t: &mut V, cancel: &impl Fn() -> bool) -> Result<Vec<V>> {
    let tmp = sandbox()?;
    ensure!(
        test(&tmp, t, cancel)?["code"] != 0,
        "Test ban đầu không lỗi"
    );
    let mut tries = 0;
    for f in files()? {
        if !local::permitted(t, &f)
            || f.contains("test")
            || ![".mjs", ".js", ".cjs", ".rs"]
                .iter()
                .any(|e| f.ends_with(e))
        {
            continue;
        }
        let src = read(&f)?;
        for (from, to) in [
            ("||", "??"),
            ("||1", "??0"),
            ("||0", "??1"),
            (" > ", " >= "),
            (" < ", " <= "),
            (" >= ", " > "),
            (" <= ", " < "),
            (" - ", " + "),
            (" + ", " - "),
            (" + ", " * "),
            (" * ", " + "),
            (" / ", " * "),
            ("===", "!=="),
            ("-", "+"),
            ("+", "-"),
            ("false", "true"),
            ("true", "false"),
        ] {
            for (i, _) in src.match_indices(from) {
                tries += 1;
                ensure!(tries <= 40 && !cancel(), "Đã dừng tìm lời giải");
                let mut next = src.clone();
                next.replace_range(i..i + from.len(), to);
                let tmp = sandbox()?;
                let dir = tmp.path();
                fs::write(dir.join(&f), &next)?;
                let evidence = test(&tmp, t, cancel)?;
                if evidence["ok"] != true && t["previous"].is_null() {
                    t["previous"] = evidence.clone();
                    let mut history = list(&t["history"]);
                    history.insert(
                        history.len().saturating_sub(1),
                        json!({"state":"failed","result":evidence,"host":t["owner"]}),
                    );
                    t["history"] = json!(history);
                }
                if evidence["ok"] == true {
                    return Ok(vec![change(&f, &next)?]);
                }
                drop(tmp);
            }
        }
    }
    bail!("Không tìm thấy bản sửa vượt qua kiểm thử")
}
fn consult(
    db: &Store,
    key: &str,
    t: &mut V,
    a: &Args,
    cancel: &impl Fn() -> bool,
) -> Result<Vec<V>> {
    consult_with(db, key, t, a, cancel, |h, m, p, c| ai(h, m, p, c))
}
fn consult_with(
    db: &Store,
    key: &str,
    t: &mut V,
    a: &Args,
    cancel: &impl Fn() -> bool,
    call: impl Fn(&str, &str, &str, &dyn Fn() -> bool) -> Result<V>,
) -> Result<Vec<V>> {
    let pin = s(&t["effective"]["implementer"]).to_owned();
    let (host, model) = pin.split_once('/').unwrap_or((&pin, ""));
    let sources = proposal::sources(t)?;
    let prompt = proposal::prompt(t, &sources, a.has("--include-source"))?;
    let adapter = s(&t["adapter"]).to_owned();
    let answer = {
        ensure!(
            matches!(adapter.as_str(), "cli" | "real" | "native")
                && split(a.opt("--allow-host")).contains(&host),
            "Chưa cấp quyền gọi CLI. Thêm --allow-host {host}"
        );
        ensure!(
            a.has("--include-source"),
            "Missing --include-source. This flag sends code excerpts to the provider."
        );
        t["unresolved"] = json!({"host":host,"digest":hash(&prompt)});
        db.put(key, t)?;
        let v = match call(host, model, &prompt, cancel) {
            Ok(v) => v,
            Err(e) => {
                if let Some(state) = definitive_error(&e, host) {
                    t["reason"] =
                        json!({"state":state,"source":"provider","host":host,"role":"implementer"});
                    t["unresolved"] = V::Null;
                    db.put(key, t)?;
                }
                return Err(e);
            }
        };
        t["tokens"] = v["tokens"].clone();
        let mut calls = list(&t["editUsage"]);
        calls.push(json!({"host":host,"tokens":v["tokens"]}));
        t["editUsage"] = json!(calls);
        t["session"] = v["session"].clone();
        t["unresolved"] = V::Null;
        parse_json(s(&v["answer"]))?
    };
    proposal::apply(&answer, &sources)?
        .into_iter()
        .map(|(f, next)| {
            let mut item = change(&f, &next)?;
            item["focus"] = json!(sources[&f]
                .bytes()
                .zip(next.bytes())
                .take_while(|(a, b)| a == b)
                .count());
            Ok(item)
        })
        .collect()
}
pub fn execute(
    db: &Store,
    key: &str,
    t: &mut V,
    a: &Args,
    recheck: bool,
    cancel: &dyn Fn() -> bool,
) -> Result<&'static str> {
    let start = snapshot()?;
    let mut plan = list(&t["plan"]);
    let generated =
        matches!(s(&t["adapter"]), "real" | "native" | "cli") && s(&t["from"]).is_empty();
    if generated && t["trial"]["ok"] == false && !plan.is_empty() && !recheck {
        t["rejected"] = proposal::signature(&plan);
        let previous: Vec<_> = plan
            .iter()
            .take(8)
            .map(|item| {
                let snippet = if a.has("--include-source") {
                    proposal::excerpt(
                        s(&item["next"]),
                        s(&t["goal"]),
                        item["focus"].as_u64().map(|v| v as usize),
                        900,
                    )
                } else {
                    V::Null
                };
                json!({"file":item["file"],"failedVersion":snippet})
            })
            .collect();
        t["trialProblem"] = json!({"tests":t["trial"],"changed":previous});
        plan.clear();
        t["plan"] = V::Null;
        db.put(key, t)?;
    }
    if generated && t["trialProblem"].is_object() && plan.is_empty() && a.has("--scope") {
        ensure!(!a.opt("--scope").is_empty(), "Missing scope");
        t["target"] = json!("");
        t["scope"] = json!(a.opt("--scope"));
    }
    if a.has("--preview") {
        t["preview"] = json!(true);
    }
    if plan.is_empty() {
        if matches!(s(&t["engine"]), "ollama" | "llama") {
            plan = local::propose(t, &cancel)?
        } else if !s(&t["adapter"]).is_empty() && t["adapter"] != "mock" && s(&t["from"]).is_empty()
        {
            plan = consult(db, key, t, a, &cancel)?;
        } else if t["kind"] == "code" || s(&t["from"]).is_empty() {
            plan = examples(t)?;
            if plan.is_empty() {
                plan = missing::modules(t)?
            }
            if plan.is_empty() {
                if t["engine"] == "search" {
                    plan = infer(t, &cancel)?
                } else {
                    bail!(
                        "No matching example or module for this goal. Pass --adapter cli --allow-host <host> (with --include-source) to use an AI host, or --engine search to run mutation search."
                    );
                }
            }
        } else {
            ensure!(!s(&t["test"]).is_empty(), "Thiếu --test");
            for item in std::iter::once(t.clone()).chain(list(&t["extra"])) {
                let f = s(&item["target"]);
                let src = read(f)?;
                if item["after"] == hash(&src) {
                    continue;
                }
                ensure!(
                    item["before"].is_null() || item["before"] == hash(&src),
                    "Tệp đã thay đổi"
                );
                let from = s(&item["from"]);
                ensure!(
                    !from.is_empty() && src.matches(from).count() == 1 && item["to"].is_string(),
                    "Đoạn cần sửa không duy nhất"
                );
                let next = src.replacen(from, s(&item["to"]), 1);
                ensure!(src != next, "Không có thay đổi");
                plan.push(change(f, &next)?)
            }
        }
        if generated {
            ensure!(
                proposal::signature(&plan) != t["rejected"],
                "AI repeated the failed change. Refine the goal or the source context."
            );
            t["trial"] = V::Null;
            t["testEvidence"] = V::Null;
        }
        t["plan"] = json!(plan);
        db.put(key, t)?;
    }
    ensure!(snapshot()? == start, "Repo đã thay đổi");
    let mut pending = vec![];
    let mut seen = std::collections::HashSet::new();
    for entry in &plan {
        let f = s(&entry["file"]);
        let p = safe(f)?;
        ensure!(
            seen.insert(f.to_lowercase()) && entry["after"] == hash(s(&entry["next"])),
            "Kế hoạch không hợp lệ"
        );
        if recheck {
            continue;
        }
        let old = if p.try_exists()? {
            Some(read(f)?)
        } else {
            None
        };
        let current = json!(old.as_ref().map(hash));
        if t["kind"] != "code"
            && t["evidence"].is_object()
            && !s(&entry["next"]).is_empty()
            && old
                .as_ref()
                .is_some_and(|text| text.contains(s(&entry["next"])))
        {
            continue;
        }
        if current == entry["after"] || (!current.is_null() && current == t["accepted"][f]) {
            continue;
        }
        ensure!(
            current == entry["before"] && t["evidence"].is_null(),
            "Xung đột. Tệp đã thay đổi, giữ nguyên"
        );
        pending.push((p, old, s(&entry["next"])))
    }
    if !pending.is_empty() {
        if (t["regression"] == true || t["kind"] == "code")
            && t["baseline"].is_null()
            && pending.iter().all(|(_, old, _)| old.is_some())
        {
            let tmp = sandbox()?;
            let mut base = test(&tmp, t, &cancel)?;
            ensure!(base["code"] != 0, "Chưa tái hiện lỗi");
            base["inputs"] = start["inputs"].clone();
            t["baseline"] = base;
            db.put(key, t)?
        }
        let tmp = sandbox()?;
        for (p, _, body) in &pending {
            let dest = tmp.path().join(p);
            fs::create_dir_all(dest.parent().unwrap())?;
            fs::write(dest, body)?;
        }
        let trial = test(&tmp, t, &cancel)?;
        ensure!(snapshot()? == start, "Inputs changed during trial");
        if trial["ok"] != true {
            t["trial"] = trial.clone();
            t["testEvidence"] = trial;
            if matches!(s(&t["engine"]), "ollama" | "llama")
                && t["trialProblem"].is_null()
                && snapshot()? == start
            {
                t["trialProblem"] = json!({"result":{"fail":1}});
                t["plan"] = V::Null;
                return execute(db, key, t, a, recheck, cancel);
            }
            return Ok("failed");
        }
        t["trial"] = V::Null;
        t["testEvidence"] = trial;
        if a.has("--preview") || t["preview"] == true && !a.has("--apply") {
            t["preview"] = json!(true);
            return Ok("preview");
        }
        review::approve(db, key, t, a, "implementer", &cancel)?;
        #[cfg(debug_assertions)]
        if env::var("TEST_CUT").as_deref() == Ok("proposal") {
            std::process::exit(81)
        }
        if pending.len() > 1 {
            review::approve(db, key, t, a, "designer", &cancel)?;
            if !s(&t["adapter"]).is_empty() && start["head"].is_string() {
                let mut checked = vec![];
                for (p, old, body) in &pending {
                    if let Some(source) = old {
                        checked.push(verify_isolated(p, source, body)?);
                    }
                }
                t["worktrees"] = json!(checked);
                db.put(key, t)?;
            }
        }
        ensure!(snapshot()? == start, "Đầu vào đã đổi");
        for (p, old, body) in pending {
            ensure!(!cancel(), "Đã hủy");
            atomic(&p, body, old.as_deref())?;
            #[cfg(debug_assertions)]
            if env::var("TEST_CUT").as_deref() == Ok("write") {
                std::process::exit(77)
            }
        }
    }
    t["step"] = json!("test");
    db.put(key, t)?;
    #[cfg(debug_assertions)]
    if matches!(env::var("TEST_CUT").as_deref(), Ok("spawn")) {
        std::process::exit(79)
    }
    let snap = snapshot()?;
    let verified_copy = sandbox()?;
    let mut evidence = test_worker(&verified_copy, t, &cancel, Some((db, key)))?;
    ensure!(
        !cancel() && snap == snapshot()?,
        "Đầu vào đã đổi khi chạy test"
    );
    evidence["inputs"] = snap["inputs"].clone();
    t["testEvidence"] = evidence.clone();
    if evidence["ok"] != true {
        return Ok("failed");
    }
    db.put(key, t)?;
    review::approve(db, key, t, a, "reviewer", &cancel)?;
    if recheck {
        let mut accepted = json!({});
        for p in &plan {
            let f = s(&p["file"]);
            accepted[f] = json!(hash(read(f)?));
        }
        t["accepted"] = accepted;
    }
    t["step"] = json!("done");
    t["evidence"] = evidence;
    Ok("verified")
}

// Materialize only the target in a fresh Git worktree. Never check out repo links.
fn verify_isolated(path: &Path, old: &str, body: &str) -> Result<V> {
    let temp = tempfile::tempdir()?;
    let checkout = temp.path().join("tree");
    let dir = checkout.to_str().context("Invalid worktree path")?;
    git(&["worktree", "add", "--detach", "--no-checkout", dir, "HEAD"])?;
    let result = (|| -> Result<()> {
        let target = checkout.join(path);
        let name = path.to_string_lossy().replace('\\', "/");
        let base = process("git")
            .current_dir(&checkout)
            .args(["show", &format!("HEAD:{name}")])
            .output()?;
        ensure!(
            base.status.success()
                && String::from_utf8(base.stdout)?.replace("\r\n", "\n")
                    == old.replace("\r\n", "\n"),
            "Worktree không khớp"
        );
        atomic(&target, old, None)?;
        atomic(&target, body, Some(old))?;
        ensure!(
            hash(fs::read(target)?) == hash(body),
            "Sai nội dung worktree"
        );
        Ok(())
    })();
    git(&["worktree", "remove", "--force", dir])?;
    result?;
    Ok(json!({"target":path,"verified":true,"after":hash(body)}))
}

#[cfg(test)]
#[test]
fn consult_definitive_vs_unknown_errors() {
    let _guard = TEST_CWD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let db = Store {
        db: rusqlite::Connection::open(tmp.path().join("state.db")).unwrap(),
        root: tmp.path().to_path_buf(),
        dir: tmp.path().to_path_buf(),
        project: "test".into(),
    };
    db.db
        .execute_batch("CREATE TABLE IF NOT EXISTS records(k TEXT PRIMARY KEY,v TEXT)")
        .unwrap();
    let f = "sample.js";
    fs::write(tmp.path().join(f), "const x = 1;").unwrap();
    let prev = env::current_dir().unwrap();
    env::set_current_dir(tmp.path()).unwrap();
    let args = Args(vec![
        "--allow-host".into(),
        "agy".into(),
        "--include-source".into(),
    ]);
    for (err_msg, cleared, expected_state) in [
        ("agy quota", true, Some("quota")),
        ("agy auth", true, Some("auth")),
        ("agy unverified", false, None),
    ] {
        let mut t = json!({
            "goal": "update x",
            "target": f,
            "scope": f,
            "adapter": "cli",
            "effective": {"implementer": "agy"},
        });
        let res = consult_with(&db, "task:t", &mut t, &args, &|| false, |_, _, _, _| {
            bail!("{err_msg}")
        });
        assert!(res.is_err());
        let saved = db.get("task:t").unwrap();
        assert_eq!(saved["unresolved"].is_null(), cleared, "{err_msg}");
        if let Some(st) = expected_state {
            assert_eq!(saved["reason"]["state"], st);
            assert_eq!(saved["reason"]["source"], "provider");
            assert_eq!(saved["reason"]["host"], "agy");
            assert_eq!(saved["reason"]["role"], "implementer");
        }
    }
    env::set_current_dir(prev).unwrap();
}
