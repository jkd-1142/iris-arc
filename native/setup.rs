//! `iris-arc setup`: the person chooses who may be called, the roles, the access
//! and where the delegation skill goes. Choices are decided first and written
//! only after confirmation.
use super::*;
use std::collections::BTreeMap;
use std::io::{BufRead, IsTerminal, Write};

pub const SKILL_MARKER: &str = "<!-- iris-arc-managed: skill-v1 -->";

pub const SKILL_CONTENT: &str = r#"---
name: iris-arc
description: Hand an agreed code change, review or research task to another AI CLI (Claude Code, Codex, Antigravity) with Iris Arc. Use once a change is agreed, or for requests such as "have codex fix it", "ask agy", "do it", "đưa cho agy", "giao cho codex", "sửa đi", "làm đi". Not for questions, discussion or planning.
---
<!-- iris-arc-managed: skill-v1 -->
# Iris Arc delegation

## When not to use
- Questions, discussion, brainstorming and planning stay in this chat.
- A trivial edit of a line or two may be done directly.

## How to run
- Once a code change is agreed, delegate it without waiting to be asked.
- Write a self-contained task (goal, files, constraints, how to check it) with your file-writing tool to a UTF-8 file in a temp directory or outside the repository, so it does not show up as a change. The worker cannot see this chat.
- Run `iris-arc delegate --prompt-file FILE`. Do not pipe the task through the shell: it can damage non-English letters.
- If the user names an agent, pass `--to claude`, `--to codex` or `--to agy`.
- For review or research only, add `--mode review` or `--mode research`.
- If this app limits how long a command may run, add `--background`, then run `iris-arc wait --id ID` until the state is no longer `wait-timeout`.

## After it returns
- `"state": "self"`: do the work directly, then run `iris-arc delegate --mode review --prompt-file FILE`. If that also returns `self`, review it yourself.
- Otherwise read the result, inspect `git diff` and run the relevant tests yourself before reporting.
- A worker's test results are its own claim. A `review` of `skipped`, `unparsed`, `unavailable` or `approved-partial` is not approval; check the files in `notShown` yourself.
- Follow up on the same work with `iris-arc delegate --continue ID "what to change"`.
- Never commit or push unless the user asked. Never revert files you did not change.
- Never widen access: `iris-arc setup --access HOST=full` is only the user's decision.
- If `iris-arc` is missing or fails, say so. Do not hide it.
"#;

// ---------------------------------------------------------------- files

pub fn config_path() -> Result<PathBuf> {
    Ok(user_home()?.join(".iris-arc").join("config.json"))
}

pub fn skill_path(host: &str) -> Result<PathBuf> {
    let rel = match host {
        "claude" => ".claude/skills",
        "codex" => ".agents/skills",
        "agy" => ".gemini/config/skills",
        _ => bail!("Invalid host: {host}"),
    };
    Ok(user_home()?.join(rel).join("iris-arc").join("SKILL.md"))
}

/// No component below the home directory may be a symlink or junction.
fn unlinked(path: &Path) -> Result<bool> {
    let home = user_home()?;
    Ok(path
        .ancestors()
        .take_while(|p| *p != home)
        .all(|p| !p.symlink_metadata().is_ok_and(|m| m.is_symlink())))
}

fn managed(text: &str) -> bool {
    text.lines().any(|line| line.trim() == SKILL_MARKER)
}

pub fn skill_installed(host: &str) -> bool {
    skill_path(host).is_ok_and(|path| {
        unlinked(&path).unwrap_or(false) && fs::read_to_string(path).is_ok_and(|t| managed(&t))
    })
}

pub fn default_config() -> V {
    json!({
        "roles": {},
        "allow": [],
        "access": {"claude": "workspace", "codex": "workspace", "agy": "workspace"},
        "maxRounds": 2
    })
}

fn config_text() -> Result<Option<String>> {
    let path = config_path()?;
    ensure!(
        unlinked(&path)?,
        "Refusing to follow a symlink: {}",
        path.display()
    );
    if path.symlink_metadata().is_err() {
        return Ok(None);
    }
    Ok(Some(fs::read_to_string(&path).with_context(|| {
        format!("Cannot read {}", path.display())
    })?))
}

fn parse_config(text: &str) -> Result<V> {
    let cfg: V =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).context("Invalid config JSON")?;
    validate(&cfg)?;
    Ok(cfg)
}

pub fn load_config() -> Result<V> {
    match config_text()? {
        Some(text) => parse_config(&text),
        None => Ok(default_config()),
    }
}

