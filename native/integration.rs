use super::*;
use std::io::Read;
pub fn doctor() -> V {
    let cfg = setup::load_config().unwrap_or_else(|_| setup::default_config());
    json!(HOSTS.map(|h| {
        let found = find_host(h);
        let version = found.as_ref().and_then(|_| {
            let mut cmd = host_command(h);
            cmd.arg("--version").env("LOCAL_RESUME_ACTIVE", "1");
            capture(&mut cmd, "", 15, || false)
                .ok()
                .filter(|r| r.0 == 0)
                .map(|r| r.1.trim().to_string())
        });
        let roles: Vec<&str> = cfg["roles"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.iter())
            .filter(|(_, v)| s(v).split('/').next() == Some(h))
            .map(|(k, _)| k.as_str())
            .collect();
        let allowed = list(&cfg["allow"]).iter().any(|x| x == h);
        let access = cfg["access"][h].as_str().unwrap_or("workspace");
        let skill_installed = setup::skill_installed(h);
        json!({
            "host": h,
            "status": match (&found, &version) {
                (None, _) => "missing",
                (Some(_), None) => "not-runnable",
                _ => "verified",
            },
            "path": found,
            "version": version,
            "role": roles,
            "allowed": allowed,
            "access": access,
            "skillInstalled": skill_installed,
            "execution": "unverified",
        })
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
pub fn definitive_error(err: &anyhow::Error, host: &str) -> Option<&'static str> {
    let msg = err.to_string();
    if msg == format!("{host} quota") {
        Some("quota")
    } else if msg == format!("{host} auth") {
        Some("auth")
    } else {
        None
    }
}
fn extract_value(tail: &str) -> &str {
    let bytes = tail.as_bytes();
    let mut i = 0;
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'`' => quote = Some(b),
            b'\'' => {
                // Skip Rust lifetime tokens such as &'a so they don't open a string.
                let is_lifetime = i > 0 && bytes[i - 1] == b'&';
                if !is_lifetime {
                    quote = Some(b);
                }
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            }
            b'\n' | b'\r' => break,
            b';' | b',' if depth == 0 => break,
            b'/' if depth == 0
                && i + 1 < bytes.len()
                && (bytes[i + 1] == b'/' || bytes[i + 1] == b'*') =>
            {
                break;
            }
            _ => {}
        }
        i += 1;
    }
    tail[..i].trim()
}

fn has_nonempty_quoted_literal(val: &str) -> bool {
    let bytes = val.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let is_quote = matches!(b, b'"' | b'`') || (b == b'\'' && !(i > 0 && bytes[i - 1] == b'&'));
        if is_quote {
            let start = i + 1;
            let mut j = start;
            let mut escaped = false;
            while j < bytes.len() {
                if escaped {
                    escaped = false;
                } else if bytes[j] == b'\\' {
                    escaped = true;
                } else if bytes[j] == b {
                    break;
                }
                j += 1;
            }
            if j > start || j == bytes.len() {
                return true;
            }
            i = j + 1;
            continue;
        }
        i += 1;
    }
    false
}

