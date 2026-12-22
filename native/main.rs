use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value as V};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};
mod common;
use common::*;
mod delegate;
mod integration;
use integration::*;
mod local;
mod meta;
mod missing;
mod proposal;
mod review;
mod setup;
mod work;
fn main() {
    // The calling terminal must not wait for inherited pipes held by a test worker.
    #[cfg(windows)]
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetStdHandle(which: u32) -> isize;
            fn SetHandleInformation(handle: isize, mask: u32, flags: u32) -> i32;
        }
        for kind in [-10i32, -11, -12] {
            let handle = GetStdHandle(kind as u32);
            if handle != 0 && handle != -1 {
                SetHandleInformation(handle, 1, 0);
            }
        }
    }
    match run(Args(env::args().skip(1).collect())) {
        Ok(v) => {
            if !v.is_null() {
                println!("{v}")
            }
        }
        Err(e) => {
            println!("{}", json!({"state":"blocked","error":e.to_string()}));
            std::process::exit(1)
        }
    }
}
fn run(mut a: Args) -> Result<V> {
    let mut cmd = a.at(0).to_owned();
    if cmd == "via" {
        ensure!(
            a.0.len() == 3 || a.0.len() == 4 && a.at(3) == "--apply",
            "Không chấp nhận tham số bổ sung qua via"
        )
    }
    if !a.opt("--repo").is_empty() {
        env::set_current_dir(a.opt("--repo"))?;
    }
    match cmd.as_str() {
        "--version" | "-V" => {
            println!("iris-arc {}", env!("CARGO_PKG_VERSION"));
            return Ok(V::Null);
        }
        "" | "--help" | "help" => {
            println!("iris-arc doctor | connect [--manual] [--agent claude|codex|agy] | hooks | hosts | roles | skills | memory\niris-arc run --file FILE --from TEXT --to TEXT --test FILE\niris-arc code GOAL [--scope a.js,b.js] [--test FILE] [--preview] [--background]\niris-arc resume --id ID [--retry-cancelled] [--retry-unresolved]\niris-arc hook claude --diagnose\niris-arc status [--id ID] [--full]\niris-arc skills list | skills inspect NAME\niris-arc resume | report | wait | cancel | recheck [--id ID]\niris-arc via HOST \"làm tiếp\"\niris-arc setup [--yes] [--allow a,b] [--lead H|open] [--implementer H] [--reviewer H|none] [--access H=workspace|full] [--skills a,b] [--lang en|vi] [--show] [--remove]\niris-arc delegate \"TASK\" | --prompt-file F | --stdin [--to H] [--mode implement|review|research] [--background] [--no-review] [--timeout MINUTES] [--rounds N] [--continue ID]\niris-arc jobs | job ID | wait --id ID | cancel --id ID");
            return Ok(V::Null);
        }
        "state-dir" => return Ok(json!(Store::location()?.2)),
        "doctor" => return Ok(doctor()),
        "setup" => return setup::run(&a),
        "delegate" => {
            // Read the task before Store::open moves to the repository root.
            let request = delegate::request(&a)?;
            return delegate::run(&Store::open()?, &a, request);
        }
        "jobs" => return delegate::list_jobs(&Store::open()?),
        "job" => return delegate::get_job(&Store::open()?, a.val("--id", a.at(1))),
        "__job" => return delegate::run_queued(&Store::open()?, a.at(1)),
        "hook" => return hook(&a),
        "codex" => return standalone(&a),
        "via" | "listen" => {
            let h = a.val("--host", a.at(1)).to_owned();
            ensure!(HOSTS.contains(&h.as_str()), "Host không hợp lệ");
            if a.has("--check") {
                return Ok(doctor());
            }
            let mut p = a.at(2).to_string();
            if cmd == "listen" {
                p.clear();
                std::io::stdin().read_line(&mut p)?;
            }
            ensure!(phrase(&p), "Cần lệnh tiếp tục");
            a.0.extend(["--host".into(), h]);
            cmd = "resume".into()
        }
        x if phrase(x) => cmd = "resume".into(),
        _ => {}
    }
    let db = Store::open()?;
    if matches!(cmd.as_str(), "wait" | "cancel") && delegate::is_job(&db, a.opt("--id")) {
        return if cmd == "cancel" {
            delegate::cancel_job(&db, a.opt("--id"))
        } else {
            let timeout = a.val("--timeout", "120000").parse()?;
            delegate::wait_job(&db, a.opt("--id"), timeout)
        };
    }
    if cmd == "mock-submit" {
        let _lock = db.lock()?;
        let id = a.opt("--id");
        ensure!(!id.is_empty(), "Thiếu ID");
        let key = format!("mock-submit:{id}");
        let mut v = db.get(&key)?;
        if v.is_null() {
            v = json!({"external":uid(),"state":"unverified"});
            db.put(&key, &v)?;
            #[cfg(debug_assertions)]
            if env::var("TEST_CUT").as_deref() == Ok("submit") {
                std::process::exit(80)
            }
        } else if v["state"] == "unverified" && a.has("--no-lookup") {
            return Ok(json!({"state":"unverified"}));
        }
        v["state"] = json!("verified");
        db.put(&key, &v)?;
        return Ok(v);
    }
    let active_host = active_agent(&a)?;
    let host = if active_host.is_empty() {
        "local"
    } else {
        active_host.as_str()
    };
    match cmd.as_str() {
        "connect" | "hosts" | "hooks" => {
            let _lock = db.lock()?;
            let mut result = connect(&db, &a)?;
            if cmd == "connect" {
                if host != "local" && db.get("first_agent")?.is_null() {
                    db.put("first_agent", &json!(host))?;
                }
                result["lead"] = meta::roles(&db, &a, &V::Null, host)?["lead"].clone();
            }
            return Ok(result);
        }
        "memory" | "roles" | "skills" => {
            let _lock = db.lock()?;
            return meta::commands(&db, &a, host);
        }
        "status" | "report" | "result" | "plan" | "cancel" | "wait" | "run" | "code" | "resume"
        | "recheck" => {}
        _ => bail!("Lệnh không hợp lệ"),
    }
    if cmd == "plan" && a.opt("--id").is_empty() {
        return Ok(json!({"roles":meta::roles(&db,&a,&V::Null,host)?,"git":snapshot()?["inputs"]}));
    }
    let new = matches!(cmd.as_str(), "run" | "code");
    let id = a.opt("--id");
    let mut t = if new {
        ensure!(
            matches!(a.opt("--engine"), "" | "search" | "ollama" | "llama"),
            "Engine không hợp lệ"
        );
        ensure!(
            matches!(a.opt("--adapter"), "" | "mock" | "native" | "cli" | "real"),
            "Adapter không hợp lệ"
        );
        let uid = if id.is_empty() { uid() } else { id.into() };
        ensure!(
            uid.len() <= 100
                && uid
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c)),
            "ID không hợp lệ"
        );
        let goal = a.val(
            "--goal",
            if cmd == "code" {
                a.at(1)
            } else {
                "Sửa và kiểm thử"
            },
        );
        ensure!(
            !goal.is_empty() && !secret(goal),
            "Yêu cầu trống hoặc chứa bí mật"
        );
        json!({"id":uid,"kind":if cmd=="run"&&a.opt("--from").is_empty()&&a.opt("--adapter").is_empty(){"code"}else{&cmd},"goal":goal,"state":"pending","step":"edit","root":db.root,"project":db.project,"target":a.opt("--file"),"test":a.opt("--test"),"from":a.opt("--from"),"to":a.opt("--to"),"extra":serde_json::from_str::<V>(a.val("--extra","[]"))?,"roles":a.json("--roles")?,"adapter":a.opt("--adapter"),"failed":a.opt("--failed"),"risk":a.opt("--risk"),"prices":a.json("--prices")?,"routing":a.has("--route"),"scope":a.val("--scope",a.opt("--file")),"engine":a.opt("--engine"),"model":a.opt("--model"),"port":a.val("--port",if a.opt("--engine")=="ollama"{"11434"}else{"8080"}),"regression":a.has("--regression"),"history":[],"initial":snapshot()?})
    } else {
        let mut ts = db.tasks()?;
        for t in &mut ts {
            legacy(t)
        }
        ts.retain(|t| id.is_empty() || t["id"] == id);
        if ts.iter().any(|t| t["state"] == "verified") {
            let snap = snapshot()?;
            for v in &mut ts {
                if v["state"] == "verified"
                    && (v["evidence"]["inputs"] != snap["inputs"]
                        || v["initial"]["head"] != snap["head"]
                        || v["initial"]["branch"] != snap["branch"])
                {
                    v["state"] = json!("stale")
                }
            }
        }
        if cmd == "status" && id.is_empty() {
            return Ok(json!(ts
                .iter()
                .map(|task| if a.has("--full") {
                    summary(task)
                } else {
                    brief(task)
                })
                .collect::<Vec<_>>()));
        }
        if id.is_empty() && cmd == "resume" {
            ts.retain(|v| v["state"] != "verified" && v["state"] != "cancelled")
        }
        if ts.is_empty() {
            return Ok(
                json!({"state":"idle","ask":"Chưa có nhiệm vụ. Đọc CHECKPOINT.md nếu có, hoặc mô tả mục tiêu"}),
            );
        }
        if ts.len() > 1 {
            return Ok(
                json!({"state":"awaiting-choice","choices":ts.iter().map(brief).collect::<Vec<_>>()}),
            );
        }
        ts.pop().unwrap()
    };
    let key = format!("task:{}", s(&t["id"]));
    let cancel = format!("cancel:{key}");
    match cmd.as_str() {
        "status" => {
            return Ok(if a.has("--full") {
                summary(&t)
            } else {
                brief(&t)
            })
        }
        "result" => return Ok(json!([summary(&t)])),
        "plan" => return Ok(json!({"plan":t["plan"],"state":t["state"]})),
        "report" => return Ok(json!([report(&t)])),
        "cancel" => {
            db.put(&cancel, &json!(true))?;
            if active(n(&t["pid"])) {
                return Ok(json!({"state":"requested","id":t["id"]}));
            }
            if !active(n(&t["pid"])) {
                let _l = db.lock()?;
                t = db.get(&key)?;
                if t["state"] != "verified" {
                    t["state"] = json!("cancelled");
                    db.put(&key, &t)?
                }
            }
            return Ok(summary(&t));
        }
        "wait" => {
            let start = now();
            let timeout = a.val("--timeout", "120000").parse::<u64>()?;
            while active(n(&t["pid"])) {
                if now().saturating_sub(start) >= timeout {
                    return Ok(json!({"state":"wait-timeout","id":t["id"]}));
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
                t = db.get(&key)?
            }
            return Ok(summary(&t));
        }
        _ => {}
    }
    if active(n(&t["pid"])) {
        return Ok(json!({"watch":t["id"],"state":"running"}));
    }
    if active(n(&t["worker"])) {
        let finish = std::time::Instant::now();
        while active(n(&t["worker"])) && finish.elapsed() < std::time::Duration::from_millis(1500) {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    if active(n(&t["worker"])) {
        return Ok(json!({"state":"running","watch":t["worker"]}));
    }
    t["worker"] = V::Null;
    if cmd == "resume" && a.has("--retry-unresolved") {
        ensure!(!id.is_empty(), "--retry-unresolved cần --id ID");
    }
    let retry_unresolved = t["unresolved"].is_object()
        && a.at(0) == "resume"
        && !id.is_empty()
        && a.has("--retry-unresolved");
    if t["unresolved"].is_object() && !retry_unresolved {
        t["state"] = json!("blocked");
        let tid = s(&t["id"]);
        t["error"] = json!(format!(
            "Chưa rõ kết quả CLI. Xem iris-arc report --id {tid} và kiểm tra phiên AI cũ trước khi gửi lại với iris-arc resume --id {tid} --retry-unresolved."
        ));
        return Ok(summary(&t));
    }
    let reopen = t["state"] == "cancelled"
        && a.at(0) == "resume"
        && !id.is_empty()
        && a.has("--retry-cancelled");
    ensure!(t["state"]!="cancelled"||reopen,"Nhiệm vụ đã hủy. Xem iris-arc plan --id {id}, sau đó chạy iris-arc resume --id {id} --retry-cancelled nếu muốn tiếp tục.");
    if t["state"] == "verified" && cmd != "recheck" {
        return Ok(summary(&t));
    }
    if a.has("--background") {
        let mut child = process(env::current_exe()?);
        child.args(a.0.iter().filter(|x| *x != "--background"));
        if id.is_empty() {
            child.arg("--id").arg(s(&t["id"]));
        }
        use std::process::Stdio;
        let mut c = child
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        for _ in 0..200 {
            let v = db.get(&key)?;
            if n(&v["pid"]) == c.id() as u64 || c.try_wait()?.is_some() {
                ensure!(
                    !v.is_null() && n(&v["generation"]) > n(&t["generation"]),
                    "Worker không khởi động"
                );
                return Ok(summary(&v));
            }
            std::thread::sleep(std::time::Duration::from_millis(50))
        }
        bail!("Chưa xác nhận worker")
    }
    let _l = db.lock()?;
    let old = db.get(&key)?;
    ensure!(
        if new {
            old.is_null()
        } else {
            old["generation"] == t["generation"] && (old["state"] != "cancelled" || reopen)
        },
        "ID trùng hoặc trạng thái đã thay đổi"
    );
    if cmd == "recheck" {
        ensure!(
            t["kind"] == "code" && t["evidence"].is_object(),
            "Chưa có bằng chứng"
        )
    }
    t["notes"] = if db.get("disabled")? == true {
        json!([])
    } else {
        json!(list(&db.get("notes")?)
            .into_iter()
            .filter(|v| v["target"] == t["target"] && !s(&t["target"]).is_empty())
            .collect::<Vec<_>>())
    };
    let mut roles = meta::roles(&db, &a, &t, host)?;
    if roles["lead"] == "local" {
        let candidate = installed_agent();
        roles = meta::roles(&db, &a, &t, &candidate)?;
    }
    let selected = s(&roles["lead"])
        .split('/')
        .next()
        .unwrap_or("local")
        .to_owned();
    if db.get("first_agent")?.is_null()
        && HOSTS.contains(&selected.as_str())
        && t["roles"]["lead"].is_null()
        && a.json("--override")?["lead"].is_null()
    {
        db.put("first_agent", &json!(selected))?;
    }
    let host = if host == "local" {
        selected.as_str()
    } else {
        host
    };
    if cmd == "resume" && a.has("--host") {
        let overrides = a.json("--override")?;
        if !meta::pinned(&db, &a, &t, "implementer")? {
            roles["implementer"] = json!(host);
        }
        if matches!(s(&t["reason"]["state"]), "quota" | "auth") {
            let failed_host = s(&t["reason"]["host"]).to_owned();
            if HOSTS.contains(&failed_host.as_str()) && failed_host != host {
                for r in ROLES {
                    if r == "lead" || !overrides[r].is_null() {
                        continue;
                    }
                    if s(&roles[r]).split('/').next() == Some(failed_host.as_str()) {
                        roles[r] = json!(host);
                        if !t["roles"].is_object() {
                            t["roles"] = json!({});
                        }
                        t["roles"][r] = json!(host);
                    }
                }
            }
        }
    }
    t["effective"] = roles;
    if let Some(v) = meta::choose(&db, &mut t, &a)? {
        db.put(&key, &t)?;
        return Ok(v);
    }
    if retry_unresolved {
        let previous = t["unresolved"].take();
        if let Some(jobs) = t["jobs"].as_object_mut() {
            for job in jobs.values_mut() {
                if job["approved"].is_null()
                    && matches!(s(&job["state"]), "unverified" | "running" | "submitted")
                {
                    job["state"] = json!("abandoned");
                }
            }
        }
        t["history"]
            .as_array_mut()
            .context("Thiếu lịch sử")?
            .push(json!({"at":now(),"host":host,"event":"retry-unresolved","previous":previous}));
    }
    t["owner"] = json!(host);
    t["generation"] = json!(n(&t["generation"]) + 1);
    t["pid"] = json!(std::process::id());
    if cmd == "resume"
        && t["state"] == "failed"
        && t["trial"]["ok"] == false
        && !t["preview"].is_boolean()
    {
        t["preview"] = json!(true);
    }
    t["state"] = json!("running");
    t["error"] = V::Null;
    t["history"]
        .as_array_mut()
        .context("Thiếu lịch sử")?
        .push(json!({"at":now(),"host":host,"state":"running"}));
    db.put(&cancel, &json!(false))?;
    db.put(&key, &t)?;
    let cancelled = || db.get(&cancel).map_or(true, |x| x == true);
    match work::execute(&db, &key, &mut t, &a, cmd == "recheck", &cancelled) {
        Ok(state) => t["state"] = json!(state),
        Err(e) => {
            t["state"] = json!(if cancelled() { "cancelled" } else { "blocked" });
            if e.to_string().starts_with("Xung đột") {
                eprintln!("{e}")
            }
            t["error"] = json!(e.to_string())
        }
    }
    t["pid"] = V::Null;
    let ev = json!({"at":now(),"state":t["state"],"host":host,"result":t["evidence"]});
    t["history"]
        .as_array_mut()
        .context("Thiếu lịch sử")?
        .last_mut()
        .context("Missing run")?
        .clone_from(&ev);
    db.put(&key, &t)?;
    if t["state"] == "verified"
        && t["baseline"]["code"] != 0
        && t["baseline"].is_object()
        && db.get("disabled")? != true
    {
        let mut notes = list(&db.get("notes")?);
        notes.retain(|x| x["id"] != t["id"]);
        notes.push(json!({"id":t["id"],"goal":t["goal"],"verified":"red-green","failed":t["failed"],"baseline":t["baseline"],"evidence":t["evidence"]}));
        db.put("notes", &json!(notes))?;
    }
    Ok(summary(&t))
}
fn summary(t: &V) -> V {
    let mut info = json!({"reason":t["reason"],"previous":t["previous"],"proposal":t["proposal"],"builtinSkills":BUILTINS,"history":t["history"],"worker":t["worker"],"id":t["id"],"state":t["state"],"worktrees":t["worktrees"],"step":t["step"],"skills":t["skills"],"questions":t["questions"],"notes":t["notes"],"owner":t["owner"],"review":t["review"],"jobs":t["jobs"],"baseline":t["baseline"],"testEvidence":t["testEvidence"],"effective":t["effective"],"changed":list(&t["plan"]).iter().map(|p|&p["file"]).collect::<Vec<_>>(),"usage":t["usage"],"error":t["error"],"pid":t["pid"],"generation":t["generation"],"unresolved":t["unresolved"]});
    if t["state"] == "verified" {
        info["evidence"] = t["evidence"].clone();
    }
    info
}
fn measured(v: &V) -> Option<u64> {
    v.as_u64().filter(|x| *x <= 9007199254740991)
}
fn tokens(v: &V) -> Option<u64> {
    if let Some(n) = measured(v) {
        return Some(n);
    }
    if let Some(total) = v.get("total_tokens").filter(|x| !x.is_null()) {
        return measured(total);
    }
    let mut sum = measured(&v["input_tokens"])?.checked_add(measured(&v["output_tokens"])?)?;
    for key in ["cache_creation_input_tokens", "cache_read_input_tokens"] {
        if let Some(extra) = v.get(key).filter(|x| !x.is_null()) {
            sum = sum.checked_add(measured(extra)?)?;
        }
    }
    measured(&json!(sum))
}
fn total(values: &[V]) -> V {
    if values.is_empty() {
        return json!("unknown");
    }
    let sum = values
        .iter()
        .try_fold(0u64, |n, v| n.checked_add(tokens(v)?));
    sum.filter(|n| *n <= 9007199254740991)
        .map_or(json!("unknown"), |n| json!(n))
}
fn report(t: &V) -> V {
    let mut groups = std::collections::BTreeMap::<String, Vec<V>>::new();
    for job in t["jobs"].as_object().into_iter().flat_map(|m| m.values()) {
        groups
            .entry(s(&job["host"]).into())
            .or_default()
            .push(job["tokens"].clone());
    }
    for call in list(&t["editUsage"]) {
        groups
            .entry(s(&call["host"]).into())
            .or_default()
            .push(call["tokens"].clone())
    }
    for call in list(&t["usage"]) {
        groups
            .entry(s(&t["engine"]).into())
            .or_default()
            .push(call["tokens"].clone());
    }
    let mut hosts = json!({});
    for (h, calls) in &groups {
        hosts[h] = json!({"calls":calls.len(),"tokens":total(calls)})
    }
    let valid = t["state"] == "verified";
    json!({"id":t["id"],"state":t["state"],"valid":valid,"owner":t["owner"],"step":t["step"],"pass":if valid{t["evidence"]["pass"].clone()}else{V::Null},"task":summary(t),"history":t["history"],"roles":t["effective"],"hosts":hosts,"tokens":total(&groups.into_values().flatten().collect::<Vec<_>>())})
}
#[test]
fn safe_measurement() {
    for v in [
        json!(-1),
        json!(2.5),
        json!("3"),
        json!(9007199254740992u64),
        V::Null,
    ] {
        assert!(measured(&v).is_none())
    }
    for n in [0u64, 9, 9007199254740991] {
        assert_eq!(measured(&json!(n)), Some(n))
    }
}
#[test]
fn token_overflow() {
    assert_eq!(total(&[json!({"input_tokens":3,"output_tokens":4})]), 7);
    for v in [
        json!({"total_tokens":-5}),
        json!({"input_tokens":-1,"output_tokens":4}),
        json!({"input_tokens":1,"output_tokens":9007199254740991u64}),
    ] {
        assert_eq!(total(&[v]), "unknown")
    }
}
#[test]
fn token_cache_and_rules() {
    assert_eq!(
        total(&[json!({
            "input_tokens": 10,
            "output_tokens": 5,
            "cache_creation_input_tokens": 20,
            "cache_read_input_tokens": 30
        })]),
        65
    );
    // Codex cached_input_tokens is already part of input_tokens and must not be added.
    assert_eq!(
        total(&[json!({
            "input_tokens": 10,
            "output_tokens": 5,
            "cached_input_tokens": 6
        })]),
        15
    );
    // total_tokens wins when present.
    assert_eq!(
        total(&[json!({
            "total_tokens": 12,
            "input_tokens": 10,
            "output_tokens": 5,
            "cache_read_input_tokens": 100
        })]),
        12
    );
    // Null cache fields are treated as absent.
    assert_eq!(
        total(&[json!({
            "input_tokens": 3,
            "output_tokens": 4,
            "cache_creation_input_tokens": null,
            "cache_read_input_tokens": null
        })]),
        7
    );
    // Present but invalid fields give unknown.
    for v in [
        json!({"total_tokens": -5, "input_tokens": 3, "output_tokens": 4}),
        json!({"input_tokens": 3, "output_tokens": 4, "cache_creation_input_tokens": -1}),
        json!({"input_tokens": 3, "output_tokens": 4, "cache_read_input_tokens": "9"}),
        json!({"input_tokens": 3, "output_tokens": 4, "cache_read_input_tokens": 2.5}),
        json!({"input_tokens": 0, "output_tokens": 9007199254740991u64, "cache_read_input_tokens": 1}),
    ] {
        assert_eq!(total(&[v.clone()]), "unknown", "expected unknown for {v}");
    }
}
fn legacy(t: &mut V) {
    if t["test"].is_null() && t["tests"].is_array() {
        t["test"] = json!(list(&t["tests"])
            .iter()
            .filter_map(V::as_str)
            .collect::<Vec<_>>()
            .join(","))
    }
    if t["scope"].is_array() {
        t["scope"] = json!(list(&t["scope"])
            .iter()
            .filter_map(V::as_str)
            .collect::<Vec<_>>()
            .join(","))
    }
    if t["port"].is_number() {
        t["port"] = json!(t["port"].to_string())
    }
    if t["history"].is_null() {
        t["history"] = json!([])
    }
    if t["unresolved"].is_null() {
        if let Some(job) = t["jobs"]
            .as_object()
            .into_iter()
            .flat_map(|j| j.values())
            .find(|j| {
                j["approved"].is_null()
                    && matches!(s(&j["state"]), "unverified" | "running" | "submitted")
            })
            .cloned()
        {
            t["unresolved"] = job;
        }
    }
}
#[test]
fn old_sessions() {
    let mut t = json!({"tests":["a.mjs","b.mjs"],"scope":["src/"],"port":11434,"jobs":{"a":{"state":"unverified","id":"first"}}});
    legacy(&mut t);
    assert_eq!(t["test"], "a.mjs,b.mjs");
    assert_eq!(t["unresolved"]["id"], "first");
    assert_eq!(t["port"], "11434");
    let before = t.clone();
    legacy(&mut t);
    assert_eq!(t, before)
}

// Project the local task record onto a small, bounded status message.
fn brief(t: &V) -> V {
    let mut v = json!({"id":t["id"],"state":t["state"],"owner":t["owner"],"step":t["step"],"generation":t["generation"],"lead":t["effective"]["lead"],"builtinSkills":BUILTINS});
    for k in [
        "error",
        "unresolved",
        "pid",
        "watch",
        "ask",
        "reason",
        "warnings",
    ] {
        if !t[k].is_null() {
            v[k] = t[k].clone();
        }
    }
    if t["state"] == "verified" {
        v["pass"] = t["evidence"]["pass"].clone();
    }
    if !t["testEvidence"].is_null() {
        let e = &t["testEvidence"];
        v["tests"] = json!({"pass":e["pass"],"fail":e["fail"],"code":e["code"]});
    }
    if v.to_string().chars().count() > 2000 {
        let mut short = json!({"id":t["id"],"state":t["state"],"truncated":true,"details":"iris-arc status --full --id <id>","unresolved":!t["unresolved"].is_null(),"hasWarnings":!t["warnings"].is_null(),"tests":v["tests"]});
        if let Some(msg) = t["error"].as_str() {
            short["error"] = json!(msg.chars().take(220).collect::<String>());
        }
        return short;
    }
    v
}

#[test]
fn bounded_status_and_usage() {
    let t = json!({"id":"abc","state":"blocked","error":"é".repeat(6000),"unresolved":{"host":"agy"},"editUsage":[{"host":"agy","tokens":{"input_tokens":6,"output_tokens":4}}]});
    let b = brief(&t);
    assert!(b.to_string().chars().count() <= 2000);
    assert_eq!(b["unresolved"], true);
    assert_eq!(summary(&t)["error"], t["error"]);
    assert_eq!(report(&t)["hosts"]["agy"]["tokens"], 10);
    assert_eq!(report(&t)["tokens"], 10);
}
