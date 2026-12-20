use super::*;
pub fn approve(
    db: &Store,
    key: &str,
    t: &mut V,
    a: &Args,
    role: &str,
    cancel: &impl Fn() -> bool,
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
    let changes=list(&t["plan"]).iter().map(|p|json!({"file":p["file"],"before":p["before"],"after":p["after"],"next":if a.has("--include-source"){p["next"].clone()}else{V::Null}})).collect::<Vec<_>>();
    let mut prompt = json!({"protocol":"review-v1","role":role,"goal":t["goal"],"test":t["test"],"edits":changes,"inputs":snap["inputs"],"evidence":t["testEvidence"],"rules":POLICY,"instructions":"Read only. For implementer or designer, assess the proposed next source before it is applied. The current file is expected to fail. For reviewer check applied files and evidence. Output ONLY one JSON object containing approved (boolean) and digest (copy exactly). No prose, explanation or Markdown."});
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
            "Chưa cấp quyền cho {host}"
        );
    }
    prompt["digest"] = json!(digest);
    let mut job =
        json!({"host":host,"role":role,"model":model,"state":"running","id":id,"digest":digest});
    t["jobs"][&id] = job.clone();
    t["unresolved"] = job.clone();
    db.put(key, t)?;
    #[cfg(debug_assertions)]
    if env::var("TEST_CUT").as_deref() == Ok("adapter") {
        std::process::exit(78)
    }
    let approved = if native {
        let answer = ai(host, model, &prompt.to_string(), cancel)?;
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
