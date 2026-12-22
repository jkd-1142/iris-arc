use super::*;
pub fn roles(db: &Store, a: &Args, t: &V, host: &str) -> Result<V> {
    let cfg = Path::new(a.val("--config", ".local.json"));
    let mut pins = json!({});
    let config: V = if cfg.exists() || a.has("--config") {
        serde_json::from_str(&fs::read_to_string(cfg)?)?
    } else {
        json!({})
    };
    for src in [
        &config["roles"],
        &db.get("defaults")?,
        &t["roles"],
        &a.json("--override")?,
    ] {
        if src.is_null() {
            continue;
        }
        validate(src)?;
        for (k, v) in src.as_object().unwrap() {
            pins[k] = v.clone();
        }
    }
    let first = db.get("first_agent")?;
    let lead = pins["lead"]
        .as_str()
        .or_else(|| first.as_str())
        .unwrap_or(host)
        .to_string();
    for r in ROLES {
        if pins[r].is_null() {
            let mut dst = lead.as_str();
            if t["routing"] == true || a.has("--route") {
                let prefer = match r {
                    "implementer" => "codex",
                    "designer" => "agy",
                    _ => &lead,
                };
                let eligible = if t["adapter"] == "mock" {
                    HOSTS.to_vec()
                } else {
                    split(a.opt("--allow-host"))
                };
                let history = db.tasks()?;
                if matches!(r, "implementer" | "designer" | "reviewer") {
                    let mut best = f64::MAX;
                    for h in HOSTS {
                        if !eligible.contains(&h) {
                            continue;
                        }
                        let (mut good, mut bad, mut running) = (0., 0., 0.);
                        for old in &history {
                            if let Some(jobs) = old["jobs"].as_object() {
                                for j in jobs.values() {
                                    if j["host"] == h && j["role"] == r {
                                        if j["approved"] == true {
                                            good += 1.
                                        } else if j["state"] == "running" {
                                            running += 1.
                                        } else {
                                            bad += 1.
                                        }
                                    }
                                }
                            }
                        }
                        let reliability = (bad + 1.) / (good + bad + 2.);
                        let price = if eligible.iter().all(|x| t["prices"][*x].is_number()) {
                            t["prices"][h].as_f64().unwrap_or(0.)
                        } else {
                            0.
                        };
                        let score = running * 3.
                            + reliability * if t["risk"] == "high" { 10. } else { 3. }
                            + price * (1. + reliability)
                            - if h == prefer { 0.2 } else { 0. };
                        if score < best {
                            best = score;
                            dst = h
                        }
                    }
                }
            }
            pins[r] = json!(dst);
        }
    }
    Ok(pins)
}
pub fn pinned(db: &Store, a: &Args, t: &V, role: &str) -> Result<bool> {
    let cfg = Path::new(a.val("--config", ".local.json"));
    let config: V = if cfg.exists() || a.has("--config") {
        serde_json::from_str(&fs::read_to_string(cfg)?)?
    } else {
        json!({})
    };
    Ok([
        &config["roles"],
        &db.get("defaults")?,
        &t["roles"],
        &a.json("--override")?,
    ]
    .iter()
    .any(|src| !src[role].is_null()))
}
/// The repository's explicit pin for a role (saved defaults win over .local.json).
pub fn pin(db: &Store, role: &str) -> Result<Option<String>> {
    let cfg = Path::new(".local.json");
    let file: V = if cfg.exists() {
        serde_json::from_str(&fs::read_to_string(cfg)?)?
    } else {
        V::Null
    };
    let mut found = None;
    for src in [&file["roles"], &db.get("defaults")?] {
        if src.is_null() {
            continue;
        }
        validate(src)?;
        if let Some(v) = src[role].as_str() {
            found = Some(v.to_owned());
        }
    }
    Ok(found)
}
fn validate(map: &V) -> Result<()> {
    for (k, v) in map.as_object().context("Sai cấu hình vai trò")? {
        ensure!(
            ROLES.contains(&k.as_str())
                && regex::Regex::new(r"^(claude|codex|agy)(/[a-zA-Z0-9_.-]+)?$")?.is_match(s(v)),
            "Cấu hình sai vai hoặc host/model"
        )
    }
    Ok(())
}
fn say(text: &str) -> Result<V> {
    let mut result = json!({});
    for part in split(&text.to_lowercase()) {
        let pair = if let Some(rest) = part.strip_prefix("đổi ") {
            let (r, h) = rest.split_once(" sang ").context("Chưa rõ vai")?;
            (h.trim_end_matches(" cho việc này"), r)
        } else {
            part.split_once(' ').context("Chưa rõ vai")?
        };
        let role = match pair.1.trim_start_matches("làm ") {
            "điều phối" => "lead",
            "lập kế hoạch" => "planner",
            "thiết kế" | "design" => "designer",
            "thực thi" => "implementer",
            "review" => "reviewer",
            r => r,
        };
        ensure!(result[role].is_null(), "Trùng vai");
        result[role] = json!(pair.0);
    }
    validate(&result)?;
    Ok(result)
}
pub fn commands(db: &Store, a: &Args, host: &str) -> Result<V> {
    let act = a.at(1);
    let name = a.at(2);
    let id = a.opt("--id");
    let key = format!("task:{id}");
    let mut task = db.get(&key)?;
    if !id.is_empty() {
        ensure!(task["root"] == json!(db.root), "Task không tồn tại")
    }
    match a.at(0) {
        "roles" => {
            let mut edit = if act == "say" {
                say(name)?
            } else {
                a.json("--set")?
            };
            validate(&edit)?;
            if act == "say" || a.has("--set") {
                if !id.is_empty() {
                    ensure!(!active(n(&task["pid"])), "Task đang chạy");
                    if task["roles"].is_null() {
                        task["roles"] = json!({})
                    }
                    for (k, v) in edit.as_object().unwrap() {
                        task["roles"][k] = v.clone()
                    }
                    db.put(&key, &task)?;
                } else if a.has("--save") {
                    let old = db.get("defaults")?;
                    if let Some(m) = old.as_object() {
                        for (k, v) in m {
                            if edit[k].is_null() {
                                edit[k] = v.clone()
                            }
                        }
                    }
                    db.put("defaults", &edit)?
                } else {
                    ensure!(act == "say", "Cần --save hoặc --id");
                    task["roles"] = edit
                }
            }
            roles(db, a, &task, host)
        }
        "memory" => {
            let mut notes = list(&db.get("notes")?);
            match act {
                "off" | "on" => db.put("disabled", &json!(act == "off"))?,
                "clear" => {
                    notes.clear();
                    db.put("notes", &json!([]))?
                }
                "add" => {
                    ensure!(
                        db.get("disabled")? != true
                            && task["state"] == "verified"
                            && task["evidence"]["inputs"] == snapshot()?["inputs"],
                        "Chưa xác minh"
                    );
                    notes.push(json!({"id":id,"goal":task["goal"],"target":task["target"],"test":task["test"],"cause":a.opt("--cause"),"failed":a.opt("--failed"),"fix":task["to"],"evidence":task["evidence"],"source":task["before"]}));
                    db.put("notes", &json!(notes))?
                }
                _ => {}
            }
            if db.get("disabled")? == true {
                notes.clear()
            }
            notes.retain(|x| {
                x.to_string()
                    .to_lowercase()
                    .contains(&a.opt("--query").to_lowercase())
            });
            Ok(json!(notes))
        }
        _ => skills(db, a),
    }
}
fn curl(url: &str) -> Result<String> {
    let (rc, text, _) = capture(
        process("curl").args([
            "-q",
            "--fail",
            "--silent",
            "--max-filesize",
            if url.starts_with("https://api.github.com/") {
                "4000000"
            } else {
                "256000"
            },
            "--max-time",
            "15",
            url,
        ]),
        "",
        20,
        || false,
    )?;
    ensure!(rc == 0, "Không tải được skill");
    Ok(text)
}
fn skills(db: &Store, a: &Args) -> Result<V> {
    let action = a.at(1);
    let name = a.at(2);
    let source = a.at(3);
    let rev = a.at(4);
    let mut all = list(&db.get("skills")?);
    if action == "list" {
        all.insert(0,json!({"name":"auto-complete","description":"Tự hoàn thành phần được phép","enabled":true,"builtin":true,"mode":"always"}));
        for (i, rule) in [(1, CAVEMAN), (2, PONYTAIL)] {
            all.insert(i,json!({"name":BUILTINS[i],"description":rule,"builtin":true,"enabled":true,"mode":"always"}));
        }
        return Ok(json!(all));
    }
    if action == "directory" {
        let dir = db.dir.join("skills");
        fs::create_dir_all(&dir)?;
        return Ok(json!({"directory":dir}));
    }
    if let Some(i) = BUILTINS.iter().position(|n| *n == name) {
        ensure!(action == "inspect", "Skill nền được bảo vệ");
        return Ok(json!([POLICY, CAVEMAN, PONYTAIL][i]));
    }
    ensure!(
        regex::Regex::new("^[a-z][a-z0-9-]*$")?.is_match(name),
        "Tên skill sai"
    );
    let index = all.iter().position(|v| v["name"] == name);
    if action == "install" {
        ensure!(index.is_none(), "Trùng skill");
        all.push(json!({"name":name,"mode":"ask","enabled":true}))
    }
    let i = index
        .or_else(|| {
            if action == "install" {
                Some(all.len() - 1)
            } else {
                None
            }
        })
        .context("Thiếu skill")?;
    let item = &mut all[i];
    let tag = s(&item["hash"]).to_owned();
    match action {
        "inspect" => return db.get(&format!("body:{tag}")),
        "resources" => return Ok(json!(list(&db.get(&format!("resources:{tag}"))?))),
        "install" | "update" | "diff" => {
            let mut assets = vec![];
            let body = if !rev.is_empty() {
                ensure!(
                    regex::Regex::new("^[0-9a-f]{40}$")?.is_match(rev),
                    "Cần commit SHA đầy đủ"
                );
                if let Some(repo) = source.strip_prefix("https://github.com/") {
                    ensure!(
                        regex::Regex::new(r"^[\w.-]+/[\w.-]+$")?.is_match(repo)
                            && !repo.contains(".."),
                        "Sai repo"
                    );
                    let folder = a.at(5);
                    ensure!(
                        !folder.contains("..")
                            && folder
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || "-_/.".contains(c)),
                        "Sai thư mục"
                    );
                    let url = format!("https://raw.githubusercontent.com/{repo}/{rev}");
                    let sub = if folder.is_empty() {
                        String::new()
                    } else {
                        format!("{folder}/")
                    };
                    let tree: V = serde_json::from_str(&curl(&format!(
                        "https://api.github.com/repos/{repo}/git/trees/{rev}?recursive=1"
                    ))?)?;
                    let (text, resources) =
                        github_files(&tree, &sub, |path| curl(&format!("{url}/{path}")))?;
                    assets = resources;
                    text
                } else {
                    git(&["-C", source, "cat-file", "blob", &format!("{rev}:SKILL.md")])?
                }
            } else {
                let mut p = PathBuf::from(source);
                ensure!(!p.is_symlink(), "Liên kết không an toàn");
                if p.is_dir() {
                    p.push("SKILL.md")
                }
                ensure!(
                    !p.is_symlink() && p.metadata()?.len() < 256000,
                    "Skill không an toàn"
                );
                if let Some(parent) = p.parent() {
                    for sub in ["scripts", "references", "assets"] {
                        let d = parent.join(sub);
                        if d.is_dir() && !d.is_symlink() {
                            for f in fs::read_dir(d)?.take(32) {
                                let f = f?;
                                if f.file_type()?.is_file() && f.metadata()?.len() < 64000 {
                                    let bytes = fs::read(f.path())?;
                                    let name = format!("{sub}/{}", f.file_name().to_string_lossy());
                                    let body = String::from_utf8(bytes)?;
                                    ensure!(!secret(&body), "Tài nguyên chứa bí mật");
                                    assets.push(json!({"name":name,"path":name,"hash":hash(&body),"body":body}))
                                }
                            }
                        }
                    }
                }
                fs::read_to_string(p)?
            };
            ensure!(
                !secret(&body)
                    && body.lines().any(|l| l
                        .strip_prefix("name:")
                        .is_some_and(|x| x.trim().trim_matches(['\'', '"']) == name)),
                "Tên skill không khớp hoặc có bí mật"
            );
            let description = body
                .lines()
                .find_map(|l| l.strip_prefix("description:"))
                .context("Thiếu mô tả")?
                .trim();
            assets.sort_by_key(|v| s(&v["name"]).to_owned());
            let digest = hash(serde_json::to_vec(&(&body, &assets))?);
            if action == "diff" {
                return Ok(json!({"before":tag,"after":digest,"changed":tag!=digest}));
            }
            if action == "update" {
                item["previous"] = json!({"hash":tag,"description":item["description"],"revision":item["revision"]})
            }
            item["hash"] = json!(digest);
            item["description"] = json!(description);
            item["revision"] = json!(rev);
            db.put(&format!("body:{digest}"), &json!(body))?;
            db.put(&format!("resources:{digest}"), &json!(assets))?;
        }
        "enable" | "disable" => item["enabled"] = json!(action == "enable"),
        "set-mode" => {
            ensure!(
                ["auto", "manual", "ask", "always"].contains(&source),
                "Mode sai"
            );
            item["mode"] = json!(source)
        }
        "conflicts" => item["conflicts"] = json!(split(source)),
        "remove" => {
            all.remove(i);
        }
        "rollback" => {
            let old = item["previous"].take();
            ensure!(old.is_object(), "Không có bản cũ");
            for (k, v) in old.as_object().unwrap() {
                item[k] = v.clone()
            }
        }
        _ => bail!("Lệnh skill sai"),
    }
    db.put("skills", &json!(all))?;
    Ok(json!(all))
}
pub fn choose(db: &Store, t: &mut V, a: &Args) -> Result<Option<V>> {
    if t["skills"]["chosen"].is_array() && t["skills"]["menu"].is_null() {
        return Ok(None);
    }
    let mut catalog = list(&db.get("skills")?);
    let dir = db.dir.join("skills");
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let file = entry.path().join("SKILL.md");
            if !file.is_file() || file.is_symlink() || entry.path().is_symlink() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if !catalog.iter().any(|v| v["name"] == name) {
                let args = Args(vec![
                    "skills".into(),
                    "install".into(),
                    name,
                    file.to_string_lossy().into_owned(),
                ]);
                if let Ok(items) = skills(db, &args) {
                    catalog = list(&items)
                }
            }
        }
    }
    let choice = a.opt("--skills");
    let goal = s(&t["goal"]).to_lowercase();
    let related = |item: &V| {
        s(&item["description"])
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w.len() >= 3 && goal.contains(w))
    };
    catalog.retain(|i| i["enabled"] == true && !BUILTINS.contains(&s(&i["name"])));
    let menu: Vec<_> = catalog
        .iter()
        .filter(|i| i["mode"] == "ask" && related(i))
        .take(3)
        .collect();
    if choice.is_empty()
        && !menu.is_empty()
        && (a.has("--interactive") || t["skills"]["menu"].is_array())
    {
        t["questions"] = json!(1);
        t["state"] = json!("awaiting-choice");
        t["skills"] = json!({"menu":menu});
        return Ok(Some(
            json!({"id":t["id"],"ask":menu,"state":"awaiting-choice"}),
        ));
    }
    let names = match choice {
        "skip" => vec![],
        "lead" => menu
            .first()
            .map(|i| vec![s(&i["name"])])
            .unwrap_or_default(),
        _ => split(choice),
    };
    for name in &names {
        ensure!(
            BUILTINS.contains(name) || catalog.iter().any(|x| s(&x["name"]) == *name),
            "Skill không khả dụng"
        )
    }
    let chosen: Vec<_> = catalog
        .iter()
        .filter(|x| {
            x["mode"] == "always"
                || x["mode"] == "auto" && related(x)
                || names.contains(&s(&x["name"]))
        })
        .collect();
    for x in &chosen {
        ensure!(
            !chosen
                .iter()
                .any(|y| list(&x["conflicts"]).contains(&y["name"])),
            "Skill xung đột"
        )
    }
    t["skills"] = json!({"chosen":chosen});
    Ok(None)
}