/// Unknown keys are kept; known keys must be valid.
fn validate(cfg: &V) -> Result<()> {
    ensure!(cfg.is_object(), "Config must be a JSON object");
    let pin = regex::Regex::new(r"^(claude|codex|agy)(/[a-zA-Z0-9_.][a-zA-Z0-9_.-]*)?$")?;
    if !cfg["roles"].is_null() {
        for (k, v) in cfg["roles"]
            .as_object()
            .context("roles must be an object")?
        {
            ensure!(
                ROLES.contains(&k.as_str())
                    && (pin.is_match(s(v)) || k == "reviewer" && v == "none"),
                "Invalid role in config: {k}"
            );
        }
    }
    for list_key in ["allow", "skills"] {
        if !cfg[list_key].is_null() {
            for item in cfg[list_key]
                .as_array()
                .with_context(|| format!("{list_key} must be an array"))?
            {
                ensure!(
                    HOSTS.contains(&s(item)),
                    "Invalid host in {list_key}: {item}"
                );
            }
        }
    }
    if !cfg["access"].is_null() {
        for (k, v) in cfg["access"]
            .as_object()
            .context("access must be an object")?
        {
            ensure!(
                HOSTS.contains(&k.as_str()) && matches!(s(v), "workspace" | "full"),
                "Invalid access for {k}: expected workspace or full"
            );
        }
    }
    if !cfg["maxRounds"].is_null() {
        ensure!(
            cfg["maxRounds"]
                .as_u64()
                .is_some_and(|r| (1..=10).contains(&r)),
            "maxRounds must be 1 to 10"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------- choices

/// What is known before asking anything.
struct Current {
    detected: Vec<String>,
    /// Stored config, or an empty object on first setup.
    cfg: V,
    /// The agent this command runs inside, or empty.
    caller: String,
}

#[derive(Clone, Debug, Default)]
struct Choices {
    /// None: nothing stored or given, and nothing detected.
    allow: Option<Vec<String>>,
    /// None: the agent the person has open.
    lead: Option<String>,
    implementer: Option<String>,
    /// "none": the lead reviews.
    reviewer: Option<String>,
    access: BTreeMap<String, String>,
    skills: Option<Vec<String>>,
}

impl Choices {
    fn allowed(&self) -> Vec<String> {
        self.allow.clone().unwrap_or_default()
    }
}

fn texts(v: &V) -> Vec<String> {
    list(v).iter().map(|x| s(x).to_owned()).collect()
}

fn hosts_flag(a: &Args, flag: &str) -> Result<Vec<String>> {
    let mut out: Vec<String> = vec![];
    for h in split(a.opt(flag)) {
        if h == "none" {
            continue;
        }
        ensure!(HOSTS.contains(&h), "Invalid host in {flag}: {h}");
        if !out.iter().any(|x| x == h) {
            out.push(h.to_owned());
        }
    }
    Ok(out)
}

/// Stored values, replaced by any flags.
fn initial(current: &Current, a: &Args) -> Result<Choices> {
    let cfg = &current.cfg;
    let mut c = Choices {
        allow: cfg["allow"].is_array().then(|| texts(&cfg["allow"])),
        lead: cfg["roles"]["lead"].as_str().map(String::from),
        implementer: cfg["roles"]["implementer"].as_str().map(String::from),
        reviewer: cfg["roles"]["reviewer"].as_str().map(String::from),
        access: BTreeMap::new(),
        skills: cfg["skills"].is_array().then(|| texts(&cfg["skills"])),
    };
    for h in HOSTS {
        // "full" only comes from a stored choice or an explicit --access.
        let mode = cfg["access"][h].as_str().unwrap_or("workspace");
        c.access.insert(h.into(), mode.into());
    }
    if a.has("--allow") {
        c.allow = Some(hosts_flag(a, "--allow")?);
    } else if c.allow.is_none() && !current.detected.is_empty() {
        c.allow = Some(current.detected.clone());
    }
    if a.has("--skills") {
        c.skills = Some(hosts_flag(a, "--skills")?);
    }
    for (flag, slot, extra) in [
        ("--lead", &mut c.lead, "open"),
        ("--implementer", &mut c.implementer, ""),
        ("--reviewer", &mut c.reviewer, "none"),
    ] {
        if a.has(flag) {
            let value = a.opt(flag);
            ensure!(
                HOSTS.contains(&value) || !extra.is_empty() && value == extra,
                "Invalid value for {flag}: {value}"
            );
            *slot = (value != "open").then(|| value.to_owned());
        }
    }
    for pair in a.0.windows(2).filter(|p| p[0] == "--access") {
        let (h, mode) = pair[1]
            .split_once('=')
            .context("--access expects HOST=workspace|full")?;
        ensure!(
            HOSTS.contains(&h) && matches!(mode, "workspace" | "full"),
            "Invalid --access: {}",
            pair[1]
        );
        c.access.insert(h.into(), mode.into());
    }
    Ok(c)
}

fn host_of(value: &str) -> &str {
    value.split('/').next().unwrap_or("")
}

/// Allowed agents, with the one the person has open first.
fn preference(c: &Choices, caller: &str) -> Vec<String> {
    let mut order = c.allowed();
    order.sort_by_key(|h| h != caller);
    order
}

/// Prefer a different agent for each job; with one agent it does both.
fn default_implementer(c: &Choices, caller: &str) -> Option<String> {
    let order = preference(c, caller);
    order.get(1).or_else(|| order.first()).cloned()
}

fn default_reviewer(c: &Choices, caller: &str) -> Option<String> {
    let order = preference(c, caller);
    let implementer = c.implementer.as_deref().map(host_of);
    order
        .iter()
        .skip(2)
        .chain(order.first())
        .chain(order.get(1))
        .find(|h| Some(h.as_str()) != implementer)
        .or_else(|| order.first())
        .cloned()
}

fn default_skills(c: &Choices, current: &Current) -> Vec<String> {
    c.skills.clone().unwrap_or_else(|| {
        c.allowed()
            .into_iter()
            .filter(|h| current.detected.contains(h))
            .collect()
    })
}

/// Complete the choices without asking (--yes).
fn complete(current: &Current, a: &Args, mut c: Choices) -> Result<Choices> {
    let allow = c.allowed();
    let usable = |v: &str| v == "none" || allow.iter().any(|h| h == host_of(v));
    for (flag, value) in [
        ("--implementer", &c.implementer),
        ("--reviewer", &c.reviewer),
    ] {
        if let Some(v) = value.as_deref().filter(|_| a.has(flag)) {
            ensure!(usable(v), "{flag} {v} is not in the allowed list");
        }
    }
    if !c.implementer.as_deref().is_some_and(usable) {
        c.implementer = default_implementer(&c, &current.caller);
    }
    if !c.reviewer.as_deref().is_some_and(usable) {
        c.reviewer = default_reviewer(&c, &current.caller);
    }
    Ok(c)
}

// ---------------------------------------------------------------- language

/// key, English, Vietnamese. "{}" is filled in by the caller.
const TEXT: &[[&str; 3]] = &[
    ["title", "Iris Arc setup. Press Enter to keep the value in [brackets]; nothing is written until you confirm.", "Cài đặt Iris Arc. Bấm Enter để giữ giá trị trong [ngoặc]; chưa ghi gì cho tới khi bạn xác nhận."],
    ["found", "AI CLIs found on this computer: {}", "AI CLI tìm thấy trên máy này: {}"],
    ["nothing", "No AI CLI (claude, codex, agy) was found. Install one, then run: iris-arc setup", "Không tìm thấy AI CLI nào (claude, codex, agy). Hãy cài một CLI rồi chạy: iris-arc setup"],
    ["missing", "not found", "không tìm thấy"],
    ["allow", "Which agents may Iris Arc call? Calls use that account's quota.", "Iris Arc được phép gọi agent nào? Mỗi lần gọi sẽ dùng hạn mức của tài khoản đó."],
    ["lead", "Who is the lead (the agent that decides and checks the result)?", "Ai làm đầu não (agent quyết định và kiểm tra kết quả)?"],
    ["open", "the agent I have open", "agent tôi đang mở"],
    ["implementer", "Who writes the code (implementer)?", "Ai viết code (nhân viên thực thi)?"],
    ["reviewer", "Who reviews the change (reviewer)?", "Ai review thay đổi (reviewer)?"],
    ["none", "none: the lead reviews", "không ai: đầu não tự review"],
    ["access", "Access for {} when it writes code:", "Quyền của {} khi viết code:"],
    ["workspace", "workspace: may edit files in the repository", "workspace: được sửa file trong repo"],
    ["full", "full: it can run any command on this machine without asking, including outside the repo", "full: được chạy mọi lệnh trên máy này mà không hỏi, kể cả ngoài repo"],
    ["skills", "Which apps get the Iris Arc skill?", "Cài skill Iris Arc cho ứng dụng nào?"],
    ["number", "Number", "Chọn số"],
    ["numbers", "Numbers such as 1,3 (0 for none)", "Các số, ví dụ 1,3 (0 là không chọn)"],
    ["invalid", "Not a valid choice, try again.", "Lựa chọn không hợp lệ, hãy nhập lại."],
    ["summary", "Summary", "Tóm tắt"],
    ["s_allow", "May call: {}", "Được gọi: {}"],
    ["s_lead", "Lead: {}", "Đầu não: {}"],
    ["s_implementer", "Implementer: {}", "Thực thi: {}"],
    ["s_reviewer", "Reviewer: {}", "Review: {}"],
    ["s_access", "Access: {}", "Quyền: {}"],
    ["s_skills", "Skill in: {}", "Skill cho: {}"],
    ["write", "Write: {}", "Sẽ ghi: {}"],
    ["delete", "Remove: {}", "Sẽ xóa: {}"],
    ["kept", "Left alone (not created by Iris Arc): {}", "Giữ nguyên (không do Iris Arc tạo): {}"],
    ["unchanged", "Nothing needs to be written.", "Không có gì cần ghi."],
    ["confirm", "Apply these settings?", "Áp dụng cài đặt này?"],
    ["yes", "yes, write them", "đồng ý, ghi"],
    ["no", "no, cancel", "không, hủy"],
    ["cancelled", "Cancelled, nothing was written. Run `iris-arc setup` any time.", "Đã hủy, không ghi gì. Bạn có thể chạy `iris-arc setup` bất cứ lúc nào."],
    ["done", "Done. Agents Iris Arc may call: {}. Their calls use your quota.", "Xong. Agent Iris Arc được phép gọi: {}. Mỗi lần gọi dùng hạn mức của bạn."],
    ["restart", "Restart these apps to load the skill: {}", "Hãy khởi động lại để nạp skill: {}"],
    ["full_on", "Full (unrestricted) access is enabled for: {}", "Quyền full (không giới hạn) đang bật cho: {}"],
    ["full_off", "Workers have workspace access only. Unrestricted access is your choice: iris-arc setup --access HOST=full", "Worker chỉ có quyền workspace. Bật quyền không giới hạn là do bạn quyết định: iris-arc setup --access HOST=full"],
    ["undo", "To undo: iris-arc setup --remove", "Để gỡ: iris-arc setup --remove"],
    ["no_terminal", "No terminal, so nothing was written. Run `iris-arc setup` in a terminal, or accept the defaults with: {}", "Không có terminal nên chưa ghi gì. Hãy chạy `iris-arc setup` trong terminal, hoặc nhận giá trị mặc định bằng: {}"],
];

fn say(lang: usize, key: &str, value: &str) -> String {
    TEXT.iter()
        .find(|row| row[0] == key)
        .map_or(key, |row| row[lang])
        .replace("{}", value)
}

#[cfg(windows)]
fn system_vietnamese() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // Primary language id 0x2a is Vietnamese.
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x2a }
}
#[cfg(not(windows))]
fn system_vietnamese() -> bool {
    false
}

/// Column in TEXT: 1 English, 2 Vietnamese.
fn language(a: &Args) -> Result<usize> {
    if a.has("--lang") {
        return match a.opt("--lang") {
            "en" => Ok(1),
            "vi" => Ok(2),
            x => bail!("--lang expects en or vi, not '{x}'"),
        };
    }
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| env::var(k).ok().filter(|v| !v.is_empty()));
    let vietnamese = match locale {
        Some(v) => v.starts_with("vi"),
        None => system_vietnamese(),
    };
    Ok(if vietnamese { 2 } else { 1 })
}