fn is_safe_value(val: &str, key: &str, op: &str, spaced: bool) -> bool {
    use std::sync::OnceLock;
    static SAFE_ENV_CALL: OnceLock<regex::Regex> = OnceLock::new();
    static SAFE_ATOM: OnceLock<regex::Regex> = OnceLock::new();

    if val.is_empty() || matches!(val, "\"\"" | "''" | "``") {
        return true;
    }
    if has_nonempty_quoted_literal(val) {
        let env_call = SAFE_ENV_CALL.get_or_init(|| {
            regex::Regex::new(
                r#"^(?:(?:ENV|env|os\.environ)\[\s*['"][A-Za-z0-9_]+['"]\s*\]|(?:os\.getenv|os\.environ\.get|std::env::var|env::var|Deno\.env\.get)\(\s*['"][A-Za-z0-9_]+['"]\s*\))$"#,
            )
            .unwrap()
        });
        return env_call.is_match(val);
    }
    let is_env_style = op == "=" && !spaced && key == key.to_ascii_uppercase();
    if is_env_style {
        return false;
    }
    let atom = SAFE_ATOM.get_or_init(|| {
        // A chain of calls such as `z.string().min(8)`. Its arguments may only be
        // short numbers, names without digits or empty calls, so a key passed to
        // one of the calls is still seen.
        let name = r"[A-Za-z_][A-Za-z0-9_]*";
        let path = format!(r"{name}(?:(?:\.|::){name})*");
        let arg = format!(r"(?:\d{{1,6}}|[A-Za-z_]+(?:\.[A-Za-z_]+)*|{path}\(\))");
        let args = format!(r"\(\s*(?:{arg}(?:\s*,\s*{arg})*\s*)?\)");
        let chain = format!(r"{path}{args}(?:\??\.{name}{args})+");
        regex::Regex::new(
            &[r"^(?:Option<[^<>]+>|(?:&(?:'[A-Za-z_][A-Za-z0-9_]*\s+)?(?:mut\s+)?)?(?:string|String|str|bytes|number|boolean|bool|any|unknown|never|void|null|undefined|None|true|false)\??|[A-Za-z_][A-Za-z_]*|[A-Za-z_][A-Za-z0-9_]*(?:(?:\??\.|::)[A-Za-z_][A-Za-z0-9_]*)+|[A-Za-z_][A-Za-z0-9_]*(?:(?:\.|::)[A-Za-z_][A-Za-z0-9_]*)*\([^)\n]*\)|", &chain, ")$"]
                .concat(),
        )
        .unwrap()
    });
    let stripped = val.strip_prefix("await ").unwrap_or(val).trim();
    if stripped.is_empty() {
        return false;
    }
    stripped
        .split("??")
        .flat_map(|part| part.split('|'))
        .map(str::trim)
        .all(|part| !part.is_empty() && atom.is_match(part))
}

pub fn secret(x: &str) -> bool {
    use std::sync::OnceLock;
    static PREFIX: OnceLock<regex::Regex> = OnceLock::new();
    static ASSIGN: OnceLock<regex::Regex> = OnceLock::new();

    let prefix = PREFIX.get_or_init(|| {
        regex::Regex::new(
            r"(?i)\b(?:sk-|gh[pousr]_|github_pat_)\S+|\bbearer\s+[A-Za-z0-9._~+/=-]{16,}",
        )
        .unwrap()
    });
    if prefix.is_match(x) {
        return true;
    }

    let assign = ASSIGN.get_or_init(|| {
        regex::Regex::new(
            r#"(?i)(?P<key>[A-Za-z0-9_-]*(?:password|token|secret|api[_-]?key))["']?\??(?P<ws1>\s*)(?P<op>[:=])(?P<ws2>\s*)"#,
        )
        .unwrap()
    });
    for cap in assign.captures_iter(x) {
        let m = cap.get(0).unwrap();
        let tail = &x[m.end()..];
        if tail.starts_with('=') {
            continue;
        }
        let val = extract_value(tail);
        let spaced = !cap["ws1"].is_empty() && !cap["ws2"].is_empty();
        if !is_safe_value(val, &cap["key"], &cap["op"], spaced) {
            return true;
        }
    }
    false
}
pub fn classify_error(status: &str) -> &'static str {
    let lower = status.to_lowercase();
    if lower.contains("quota") || lower.contains("429") || lower.contains("rate limit") {
        "quota"
    } else if regex::Regex::new(
        r"\b(?:auth|authentication|unauthenticated|unauthorized|login|logged\s+out|sign\s+in|401)\b",
    )
    .unwrap()
    .is_match(&lower)
    {
        "auth"
    } else {
        "unverified"
    }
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
        let state = classify_error(&status);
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
/// PATH first, so a normal or npm install wins. Relative PATH entries are
/// ignored so a repository cannot provide its own "claude".
pub fn find_host(h: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    for dir in env::split_paths(&path).filter(|p| p.is_absolute()) {
        #[cfg(windows)]
        for ext in ["exe", "cmd", "bat"] {
            let candidate = dir.join(format!("{h}.{ext}"));
            if candidate.is_file() && (ext == "exe" || !stale_redirect(&candidate)) {
                return Some(candidate);
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let candidate = dir.join(h);
            if candidate
                .metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            {
                return Some(candidate);
            }
        }
    }
    #[cfg(windows)]
    if h == "codex" {
        return app_codex().or_else(standalone_codex);
    }
    None
}
/// A batch file whose only job is to run one absolute .exe that is gone, as the
/// Codex app leaves behind after an update. npm shims use %~dp0 and are kept.
#[cfg(windows)]
fn stale_redirect(shim: &Path) -> bool {
    if !shim.metadata().is_ok_and(|m| m.len() < 4096) {
        return false;
    }
    // A file that is not UTF-8 cannot be judged, so it is left alone.
    let Ok(text) = fs::read_to_string(shim) else {
        return false;
    };
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.eq_ignore_ascii_case("@echo off"));
    let (Some(line), None) = (lines.next(), lines.next()) else {
        return false;
    };
    let Some(target) = line
        .trim_start_matches('@')
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix("%*"))
        .and_then(|rest| rest.trim_end().strip_suffix('"'))
    else {
        return false;
    };
    let path = Path::new(target);
    !target.contains(['"', '%'])
        && target.to_ascii_lowercase().ends_with(".exe")
        && path.is_absolute()
        && !path.is_file()
}
/// The Codex app keeps its CLI in a directory named after the build.
#[cfg(windows)]
fn app_codex() -> Option<PathBuf> {
    let root = PathBuf::from(env::var_os("LOCALAPPDATA")?).join("OpenAI/Codex/bin");
    fs::read_dir(root)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let exe = e.path().join("codex.exe");
            let meta = exe.metadata().ok().filter(|m| m.is_file())?;
            Some((meta.modified().ok()?, exe))
        })
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, exe)| exe)
}
#[cfg(windows)]
fn standalone_codex() -> Option<PathBuf> {
    let root = PathBuf::from(env::var_os("LOCALAPPDATA")?).join("OpenAI/Codex");
    fs::read_dir(root)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let version: Vec<u64> = name
                .strip_prefix("standalone-")?
                .split('.')
                .map(|p| p.parse().unwrap_or(0))
                .collect();
            let exe = e.path().join(
                "node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe",
            );
            exe.is_file().then_some((version, exe))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, exe)| exe)
}