fn github_files(
    tree: &V,
    sub: &str,
    download: impl Fn(&str) -> Result<String>,
) -> Result<(String, Vec<V>)> {
    ensure!(tree["truncated"] != true, "Cây GitHub chưa đầy đủ");
    let mut body = None;
    let mut assets = vec![];
    let mut size = 0;
    let mut paths = std::collections::HashSet::new();
    let allowed = regex::Regex::new(
        r"^(SKILL\.md|(?:LICENSE|NOTICE)(?:\.\w+)?|(?:assets|references)/.+\.(?:md|txt|json))$",
    )?;
    for e in list(&tree["tree"]) {
        let path = s(&e["path"]);
        let Some(name) = path.strip_prefix(sub) else {
            continue;
        };
        if !allowed.is_match(name) {
            continue;
        }
        ensure!(
            e["type"] == "blob"
                && matches!(s(&e["mode"]), "100644" | "100755")
                && name.split('/').all(|p| !p.is_empty()
                    && !p.starts_with('.')
                    && p.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)))
                && paths.insert(name.to_lowercase()),
            "Đường dẫn GitHub không hợp lệ"
        );
        ensure!(
            paths.len() <= 32 && n(&e["size"]) <= 256000,
            "Skill quá lớn"
        );
        let text = download(path)?;
        size += text.len();
        ensure!(
            size <= 1000000 && text.len() <= 256000 && !secret(&text),
            "Tài nguyên quá lớn hoặc chứa bí mật"
        );
        let (code, oid, _) = capture(
            process("git").args(["hash-object", "--stdin"]),
            &text,
            10,
            || false,
        )?;
        ensure!(code == 0 && oid.trim() == s(&e["sha"]), "Sai mã băm Git");
        if name == "SKILL.md" {
            body = Some(text)
        } else {
            assets.push(json!({"name":name,"body":text,"hash":hash(&text)}))
        }
    }
    Ok((body.context("Thiếu SKILL.md")?, assets))
}
#[test]
fn github_integrity() {
    // Git fails when another test removes the shared working directory.
    let _guard = TEST_CWD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let entry = |name: &str| json!({"path":format!("demo/{name}"),"mode":"100644","type":"blob","sha":"ce013625030ba8dba906f756967f9e9ca394464a"});
    let mut tree = json!({"tree":[entry("SKILL.md"),entry("LICENSE"),entry("NOTICE.md"),entry("references/t.md"),entry("scripts/x.sh")]});
    let get = |_: &str| Ok("hello\n".to_string());
    assert_eq!(github_files(&tree, "demo/", get).unwrap().1.len(), 3);
    assert!(github_files(&tree, "demo/", |_| Ok("wrong".into())).is_err());
    tree["tree"][1]["mode"] = json!("120000");
    assert!(github_files(&tree, "demo/", get).is_err());
    tree["truncated"] = json!(true);
    assert!(github_files(&tree, "demo/", get).is_err());
}
