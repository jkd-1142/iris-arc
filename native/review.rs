use super::*;
pub fn approve(
    db: &Store,
    key: &str,
    t: &mut V,
    a: &Args,
    role: &str,
    cancel: &impl Fn() -> bool,
) -> Result<()> {
    approve_with(db, key, t, a, role, cancel, |h, m, p, c| ai(h, m, p, c))
}
fn approve_with(
    db: &Store,
    key: &str,
    t: &mut V,
    a: &Args,
    role: &str,
    cancel: &impl Fn() -> bool,
    call: impl Fn(&str, &str, &str, &dyn Fn() -> bool) -> Result<V>,
) -> Result<()> {
    if s(&t["adapter"]).is_empty()
        || !t["engine"].is_null() && matches!(s(&t["engine"]), "ollama" | "llama")
    {
        return Ok(());
    }
    let native = t["adapter"] != "mock";
    t["reason"] = json!({"role":role});
    let pin = s(&t["effective"][role]).to_owned();
    let (host, model) = pin.split_once('/').unwrap_or((&pin, ""));
    let snap = snapshot()?;
    let entries = list(&t["plan"]);
    let budget = 44000 / entries.len().max(1);
    let changes = entries
        .iter()
        .map(|p| {
            let source = if a.has("--include-source") {
                proposal::excerpt(
                    s(&p["next"]),
                    s(&t["goal"]),
                    p["focus"].as_u64().map(|v| v as usize),
                    budget,
                )
            } else {
                V::Null
            };
            json!({"file":p["file"],"before":p["before"],"after":p["after"],"next":source})
        })
        .collect::<Vec<_>>();
    let mut prompt = json!({"protocol":"review-v1","role":role,"goal":t["goal"],"test":t["test"],"edits":changes,"inputs":snap["inputs"],"evidence":t["testEvidence"],"rules":worker_rules(),"instructions":"Read only. For implementer or designer, assess the proposed next source before it is applied. The current file is expected to fail. For reviewer check applied files and evidence. Output ONLY one JSON object containing approved (boolean) and digest (copy exactly). No prose, explanation or Markdown."});
    if host == "agy" && a.has("--include-source") {
        prompt["instructions"]=json!("Do not call tools. Review supplied next source and goal only. For reviewer also require passing test evidence. Output one JSON object with approved boolean and exact digest only.");
    }
    let digest = hash(format!("{pin}{}{prompt}", t["id"]));
    let id = format!(
        "consult-{:03}-{digest}",
        match role {
            "implementer" => 1,
            "designer" => 2,
            _ => 3,
        }
    );
    if t["jobs"][&id]["approved"] == true {
        return Ok(());
    }
    if native {
        ensure!(
            split(a.opt("--allow-host")).contains(&host),
            "Chưa cấp quyền cho {host}. Thêm --allow-host {host}"
        );
        ensure!(
            a.has("--include-source") || !matches!(role, "implementer" | "designer"),
            "Missing --include-source. This flag sends code excerpts to the provider."
        );
    }
    if native && a.has("--max-reviews") {
        let limit = a.opt("--max-reviews").parse::<usize>()?;
        let used = t["jobs"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .filter(|j| j["generation"] == t["generation"] && j["host"] == host)
            .count();
        if used >= limit {
            t["reason"] = json!({"state":"quota","source":"local","role":role,"host":host});
            bail!("Review budget exhausted")
        }
    }
    prompt["digest"] = json!(digest);
    if native {
        let serialized = prompt.to_string();
        ensure!(
            serialized.len() < 64000 && !secret(&serialized),
            "Review too large or sensitive"
        );
    }
    let mut job =
        json!({"host":host,"role":role,"model":model,"state":"running","id":id,"digest":digest});
    job["generation"] = t["generation"].clone();
    t["jobs"][&id] = job.clone();
    t["unresolved"] = job.clone();
    db.put(key, t)?;
    #[cfg(debug_assertions)]
    if env::var("TEST_CUT").as_deref() == Ok("adapter") {
        std::process::exit(78)
    }
    let approved = if native {
        let answer = match call(host, model, &prompt.to_string(), cancel) {
            Ok(v) => v,
            Err(e) => {
                if let Some(state) = definitive_error(&e, host) {
                    t["reason"] =
                        json!({"state":state,"source":"provider","host":host,"role":role});
                    job["state"] = json!(state);
                    t["jobs"][&id] = job;
                    t["unresolved"] = V::Null;
                    db.put(key, t)?;
                }
                return Err(e);
            }
        };
        job["session"] = answer["session"].clone();
        job["tokens"] = answer["tokens"].clone();
        let v = parse_json(s(&answer["answer"]))?;
        v["approved"] == true && v["digest"] == digest
    } else {
        job["session"] = json!(uid());
        true
    };
    job["approved"] = json!(approved);
    job["state"] = json!("done");
    t["jobs"][&id] = job;
    t["unresolved"] = V::Null;
    t["reason"] = V::Null;
    if role == "implementer" && s(&t["from"]).is_empty() {
        t["proposal"] = json!(id);
    }
    if role == "reviewer" {
        t["review"] = json!(id)
    }
    db.put(key, t)?;
    ensure!(
        approved && snap == snapshot()?,
        "Bản sửa chưa được duyệt hoặc đầu vào thay đổi"
    );
    Ok(())
}

#[cfg(test)]
#[test]
fn approve_definitive_vs_unknown_errors() {
    let _guard = TEST_CWD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let status = process("git")
        .args(["init", "-q"])
        .current_dir(tmp.path())
        .status()
        .unwrap();
    assert!(status.success());
    let db = Store {
        db: rusqlite::Connection::open(tmp.path().join("state.db")).unwrap(),
        root: tmp.path().to_path_buf(),
        dir: tmp.path().to_path_buf(),
        project: "test".into(),
    };
    db.db
        .execute_batch("CREATE TABLE IF NOT EXISTS records(k TEXT PRIMARY KEY,v TEXT)")
        .unwrap();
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
            "id": "r1",
            "goal": "check",
            "test": "t.test.js",
            "adapter": "cli",
            "generation": 1,
            "plan": [{"file":"a.js","before":"b","after":"a","next":"const x = 2;"}],
            "effective": {"implementer": "agy"},
        });
        let res = approve_with(
            &db,
            "task:r1",
            &mut t,
            &args,
            "implementer",
            &|| false,
            |_, _, _, _| bail!("{err_msg}"),
        );
        assert!(res.is_err());
        let saved = db.get("task:r1").unwrap();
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
