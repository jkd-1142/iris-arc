use super::*;
fn send(t: &mut V, ctx: V, cancel: &impl Fn() -> bool) -> Result<V> {
    let ollama = t["engine"] == "ollama";
    let port = s(&t["port"]).parse::<u16>().context("Cổng không hợp lệ")?;
    let url = format!("http://127.0.0.1:{port}");
    let request = |path: &str, body: Option<V>| -> Result<V> {
        let mut cmd = process("curl");
        cmd.args([
            "-q",
            "--noproxy",
            "*",
            "-fsS",
            "--max-filesize",
            "2000000",
            &format!("{url}{path}"),
        ]);
        if body.is_some() {
            cmd.args([
                "-H",
                "Content-Type: application/json",
                "--data-binary",
                "@-",
            ]);
        }
        let (code, out, _) = capture(
            &mut cmd,
            &body.map(|x| x.to_string()).unwrap_or_default(),
            120,
            cancel,
        )?;
        ensure!(code == 0, "Model cục bộ không phản hồi");
        Ok(serde_json::from_str(&out)?)
    };
    if s(&t["model"]).is_empty() {
        let info = request(if ollama { "/api/tags" } else { "/v1/models" }, None)?;
        t["model"] = if ollama {
            info["models"][0]["name"].clone()
        } else {
            info["data"][0]["id"].clone()
        };
        ensure!(!s(&t["model"]).is_empty(), "Chưa có model cục bộ")
    }
    let rule = if ctx["phase"] == "contract" {
        "Specify the goal as JSON {target: 'src/name.mjs',cases:[{name,args,out}]}. At least 3 different cases. One function."
    } else {
        "Respond only with JSON {edits:[{file,find,replace}]}. Each find must match exactly once. Empty find for new files only. Do not edit tests."
    };
    let mut body = json!({"model":t["model"],"stream":false,"messages":[{"role":"system","content":format!("{} {rule}",worker_rules())},{"role":"user","content":ctx.to_string()}]});
    if ollama {
        body["format"] = json!("json")
    }
    let response = request(
        if ollama {
            "/api/chat"
        } else {
            "/v1/chat/completions"
        },
        Some(body),
    )?;
    let tokens = if ollama {
        total(&[
            response["prompt_eval_count"].clone(),
            response["eval_count"].clone(),
        ])
    } else {
        total(&[response["usage"]["total_tokens"].clone()])
    };
    let mut usage = list(&t["usage"]);
    usage.push(json!({"tokens":tokens,"model":t["model"]}));
    t["usage"] = json!(usage);
    t["tokens"] = total(
        &list(&t["usage"])
            .iter()
            .map(|v| v["tokens"].clone())
            .collect::<Vec<_>>(),
    );
    parse_json(s(if ollama {
        &response["message"]["content"]
    } else {
        &response["choices"][0]["message"]["content"]
    }))
}
pub fn permitted(t: &V, f: &str) -> bool {
    let lower = f.to_lowercase();
    let scope = split(s(&t["scope"]));
    (scope.is_empty()
        || scope
            .iter()
            .any(|x| f == *x || x.ends_with('/') && f.starts_with(x)))
        && (s(&t["target"]).is_empty() || t["target"] == f)
        && !lower.contains("test")
        && !lower.contains("spec.")
        && !lower.contains("secret")
        && !lower.contains("credential")
        && !lower.starts_with('.')
        && [".js", ".cjs", ".mjs", ".rs"]
            .iter()
            .any(|ext| f.ends_with(ext))
}
pub fn propose(t: &mut V, cancel: &impl Fn() -> bool) -> Result<Vec<V>> {
    let mut source = json!({});
    let mut tests = json!({});
    for f in files()? {
        if safe(&f).is_err() || !Path::new(&f).is_file() {
            continue;
        }
        let testing = f.contains("test")
            && [".js", ".mjs", ".cjs", ".rs"]
                .iter()
                .any(|ext| f.ends_with(ext));
        if !testing && !permitted(t, &f) {
            continue;
        }
        let text = read(&f)?;
        ensure!(!secret(&text), "Nội dung chứa bí mật");
        if testing {
            tests[f] = json!(text)
        } else {
            source[f] = json!(text)
        }
    }
    let mut acceptance = None;
    if tests == json!({}) && s(&t["test"]).is_empty() && source == json!({}) {
        let contract = send(t, json!({"phase":"contract","goal":t["goal"]}), cancel)?;
        let file = s(&contract["target"]);
        let cases = list(&contract["cases"]);
        ensure!(
            permitted(t, file)
                && file.ends_with(".mjs")
                && safe(file)?.is_relative()
                && !Path::new(file).exists()
                && (3..=50).contains(&cases.len()),
            "Đặc tả không hợp lệ"
        );
        let name = s(&cases[0]["name"]);
        ensure!(
            regex::Regex::new(r"^[A-Za-z_][A-Za-z_0-9]*$")?.is_match(name),
            "Sai tên hàm"
        );
        let mut suite=format!("import test from 'node:test';\nimport assert from 'node:assert/strict';\nimport {{ {name} }} from {};\n",json!(format!("../{file}")));
        let mut unique = std::collections::HashSet::new();
        for (i, row) in cases.iter().enumerate() {
            ensure!(
                row["name"] == name && row["args"].is_array() && row.get("out").is_some(),
                "Sai ví dụ"
            );
            unique.insert(row["args"].to_string());
            suite += &format!(
                "test('{name} {i}',()=>assert.deepStrictEqual({name}(...{}),{}));\n",
                row["args"], row["out"]
            )
        }
        ensure!(unique.len() >= 3, "Ví dụ trùng");
        let test = format!("tests/{name}.test.mjs");
        ensure!(!safe(&test)?.exists(), "Test đã tồn tại");
        tests[&test] = json!(suite);
        t["test"] = json!(test);
        t["target"] = json!(file);
        acceptance = Some(work::change(&test, &suite)?)
    }
    let mut ctx =
        json!({"goal":t["goal"],"source":source,"tests":tests,"problem":t["trialProblem"]});
    ensure!(
        ctx.to_string().len() < 128000 && !secret(&ctx.to_string()),
        "Dữ liệu quá lớn hoặc nhạy cảm"
    );
    let result = send(t, ctx.take(), cancel)?;
    let edits = list(&result["edits"]);
    ensure!((1..=16).contains(&edits.len()), "Không có bản sửa");
    let mut next = std::collections::BTreeMap::new();
    for e in edits {
        let file = s(&e["file"]);
        ensure!(permitted(t, file), "Ngoài phạm vi");
        let p = safe(file)?;
        let find = e["find"].as_str().context("Thiếu find")?;
        let replace = e["replace"].as_str().context("Thiếu replace")?;
        let text = next
            .entry(file.to_owned())
            .or_insert_with(|| s(&source[file]).to_string());
        ensure!(
            if p.exists() {
                !find.is_empty() && text.matches(find).count() == 1
            } else {
                find.is_empty() && text.is_empty()
            },
            "Không khớp nguồn"
        );
        *text = text.replacen(find, replace, 1)
    }
    let mut plan = vec![];
    for (f, text) in next {
        ensure!(source[&f] != text, "Không thay đổi");
        plan.push(work::change(&f, &text)?)
    }
    plan.extend(acceptance);
    Ok(plan)
}