/// Windows .cmd shims are run through the standard library, which quotes the
/// arguments for cmd.exe or refuses them. Prompts always go through stdin.
pub fn host_command(h: &str) -> Command {
    let mut cmd = process(find_host(h).unwrap_or_else(|| PathBuf::from(h)));
    if h == "codex" {
        for key in [
            "CODEX_APP_RUNTIME_CLI_PATH",
            "CODEX_WINDOWS_REGISTERED_CORE",
            "CODEX_APP_TOOLS_PIPE_PATH",
            "CODEX_INTERNAL_ORIGINATOR_OVERRIDE",
        ] {
            cmd.env_remove(key);
        }
    }
    cmd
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
    let available: Vec<_> = HOSTS
        .into_iter()
        .filter(|h| find_host(h).is_some())
        .collect();
    if available.is_empty() {
        return "local".into();
    }
    let index = RandomState::new().hash_one(uid()) as usize % available.len();
    available[index].to_owned()
}
#[test]
fn secret_table() {
    // Ordinary code that must be allowed.
    let allowed = [
        "token: string",
        "password: String",
        "password = input.value",
        "const token = getToken()",
        "token = process.env.API_KEY",
        "const api_key = os.getenv(\"API_KEY\")",
        "let secret = std::env::var(\"APP_SECRET\")",
        "const token = ENV[\"TOKEN\"]",
        "let password = \"\"",
        "token: ''",
        "password: string | null",
        "token?: string;",
        "secret: Option<String>",
        "if (password === input.value) {}",
        "const task = \"task-manager\"",
        "Authorization: Bearer tok",
        "let token = null",
        "const token = incoming",
        "accessToken: string",
        "dbPassword = input.value",
        "\"password\": \"\"",
        "function login(user: string, password: string): Promise<void> {",
        "const login = (password: string) => {",
        "fn login(password: &str) -> Result<()> {",
        "struct User { password: Option<&'a str> }",
        "def login(password: str) -> bool:",
        "const token = await getToken();",
        "const token = req.body?.token ?? null;",
        "let password = String::new();",
        "token: string, // session token",
        "accessToken: string /* session */",
        "return { token: user.token, password: hash };",
        " password: z.string().min(8)",
        "+  password: z.string().min(8).max(128),",
        "token: z.array(z.string()).min(1)",
        "const token = crypto.randomBytes(32).toString()",
        "const secret = await vault.client().read(name)",
    ];
    for case in allowed {
        assert!(!secret(case), "expected allowed: {case}");
    }

    // Real-looking secrets built at runtime from pieces.
    let sk = ["sk", "-", "demo", "1234567890", "abcdef"].concat();
    let ghp = ["ghp", "_", "demo", "1234567890", "abcdef"].concat();
    let gho = ["gho", "_", "demo", "1234567890", "abcdef"].concat();
    let ghu = ["ghu", "_", "demo", "1234567890", "abcdef"].concat();
    let ghs = ["ghs", "_", "demo", "1234567890", "abcdef"].concat();
    let ghr = ["ghr", "_", "demo", "1234567890", "abcdef"].concat();
    let pat = ["github", "_pat_", "demo", "1234567890"].concat();
    let bearer = ["Bearer ", "abcd1234", "efgh5678", "ijkl9012"].concat();
    let q_pw = ["password = \"", "hunter", "2\""].concat();
    let q_tok = ["token: '", "myval", "ue'"].concat();
    let q_sec = ["secret = \"", "top", "val\""].concat();
    let q_key = ["api_key = \"", "xyz", "987\""].concat();
    let env_pw = ["PASS", "WORD=", "super", "value"].concat();
    let env_tok = ["TOK", "EN=", "abc-def-ghi"].concat();
    let env_key = ["API_KEY=", "9f8e7d", "6c5b4a"].concat();
    let ambig = ["token: ", "s3cr", "3t"].concat();
    let db_env = ["DB_PASS", "WORD=", "demo", "val"].concat();
    let db_q = ["dbPass", "word = \"", "demo", "val\""].concat();
    let acc_q = ["access", "Token: \"", "demo", "val\""].concat();
    let auth_q = ["auth_", "token = \"", "demo", "val\""].concat();
    let multi_semi = ["token = getToken(); pass", "word = \"", "demo", "val\""].concat();
    let multi_obj = ["{token: string, pass", "word: \"", "demo", "val\"}"].concat();
    let json_q = ["\"pass", "word\": \"", "demo", "val\""].concat();
    let fn_def_q = ["function login(pass", "word = \"", "demo", "val\") {"].concat();
    let py_ann_q = ["pass", "word: str = \"", "demo", "val\""].concat();
    let or_q = ["const token = getToken() || \"", "demo", "val\";"].concat();
    let tern_q = ["const token = cond ? x : \"", "demo", "val\";"].concat();
    let dec_q = [
        "const token = await decode(\"",
        "abcd1234",
        "efgh5678",
        "ijkl9012",
        "\");",
    ]
    .concat();
    // Call expressions do not hide quoted values or keys.
    let akia = ["AKIA", "IOSFODNN7", "EXAMPLE"].concat();
    let value = ["hunter", "2", "hunter", "2"].concat();
    for case in [
        format!("password: wrap(\"{value}\")"),
        format!("password: z.string().default(\"{value}\")"),
        format!("password: {akia}"),
        format!("password: z.string().default({akia})"),
        format!("password: wrap(x).then({akia})"),
        format!("password: z.string().min({value})"),
        format!("password: z.string().{value}"),
        ["PASS", "WORD=", "z.string().min(8)"].concat(),
    ] {
        assert!(secret(&case), "expected rejected: {case}");
    }
    for case in [
        sk.as_str(),
        ghp.as_str(),
        gho.as_str(),
        ghu.as_str(),
        ghs.as_str(),
        ghr.as_str(),
        pat.as_str(),
        bearer.as_str(),
        q_pw.as_str(),
        q_tok.as_str(),
        q_sec.as_str(),
        q_key.as_str(),
        env_pw.as_str(),
        env_tok.as_str(),
        env_key.as_str(),
        ambig.as_str(),
        db_env.as_str(),
        db_q.as_str(),
        acc_q.as_str(),
        auth_q.as_str(),
        multi_semi.as_str(),
        multi_obj.as_str(),
        json_q.as_str(),
        fn_def_q.as_str(),
        py_ann_q.as_str(),
        or_q.as_str(),
        tern_q.as_str(),
        dec_q.as_str(),
    ] {
        assert!(secret(case), "expected rejected: {case}");
    }
}
#[test]
fn ai_auth_error_classification() {
    for msg in ["author not found", "authored by", "authoritative source"] {
        assert_eq!(
            classify_error(msg),
            "unverified",
            "should not classify as auth: {msg}"
        );
    }
    for msg in [
        "auth failed",
        "authentication required",
        "401 unauthorized",
        "please login",
        "not logged out",
        "sign in required",
    ] {
        assert_eq!(
            classify_error(msg),
            "auth",
            "should classify as auth: {msg}"
        );
    }
    for msg in ["quota exceeded", "HTTP 429", "rate limit hit"] {
        assert_eq!(
            classify_error(msg),
            "quota",
            "should classify as quota: {msg}"
        );
    }
}
