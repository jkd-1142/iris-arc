use super::*;
use std::io::Read;
pub fn doctor() -> V {
    json!(HOSTS.map(|h|{
 let r=host_command(h).arg("--version").output().ok().filter(|x|x.status.success());
 json!({"host":h,"status":if r.is_some(){"verified"}else{"missing"},"version":r.map(|x|String::from_utf8_lossy(&x.stdout).trim().to_string()),"execution":"unverified"})
 }))
}
pub fn connect(db: &Store, a: &Args) -> Result<V> {
    let mode = if a.at(0) == "connect" {
        if a.has("--manual") {
            ensure!(!a.has("--host"), "Use --agent with --manual");
            "remove"
        } else {
            "install"
        }
    } else {
        a.at(1)
    };
    ensure!(
        matches!(mode, "install" | "remove" | "show"),
        "Dùng install, remove hoặc show"
    );
    let mut changes = Vec::new();
    let mut files = vec![];
    let mut hooks = vec![];
    let bin = normal(&env::current_exe()?)?;
    let exe = bin.to_str().context("Đường dẫn không hợp lệ")?;
    ensure!(
        !exe.contains(['"', '%', '\n', '\r', '$', '\u{60}', '!']),
        "Đường dẫn không an toàn"
    );
    let binding = hash(db.root.to_string_lossy().as_bytes());
    let mut stage = |file: &str, old: Option<String>, text: String| -> Result<bool> {
        let p = PathBuf::from(file);
        if let Ok(meta) = p.symlink_metadata() {
            ensure!(meta.is_file(), "Không chấp nhận liên kết")
        }
        if let Some(dir) = p.parent() {
            ensure!(!dir.is_symlink(), "Liên kết không an toàn")
        }
        let changed = mode != "show" && old.as_deref().unwrap_or("") != text;
        if changed {
            changes.push((p, old, text))
        }
        Ok(changed)
    };
    if a.at(0) != "hooks" {
        for (file, host) in [("AGENTS.md", "HOST"), ("CLAUDE.md", "claude")] {
            let (begin, end) = ("<!-- iris-arc:rust -->", "<!-- /iris-arc:rust -->");
            let previous=format!("\n\n{begin}\nKhi người dùng chỉ nói “làm tiếp”, “làm típ”, “tiếp tục” hoặc “resume”, nếu hook chưa xử lý, chạy iris-arc resume --host {host} trong repo này. Thay HOST bằng codex hoặc agy theo ứng dụng. Không tự cấp quyền dùng CLI. Khi hỏi tiến độ chỉ dùng iris-arc status. Giữ thay đổi thủ công. Chỉ báo xong khi verified. Nếu không có nhiệm vụ, đọc CHECKPOINT.md. Tự hoàn thành và kiểm thử mọi bước được phép.\n{end}\n");
            let old = fs::read_to_string(file).ok();
            let initial = old.clone().unwrap_or_default();
            let block = previous.replace(end, &format!("{}\n{end}", worker_rules()));
            let legacy = initial.contains(&previous);
            let installed = initial.contains(&block) || legacy;
            ensure!(
                installed || (!initial.contains(begin) && !initial.contains(end)),
                "Chỉ dẫn đã được sửa"
            );
            let next = match mode {
                "install" if legacy => initial.replace(&previous, &block),
                "install" if !installed => initial + &block,
                "remove" => initial.replace(&block, "").replace(&previous, ""),
                _ => initial,
            };
            let changed = stage(file, old, next)?;
            files.push(json!({"file":file,"changed":changed,"installed":if changed{mode=="install"}else{installed}}));
        }
    }
    if a.at(0) != "hosts" {
        for (h, file) in [
            ("codex", ".codex/hooks.json"),
            ("claude", ".claude/settings.local.json"),
            ("agy", ".agents/hooks.json"),
        ] {
            if !a.opt("--host").is_empty() && a.opt("--host") != h {
                continue;
            }
            let old = fs::read_to_string(file).ok();
            let mut config: V = serde_json::from_str(
                old.as_deref()
                    .unwrap_or("{}")
                    .trim_start_matches('\u{feff}'),
            )?;
            ensure!(config.is_object(), "Cấu hình sai");
            let (key, event) = if h == "agy" {
                ("local-resume", "PreInvocation")
            } else {
                ("hooks", "UserPromptSubmit")
            };
            ensure!(
                (config[key].is_null() || config[key].is_object())
                    && (config[key][event].is_null() || config[key][event].is_array()),
                "Hook sai định dạng"
            );
            let mut entries = list(&config[key][event]);
            let cmd = format!("\"{exe}\" hook {h} {binding}");
            let handler = if h == "claude" && cfg!(windows) {
                json!({"type":"command","timeout":150,"shell":"powershell","command":format!("& {cmd}")})
            } else {
                json!({"type":"command","timeout":150,"command":cmd})
            };
            let rule = if h == "agy" {
                handler
            } else {
                json!({"hooks":[handler]})
            };
            let mut migrated = false;
            if cfg!(windows) && h == "claude" && mode != "show" {
                let old_rule = json!({"hooks":[{"type":"command","timeout":150,"command":cmd}]});
                if let Some(slot) = entries.iter_mut().find(|v| **v == old_rule) {
                    *slot = rule.clone();
                    migrated = true;
                }
            }
            let installed = entries.contains(&rule);
            if a.has("--manual") {
                ensure!(!entries.iter().any(|v|v!=&rule && v.to_string().contains(&format!(" hook {h} {binding}"))),"Different Iris Arc hook path in {file}. Check before switching to manual mode.");
            }
            let changed = migrated || (mode != "show" && installed != (mode == "install"));
            if changed {
                if migrated && mode == "install" {
                } else if installed {
                    entries.retain(|x| x != &rule)
                } else {
                    ensure!(
                        !entries
                            .iter()
                            .any(|item| item.to_string().contains("prompt.js")
                                || item.to_string().contains(" hook ")),
                        "Hook tương tự đã tồn tại, giữ nguyên {file}"
                    );
                    entries.push(rule)
                }
                if entries.is_empty() {
                    let group = config[key].as_object_mut().unwrap();
                    group.remove(event);
                    if group.is_empty() {
                        config.as_object_mut().unwrap().remove(key);
                    }
                } else {
                    config[key][event] = json!(entries)
                }
                stage(file, old, serde_json::to_string_pretty(&config)? + "\n")?;
            }
            hooks.push(json!({"host":h,"name":file,"changed":changed,"installed":if changed{mode=="install"}else{installed}}))
        }
        ensure!(!hooks.is_empty(), "Host sai");
    }
    for (p, old, next) in changes {
        atomic(&p, &next, old.as_deref())?
    }
    Ok(match a.at(0) {
        "hosts" => json!(files),
        "hooks" => json!(hooks),
        _ => json!({"instructions":files,"hooks":hooks}),
    })
}
pub fn hook(a: &Args) -> Result<V> {
    let diagnostic = a.has("--diagnose");
    let skip = |why: &str| -> Result<V> {
        if diagnostic {
            Ok(json!({"matched":false,"reason":why}))
        } else {
            if env::var("IRIS_ARC_HOOK_DEBUG").as_deref() == Ok("1") {
                eprintln!("Iris Arc hook skipped: {why}")
            }
            Ok(V::Null)
        }
    };
    if env::var_os("LOCAL_RESUME_ACTIVE").is_some() {
        return skip("nested invocation");
    }
    let mut raw = String::new();
    std::io::stdin().take(1_000_000).read_to_string(&mut raw)?;
    let info: V = serde_json::from_str(raw.trim_start_matches(char::from_u32(0xfeff).unwrap()))?;
    let h = a.at(1);
    let agy = h == "agy";
    let ok = if agy {
        info["hookEventName"] == "PreInvocation"
            && (phrase(s(&info["lastUserInput"]))
                || env::var("LOCAL_AGY_RESUME_INPUT")
                    .is_ok_and(|v| phrase(&v) && s(&info["lastUserInput"]) == format!("/plan {v}")))
    } else {
        info["hook_event_name"] == "UserPromptSubmit" && phrase(s(&info["prompt"]))
    };
    if !HOSTS.contains(&h)
        || !ok
        || !info["agent_id"].is_null()
        || (!info["rootConversationId"].is_null()
            && info["rootConversationId"] != info["conversationId"])
    {
        return skip("wrong host, event, prompt or subagent");
    }
    if s(&info["cwd"]).is_empty() {
        return skip("missing cwd");
    }
    env::set_current_dir(s(&info["cwd"]))?;
    let root = normal(Path::new(&git(&["rev-parse", "--show-toplevel"])?))?;
    if diagnostic && a.at(2) == "--diagnose" {
        return Ok(json!({"matched":true,"dryRun":true,"bindingChecked":false}));
    }
    if hash(root.to_string_lossy().as_bytes()) != a.at(2) {
        return skip("repository mismatch");
    }
    if diagnostic {
        return Ok(json!({"matched":true,"dryRun":true,"bindingChecked":true}));
    }
    let (code, out, _) = capture(
        process(env::current_exe()?)
            .env("LOCAL_RESUME_ACTIVE", "1")
            .args(["resume", "--host", h]),
        "",
        140,
        || false,
    )?;
    ensure!(code == 0, "Không tiếp quản được");
    let v: V = serde_json::from_str(&out)?;
    let mut context = brief(&v);
    // Keep arbitrary process errors and provider data out of host instructions.
    if let Some(map) = context.as_object_mut() {
        for field in ["error", "warnings", "reason", "unresolved"] {
            if map.remove(field).is_some() {
                map.insert(field.into(), json!(true));
            }
        }
    }
    if v["choices"].is_array() {
        let ids: Vec<_> = list(&v["choices"])
            .iter()
            .map(|x| x["id"].clone())
            .collect();
        context["choices"] = json!(ids);
    }
    if context.to_string().chars().count() > 1800 {
        context = json!({"state":v["state"],"truncated":true,"details":"iris-arc status"});
    }
    let message = format!(
        "IrisArc đã xử lý. Không chạy lại resume. Báo trạng thái bằng tiếng Việt. {}",
        context
    );
    Ok(if agy {
        json!({"injectSteps":[{"systemMessage":{"systemMessage":message}}]})
    } else {
        json!({"hookSpecificOutput":{"hookEventName":"UserPromptSubmit","additionalContext":message}})
    })
}
pub fn secret(x: &str) -> bool {
    regex::Regex::new(r"(?i)(bearer\s+|sk-|gh[pousr]_|github_pat_)\S+|(?:password|token|secret|api[_-]?key)\s*[:=]\s*\S+").unwrap().is_match(x)
}
pub fn ai(h: &str, model: &str, prompt: &str, cancel: impl Fn() -> bool) -> Result<V> {
    ensure!(
        HOSTS.contains(&h) && !secret(prompt) && prompt.len() < 64000,
        "Host hoặc dữ liệu không hợp lệ"
    );
    let mut cmd = host_command(h);
    cmd.env("LOCAL_RESUME_ACTIVE", "1");
    let mut input = prompt.to_string();
    match h {
        "claude" => {
            cmd.args(["-p", "--output-format", "json", "--permission-mode", "plan"]);
        }
        "agy" => {
            cmd.args([
                "--no-server",
                "--sandbox",
                "--mode",
                "plan",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--print=",
            ]);
            input = json!({"event":"user","text":prompt,"message":{"role":"user","content":prompt}})
                .to_string() + "\n";
        }
        _ => {
            cmd.args(["exec", "--sandbox", "read-only", "--json"]);
            for key in [
                "CODEX_APP_RUNTIME_CLI_PATH",
                "CODEX_WINDOWS_REGISTERED_CORE",
                "CODEX_APP_TOOLS_PIPE_PATH",
                "CODEX_INTERNAL_ORIGINATOR_OVERRIDE",
            ] {
                cmd.env_remove(key);
            }
        }
    }
    if !model.is_empty() {
        cmd.args(["--model", model]);
    }
    if h == "codex" {
        cmd.arg("-");
    }
    let (code, out, err) = capture(&mut cmd, &input, 90, cancel)?;
    let status = (out.clone() + &err).to_lowercase();
    let mut reply = String::new();
    let mut usage = V::Null;
    let mut session = V::Null;
    let events: Vec<V> = serde_json::from_str::<V>(&out)
        .map(|v| vec![v])
        .unwrap_or_else(|_| {
            out.lines()
                .filter_map(|l| serde_json::from_str(l).ok())
                .collect()
        });
    for e in events {
        for key in ["session_id", "thread_id", "conversation_id"] {
            if e[key].is_string() {
                session = e[key].clone()
            }
        }
        if e["usage"].is_object() {
            usage = e["usage"].clone()
        }
        if e["item"]["type"] == "agent_message" {
            reply = s(&e["item"]["text"]).into()
        }
        if e["result"].is_string() && e["is_error"] != true {
            reply = s(&e["result"]).into()
        }
        if e["result"]["status"] == "SUCCESS" {
            reply = s(&e["result"]["response"]).into();
            usage = e["result"]["usage"].clone()
        }
    }
    if code != 0 || reply.is_empty() {
        let state = if status.contains("quota")
            || status.contains("429")
            || status.contains("rate limit")
        {
            "quota"
        } else if status.contains("login") || status.contains("auth") {
            "auth"
        } else {
            "unverified"
        };
        bail!("{h} {state}")
    }
    ensure!(!secret(&reply), "Phản hồi chứa bí mật");
    Ok(json!({"answer":reply,"tokens":usage,"session":session}))
}
pub fn parse_json(x: &str) -> Result<V> {
    Ok(serde_json::from_str(
        x.trim()
            .trim_start_matches("```json")
            .trim_matches('\u{60}')
            .trim(),
    )?)
}
fn host_command(h: &str) -> Command {
    #[cfg(windows)]
    if h == "codex" {
        if let Some(home) = env::var_os("LOCALAPPDATA") {
            let exe=PathBuf::from(home).join("OpenAI/Codex/standalone-0.179.0/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe");
            if exe.is_file() {
                let mut cmd = process(exe);
                for key in [
                    "CODEX_APP_RUNTIME_CLI_PATH",
                    "CODEX_WINDOWS_REGISTERED_CORE",
                    "CODEX_APP_TOOLS_PIPE_PATH",
                    "CODEX_INTERNAL_ORIGINATOR_OVERRIDE",
                ] {
                    cmd.env_remove(key);
                }
                return cmd;
            }
        }
    }
    process(h)
}
pub fn standalone(a: &Args) -> Result<V> {
    let check = a.at(1) == "--check";
    ensure!(
        check || phrase(a.at(1)),
        "Dùng codex --check hoặc codex với lệnh tiếp quản"
    );
    let db = Store::open()?;
    ensure!(
        !db.dir.is_symlink() && !db.dir.join("state.db").is_symlink(),
        "Dữ liệu là liên kết"
    );
    let config = connect(&db, &Args(vec!["hosts".into(), "show".into()]))?;
    ensure!(
        config[0]["installed"] == true,
        "Chạy iris-arc connect trước"
    );
    let (rc, version, _) = capture(host_command("codex").arg("--version"), "", 15, || false)?;
    ensure!(rc == 0, "Không tìm thấy Codex CLI");
    if check {
        return Ok(json!({"version":version.trim(),"configured":true,"execution":"unverified"}));
    }
    ensure!(
        split(a.opt("--allow-host")).contains(&"codex"),
        "Codex exec dùng hạn mức. Thiếu --allow-host codex"
    );
    let tasks = super::run(Args(vec!["status".into()]))?;
    let open: Vec<V> = list(&tasks)
        .into_iter()
        .filter(|v| v["state"] != "verified" && v["state"] != "cancelled")
        .collect();
    ensure!(
        open.len() == 1 && open[0]["unresolved"].is_null() && !active(n(&open[0]["pid"])),
        "Cần đúng một nhiệm vụ có thể tiếp quản"
    );
    let before = &open[0];
    let (rc, _, _) = capture(
        host_command("codex")
            .args(["exec", "--sandbox", "workspace-write", "--add-dir"])
            .arg(&db.dir)
            .arg("làm tiếp"),
        "",
        300,
        || false,
    )?;
    let result = super::run(Args(vec![
        "status".into(),
        "--id".into(),
        s(&before["id"]).into(),
    ]))?;
    ensure!(
        rc == 0
            && result["owner"] == "codex"
            && result["state"] == "verified"
            && n(&result["generation"]) == n(&before["generation"]) + 1,
        "Chưa xác minh được một lần tiếp quản. Kiểm tra status trước khi thử lại"
    );
    Ok(result)
}