// ---------------------------------------------------------------- wizard

struct Terminal<'a> {
    input: &'a mut dyn BufRead,
    out: &'a mut dyn Write,
    lang: usize,
}

impl Terminal<'_> {
    fn line(&mut self, text: &str) -> Result<()> {
        writeln!(self.out, "{text}")?;
        Ok(())
    }
    /// Numbered choice. Returns None at end of input.
    fn choose(
        &mut self,
        question: &str,
        options: &[String],
        default: &[usize],
        multi: bool,
    ) -> Result<Option<Vec<usize>>> {
        self.line(&format!("\n{question}"))?;
        for (i, option) in options.iter().enumerate() {
            self.line(&format!("  {}) {option}", i + 1))?;
        }
        let shown = if default.is_empty() {
            "0".to_owned()
        } else {
            default
                .iter()
                .map(|i| (i + 1).to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        let hint = say(self.lang, if multi { "numbers" } else { "number" }, "");
        loop {
            write!(self.out, "{hint} [{shown}]: ")?;
            self.out.flush()?;
            let mut answer = String::new();
            if self.input.read_line(&mut answer)? == 0 {
                return Ok(None);
            }
            let answer = answer.trim_start_matches('\u{feff}').trim();
            if answer.is_empty() {
                return Ok(Some(default.to_vec()));
            }
            if multi && answer == "0" {
                return Ok(Some(vec![]));
            }
            let mut picked = vec![];
            let valid = answer.split([',', ' ']).filter(|x| !x.is_empty()).all(|x| {
                match x.parse::<usize>() {
                    Ok(i) if (1..=options.len()).contains(&i) => {
                        if !picked.contains(&(i - 1)) {
                            picked.push(i - 1)
                        }
                        true
                    }
                    _ => false,
                }
            });
            if valid && !picked.is_empty() && (multi || picked.len() == 1) {
                return Ok(Some(picked));
            }
            let invalid = say(self.lang, "invalid", "");
            self.line(&invalid)?;
        }
    }
    /// One value from a list of (stored value, shown text).
    fn one(
        &mut self,
        question: &str,
        options: &[(String, String)],
        current: Option<&str>,
    ) -> Result<Option<String>> {
        let at = options
            .iter()
            .position(|o| Some(o.0.as_str()) == current.map(host_of))
            .unwrap_or(0);
        let shown: Vec<String> = options.iter().map(|o| o.1.clone()).collect();
        Ok(self.choose(question, &shown, &[at], false)?.map(|picked| {
            let value = options[picked[0]].0.clone();
            // Keep a stored "host/model" when the same host stays chosen.
            match current {
                Some(old) if host_of(old) == value => old.to_owned(),
                _ => value,
            }
        }))
    }
    fn many(
        &mut self,
        question: &str,
        current: &Current,
        offered: &[String],
        selected: &[String],
    ) -> Result<Option<Vec<String>>> {
        let shown: Vec<String> = offered
            .iter()
            .map(|h| label(self.lang, current, h))
            .collect();
        let default: Vec<usize> = (0..offered.len())
            .filter(|i| selected.contains(&offered[*i]))
            .collect();
        Ok(self
            .choose(question, &shown, &default, true)?
            .map(|picked| picked.iter().map(|i| offered[*i].clone()).collect()))
    }
}

fn label(lang: usize, current: &Current, host: &str) -> String {
    if current.detected.iter().any(|h| h == host) {
        host.to_owned()
    } else {
        format!("{host} ({})", say(lang, "missing", ""))
    }
}

/// Ask every question. None means end of input or a declined confirmation.
fn wizard(
    current: &Current,
    mut c: Choices,
    term: &mut Terminal,
    preview: impl Fn(&Choices) -> Result<Vec<String>>,
) -> Result<Option<Choices>> {
    let lang = term.lang;
    let t = |key: &str| say(lang, key, "");
    // Offered: what is installed, plus earlier choices that are not found now.
    let offered = |extra: &[String]| -> Vec<String> {
        HOSTS
            .into_iter()
            .map(String::from)
            .filter(|h| current.detected.contains(h) || extra.contains(h))
            .collect()
    };
    term.line(&t("title"))?;
    term.line(&say(lang, "found", &current.detected.join(", ")))?;
    let selected = c.allowed();
    let Some(allow) = term.many(&t("allow"), current, &offered(&selected), &selected)? else {
        return Ok(None);
    };
    c.allow = Some(allow.clone());
    let agents: Vec<(String, String)> = allow
        .iter()
        .map(|h| (h.clone(), label(lang, current, h)))
        .collect();
    if !agents.is_empty() {
        let mut leads = vec![("open".to_owned(), t("open"))];
        leads.extend(agents.clone());
        let Some(lead) = term.one(&t("lead"), &leads, c.lead.as_deref().or(Some("open")))? else {
            return Ok(None);
        };
        c.lead = (lead != "open").then_some(lead);

        let usable = |v: &str| v == "none" || allow.iter().any(|h| h == host_of(v));
        if !c.implementer.as_deref().is_some_and(usable) {
            c.implementer = default_implementer(&c, &current.caller);
        }
        let Some(implementer) = term.one(&t("implementer"), &agents, c.implementer.as_deref())?
        else {
            return Ok(None);
        };
        c.implementer = Some(implementer);
        if !c.reviewer.as_deref().is_some_and(usable) {
            c.reviewer = default_reviewer(&c, &current.caller);
        }
        let mut reviewers = agents.clone();
        reviewers.push(("none".to_owned(), t("none")));
        let Some(reviewer) = term.one(&t("reviewer"), &reviewers, c.reviewer.as_deref())? else {
            return Ok(None);
        };
        c.reviewer = Some(reviewer);

        let modes = [
            ("workspace".to_owned(), t("workspace")),
            ("full".to_owned(), t("full")),
        ];
        for h in &allow {
            let now = c.access.get(h).cloned();
            let Some(mode) = term.one(&say(lang, "access", h), &modes, now.as_deref())? else {
                return Ok(None);
            };
            c.access.insert(h.clone(), mode);
        }
    }
    let selected = default_skills(&c, current);
    let mut apps = offered(&selected);
    for h in &allow {
        if !apps.contains(h) {
            apps.push(h.clone());
        }
    }
    let Some(skills) = term.many(&t("skills"), current, &apps, &selected)? else {
        return Ok(None);
    };
    c.skills = Some(skills);

    term.line(&format!("\n{}", t("summary")))?;
    for line in preview(&c)? {
        term.line(&format!("  {line}"))?;
    }
    let answers = [("yes".to_owned(), t("yes")), ("no".to_owned(), t("no"))];
    let confirmed = term.one(&t("confirm"), &answers, Some("yes"))?;
    Ok((confirmed.as_deref() == Some("yes")).then_some(c))
}

// ---------------------------------------------------------------- plan

struct Plan {
    cfg: V,
    /// (path, new text, previous text)
    writes: Vec<(PathBuf, String, Option<String>)>,
    removes: Vec<PathBuf>,
    skipped: Vec<PathBuf>,
    restart: Vec<String>,
}

fn plan(current: &Current, old: Option<&str>, c: &Choices) -> Result<Plan> {
    let mut cfg = current.cfg.clone();
    if !cfg["roles"].is_object() {
        cfg["roles"] = json!({});
    }
    if let Some(allow) = &c.allow {
        cfg["allow"] = json!(allow);
    }
    let roles = cfg["roles"].as_object_mut().context("roles")?;
    for (name, value) in [
        ("lead", &c.lead),
        ("implementer", &c.implementer),
        ("reviewer", &c.reviewer),
    ] {
        match value {
            Some(v) => {
                roles.insert(name.into(), json!(v));
            }
            None => {
                roles.remove(name);
            }
        }
    }
    cfg["access"] = json!(c.access);
    let skills = default_skills(c, current);
    // With nothing detected and nothing chosen, leave it open for the next run.
    if c.allow.is_some() || c.skills.is_some() {
        cfg["skills"] = json!(skills);
    }
    if cfg["maxRounds"].is_null() {
        cfg["maxRounds"] = json!(2);
    }
    validate(&cfg)?;

    let mut p = Plan {
        cfg: cfg.clone(),
        writes: vec![],
        removes: vec![],
        skipped: vec![],
        restart: vec![],
    };
    let text = serde_json::to_string_pretty(&cfg)? + "\n";
    if old != Some(text.as_str()) {
        p.writes.push((config_path()?, text, old.map(String::from)));
    }
    for h in HOSTS {
        let path = skill_path(h)?;
        let exists = path.symlink_metadata().is_ok();
        let ours = skill_installed(h);
        if !skills.iter().any(|x| x == h) {
            // Deselected: remove only our own file.
            if ours {
                p.removes.push(path);
                p.restart.push(h.into());
            }
            continue;
        }
        if !unlinked(&path)? || exists && !ours {
            p.skipped.push(path);
            continue;
        }
        let present = if exists {
            Some(fs::read_to_string(&path)?)
        } else {
            None
        };
        if present.as_deref() != Some(SKILL_CONTENT) {
            p.writes.push((path, SKILL_CONTENT.into(), present));
            p.restart.push(h.into());
        }
    }
    Ok(p)
}

fn paths<'a>(items: impl IntoIterator<Item = &'a PathBuf>) -> String {
    items
        .into_iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn preview(lang: usize, p: &Plan) -> Vec<String> {
    let cfg = &p.cfg;
    let joined = |v: &V| {
        let items = texts(v);
        if items.is_empty() {
            "-".to_owned()
        } else {
            items.join(", ")
        }
    };
    let role = |name: &str, unset: &str| match cfg["roles"][name].as_str() {
        Some("none") => say(lang, "none", ""),
        Some(v) => v.to_owned(),
        None => unset.to_owned(),
    };
    let access = texts(&cfg["allow"])
        .iter()
        .map(|h| format!("{h}={}", s(&cfg["access"][h])))
        .collect::<Vec<_>>()
        .join(", ");
    let mut lines = vec![
        say(lang, "s_allow", &joined(&cfg["allow"])),
        say(lang, "s_lead", &role("lead", &say(lang, "open", ""))),
        say(lang, "s_implementer", &role("implementer", "-")),
        say(lang, "s_reviewer", &role("reviewer", "-")),
        say(lang, "s_access", &access),
        say(lang, "s_skills", &joined(&cfg["skills"])),
    ];
    for (path, _, _) in &p.writes {
        lines.push(say(lang, "write", &path.display().to_string()));
    }
    for path in &p.removes {
        lines.push(say(lang, "delete", &path.display().to_string()));
    }
    if !p.skipped.is_empty() {
        lines.push(say(lang, "kept", &paths(&p.skipped)));
    }
    if p.writes.is_empty() && p.removes.is_empty() {
        lines.push(say(lang, "unchanged", ""));
    }
    lines
}

fn apply(current: &Current, p: Plan) -> Result<V> {
    for (path, text, old) in &p.writes {
        atomic(path, text, old.as_deref())?;
    }
    for path in &p.removes {
        fs::remove_file(path)?;
        if let Some(dir) = path.parent() {
            // Fails and stays when the person added other files.
            let _ = fs::remove_dir(dir);
        }
    }
    let cfg = &p.cfg;
    Ok(json!({
        "state": "configured",
        "configPath": config_path()?,
        "detected": current.detected,
        "roles": cfg["roles"],
        "allow": cfg["allow"],
        "access": cfg["access"],
        "skills": cfg["skills"],
        "maxRounds": cfg["maxRounds"],
        "files": p.writes.iter().map(|w| &w.0).collect::<Vec<_>>(),
        "removed": p.removes,
        "skipped": p.skipped,
        "restartRequired": p.restart,
    }))
}

fn closing(lang: usize, v: &V) -> Vec<String> {
    let allow = texts(&v["allow"]);
    let mut lines = vec![say(
        lang,
        "done",
        &if allow.is_empty() {
            "-".to_owned()
        } else {
            allow.join(", ")
        },
    )];
    let full: Vec<String> = allow
        .into_iter()
        .filter(|h| v["access"][h.as_str()] == "full")
        .collect();
    lines.push(if full.is_empty() {
        say(lang, "full_off", "")
    } else {
        say(lang, "full_on", &full.join(", "))
    });
    let restart = texts(&v["restartRequired"]);
    if !restart.is_empty() {
        lines.push(say(lang, "restart", &restart.join(", ")));
    }
    lines.push(say(lang, "undo", ""));
    lines
}

// ---------------------------------------------------------------- command

fn check_flags(a: &Args) -> Result<()> {
    let mut i = 1;
    while i < a.0.len() {
        match a.0[i].as_str() {
            "--lead" | "--implementer" | "--reviewer" | "--allow" | "--access" | "--skills"
            | "--lang" | "--host" | "--agent" | "--repo" => {
                ensure!(i + 1 < a.0.len(), "Missing value for {}", a.0[i]);
                i += 1;
            }
            "--show" | "--remove" | "--yes" => {}
            x => bail!("Unknown setup argument: {x}"),
        }
        i += 1;
    }
    Ok(())
}

fn detect() -> Vec<String> {
    HOSTS
        .into_iter()
        .filter(|h| find_host(h).is_some())
        .map(String::from)
        .collect()
}

fn remove() -> Result<V> {
    let (mut removed, mut skipped, mut restart) = (vec![], vec![], vec![]);
    for h in HOSTS {
        let path = skill_path(h)?;
        if path.symlink_metadata().is_err() {
            continue;
        }
        if !skill_installed(h) {
            skipped.push(path);
            continue;
        }
        fs::remove_file(&path)?;
        if let Some(dir) = path.parent() {
            let _ = fs::remove_dir(dir);
        }
        removed.push(path);
        restart.push(h);
    }
    let cfg = config_path()?;
    if let Ok(meta) = cfg.symlink_metadata() {
        if meta.is_file() && unlinked(&cfg)? {
            fs::remove_file(&cfg)?;
            if let Some(dir) = cfg.parent() {
                let _ = fs::remove_dir(dir);
            }
            removed.push(cfg);
        } else {
            skipped.push(cfg);
        }
    }
    Ok(json!({"state":"removed","removed":removed,"skipped":skipped,"restartRequired":restart}))
}

pub fn run(a: &Args) -> Result<V> {
    check_flags(a)?;
    let lang = language(a)?;
    let detected = detect();
    if a.has("--show") {
        let cfg = load_config()?;
        return Ok(
            json!({"configPath":config_path()?,"detected":detected,"roles":cfg["roles"],"allow":cfg["allow"],"access":cfg["access"],"skills":cfg["skills"],"maxRounds":cfg["maxRounds"]}),
        );
    }
    // A delegated worker must not be able to widen its own permissions.
    ensure!(
        env::var_os("LOCAL_RESUME_ACTIVE").is_none(),
        "Setup is refused inside a delegated worker"
    );
    if a.has("--remove") {
        return remove();
    }

    let old = config_text()?;
    let current = Current {
        detected,
        cfg: match &old {
            Some(text) => parse_config(text)?,
            None => json!({}),
        },
        caller: active_agent(a)?,
    };
    let start = initial(&current, a)?;
    let make = |c: &Choices| plan(&current, old.as_deref(), c);
    let choices = if a.has("--yes") {
        complete(&current, a, start)?
    } else if std::io::stdin().is_terminal() && std::io::stderr().is_terminal() {
        if current.detected.is_empty() && start.allowed().is_empty() {
            eprintln!("{}", say(lang, "nothing", ""));
            return Ok(json!({"state":"cancelled","files":[]}));
        }
        let (stdin, mut stderr) = (std::io::stdin(), std::io::stderr());
        let mut input = stdin.lock();
        let mut term = Terminal {
            input: &mut input,
            out: &mut stderr,
            lang,
        };
        match wizard(&current, start, &mut term, |c| Ok(preview(lang, &make(c)?)))? {
            Some(c) => c,
            None => {
                eprintln!("\n{}", say(lang, "cancelled", ""));
                return Ok(json!({"state":"cancelled","files":[]}));
            }
        }
    } else {
        let mut command = vec!["iris-arc".to_owned()];
        command.extend(a.0.iter().cloned());
        command.push("--yes".into());
        let message = say(lang, "no_terminal", &command.join(" "));
        eprintln!("{message}");
        bail!("{message}")
    };
    let result = apply(&current, make(&choices)?)?;
    for line in closing(lang, &result) {
        eprintln!("{line}");
    }
    Ok(result)
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn current(detected: &[&str], cfg: V) -> Current {
        Current {
            detected: detected.iter().map(|h| h.to_string()).collect(),
            cfg,
            caller: String::new(),
        }
    }

    /// Run the wizard on scripted input. Writes nothing anywhere.
    fn ask(current: &Current, flags: &[&str], script: &str) -> (Option<Choices>, String) {
        let args = Args(flags.iter().map(|x| x.to_string()).collect());
        let start = initial(current, &args).unwrap();
        let mut input = std::io::Cursor::new(script.as_bytes().to_vec());
        let mut out = vec![];
        let mut term = Terminal {
            input: &mut input,
            out: &mut out,
            lang: 1,
        };
        let chosen = wizard(current, start, &mut term, |_| Ok(vec![])).unwrap();
        (chosen, String::from_utf8(out).unwrap())
    }

    const ENTER: &str = "\n\n\n\n\n\n\n\n\n";

    #[test]
    fn wizard_defaults() {
        let c = ask(&current(&["claude", "codex", "agy"], json!({})), &[], ENTER)
            .0
            .unwrap();
        assert_eq!(c.allowed(), ["claude", "codex", "agy"]);
        assert_eq!(c.lead, None);
        assert_eq!(c.implementer.as_deref(), Some("codex"));
        assert_eq!(c.reviewer.as_deref(), Some("agy"));
        assert!(c.access.values().all(|m| m == "workspace"));
        assert_eq!(c.skills.unwrap(), ["claude", "codex", "agy"]);
        // Nothing found: nothing is decided for a later run.
        let empty = current(&[], json!({}));
        let none = Args(vec![]);
        let c = complete(&empty, &none, initial(&empty, &none).unwrap()).unwrap();
        assert!(c.allow.is_none() && c.skills.is_none() && c.implementer.is_none());
        // One agent does every job.
        let one = ask(&current(&["codex"], json!({})), &[], ENTER).0.unwrap();
        assert_eq!(one.implementer.as_deref(), Some("codex"));
        assert_eq!(one.reviewer.as_deref(), Some("codex"));
    }

    #[test]
    fn wizard_custom_choices() {
        // allow, lead, implementer, reviewer=none, access x2, skills, confirm
        let script = "1,3\n2\n2\n3\n1\n2\n1\n1\n";
        let c = ask(
            &current(&["claude", "codex", "agy"], json!({})),
            &[],
            script,
        )
        .0
        .unwrap();
        assert_eq!(c.allowed(), ["claude", "agy"]);
        assert_eq!(c.lead.as_deref(), Some("claude"));
        assert_eq!(c.implementer.as_deref(), Some("agy"));
        assert_eq!(c.reviewer.as_deref(), Some("none"));
        assert_eq!(c.access["claude"], "workspace");
        assert_eq!(c.access["agy"], "full");
        assert_eq!(c.skills.unwrap(), ["claude"]);
    }

    #[test]
    fn wizard_asks_again_on_invalid_input() {
        let script = format!("9\nabc\n1\n\n1,1,2\n{ENTER}");
        let (c, out) = ask(&current(&["claude"], json!({})), &[], &script);
        assert_eq!(c.unwrap().allowed(), ["claude"]);
        assert_eq!(out.matches("Not a valid choice").count(), 3);
    }

    #[test]
    fn wizard_declined_or_ended_writes_nothing() {
        let found = current(&["claude"], json!({}));
        assert!(ask(&found, &[], "\n\n\n\n\n\n2\n").0.is_none());
        assert!(ask(&found, &[], "").0.is_none());
        assert!(ask(&found, &[], "\n\n\n").0.is_none());
        // Ending at the confirmation is not a yes.
        assert!(ask(&found, &[], "\n\n\n\n\n\n").0.is_none());
    }

    #[test]
    fn wizard_rerun_keeps_values() {
        let cfg = json!({
            "allow": ["claude", "agy"],
            "roles": {"lead": "agy", "implementer": "claude/opus", "reviewer": "none"},
            "access": {"claude": "full"},
            "skills": ["agy"]
        });
        let c = ask(&current(&["claude", "codex", "agy"], cfg), &[], ENTER)
            .0
            .unwrap();
        assert_eq!(c.allowed(), ["claude", "agy"]);
        assert_eq!(c.lead.as_deref(), Some("agy"));
        assert_eq!(c.implementer.as_deref(), Some("claude/opus"));
        assert_eq!(c.reviewer.as_deref(), Some("none"));
        assert_eq!(c.access["claude"], "full");
        assert_eq!(c.skills.unwrap(), ["agy"]);
    }

    #[test]
    fn full_access_only_by_explicit_choice() {
        let found = current(&["claude", "codex"], json!({}));
        let none = Args(vec![]);
        let yes = complete(&found, &none, initial(&found, &none).unwrap()).unwrap();
        assert!(yes.access.values().all(|m| m == "workspace"));
        let flag = Args(vec!["--access".into(), "codex=full".into()]);
        let yes = complete(&found, &flag, initial(&found, &flag).unwrap()).unwrap();
        assert_eq!(yes.access["codex"], "full");
        assert_eq!(yes.access["claude"], "workspace");
    }

    #[test]
    fn every_text_has_both_languages() {
        for row in TEXT {
            assert!(!row[1].is_empty() && !row[2].is_empty(), "{}", row[0]);
            assert_eq!(row[1].contains("{}"), row[2].contains("{}"), "{}", row[0]);
        }
    }
}