// An active harness is distinct from the project lead. Detection never launches a CLI.
pub fn active_agent(a: &Args) -> Result<String> {
    for flag in ["--host", "--agent"] {
        if a.has(flag) {
            ensure!(HOSTS.contains(&a.opt(flag)), "Host không hợp lệ");
            return Ok(a.opt(flag).to_owned());
        }
    }
    let markers = [
        ("claude", "CLAUDECODE"),
        ("codex", "CODEX_THREAD_ID"),
        ("agy", "ANTIGRAVITY_AGENT"),
    ];
    let mut found = markers
        .into_iter()
        .filter(|(_, k)| env::var_os(k).is_some_and(|v| !v.is_empty()));
    Ok(match (found.next(), found.next()) {
        (Some((name, _)), None) => name.to_owned(),
        _ => String::new(),
    })
}

pub fn installed_agent() -> String {
    use std::hash::{BuildHasher, RandomState};
    let path = env::var_os("PATH").unwrap_or_default();
    let available: Vec<_> = HOSTS
        .into_iter()
        .filter(|h| {
            let cmd = host_command(h);
            let program = Path::new(cmd.get_program());
            if program.is_absolute() {
                return program.is_file();
            }
            env::split_paths(&path)
                .filter(|p| p.is_absolute())
                .any(|p| {
                    let file = p.join(program);
                    #[cfg(windows)]
                    {
                        ["exe", "cmd", "bat"]
                            .iter()
                            .any(|ext| file.with_extension(ext).is_file())
                    }
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        file.metadata()
                            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                    }
                })
        })
        .collect();
    if available.is_empty() {
        return "local".into();
    }
    let index = RandomState::new().hash_one(uid()) as usize % available.len();
    available[index].to_owned()
}
