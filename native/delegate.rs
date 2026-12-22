//! Delegate jobs: run a configured AI CLI on a task, review it, keep a record.
use super::*;
use std::collections::BTreeMap;
use std::io::Read;

const MAX_RESULT_CHARS: usize = 4000;
const MAX_DIFF_BYTES: usize = 24_000;
const MAX_FILE_BYTES: u64 = 1_000_000;
const MAX_PROMPT_BYTES: usize = 200_000;
/// How long a queued background job may take to report its process.
const START_GRACE_MS: u64 = 30_000;
const CLAIM: &str = "Iris Arc ran no tests; the summary is the worker's own claim.";

// ---------------------------------------------------------------- request

pub struct Request {
    mode: String,
    to: String,
    previous: String,
    background: bool,
    no_review: bool,
    timeout: u64,
    rounds: Option<u64>,
    prompt: String,
}

/// Parse flags and read the prompt. Runs before the repository is opened so
/// that a relative --prompt-file means what the caller typed.
pub fn request(a: &Args) -> Result<Request> {
    let mut positional = vec![];
    let mut i = 1;
    while i < a.0.len() {
        match a.0[i].as_str() {
            "--to" | "--mode" | "--timeout" | "--rounds" | "--continue" | "--prompt-file"
            | "--repo" | "--host" | "--agent" => {
                ensure!(i + 1 < a.0.len(), "Missing value for {}", a.0[i]);
                i += 1;
            }
            "--stdin" | "--background" | "--no-review" => {}
            x if x.starts_with("--") => bail!("Unknown delegate flag: {x}"),
            x => positional.push(x),
        }
        i += 1;
    }
    let sources =
        usize::from(a.has("--prompt-file")) + usize::from(a.has("--stdin")) + positional.len();
    ensure!(
        sources == 1,
        "Give the task once: \"<task>\", --prompt-file FILE or --stdin"
    );
    let prompt = if a.has("--prompt-file") {
        let file = a.opt("--prompt-file");
        let meta = fs::metadata(file).with_context(|| format!("Cannot read {file}"))?;
        ensure!(meta.len() <= MAX_PROMPT_BYTES as u64, "Prompt is too large");
        fs::read_to_string(file).with_context(|| format!("Cannot read {file}"))?
    } else if a.has("--stdin") {
        let mut text = String::new();
        std::io::stdin()
            .take(MAX_PROMPT_BYTES as u64 + 1)
            .read_to_string(&mut text)?;
        text
    } else {
        positional[0].to_owned()
    };
    let prompt = prompt.trim_start_matches('\u{feff}').trim().to_owned();
    ensure!(!prompt.is_empty(), "Prompt is empty");
    ensure!(prompt.len() <= MAX_PROMPT_BYTES, "Prompt is too large");
    ensure!(!secret(&prompt), "Prompt contains a secret");
    let mode = a.opt("--mode").to_owned();
    ensure!(
        matches!(mode.as_str(), "" | "implement" | "review" | "research"),
        "Invalid --mode: {mode}"
    );
    let timeout: u64 = a
        .val("--timeout", "30")
        .parse()
        .context("Invalid --timeout")?;
    ensure!(
        (1..=120).contains(&timeout),
        "--timeout must be 1 to 120 minutes"
    );
    let rounds = if a.has("--rounds") {
        let r: u64 = a.opt("--rounds").parse().context("Invalid --rounds")?;
        ensure!((1..=10).contains(&r), "--rounds must be 1 to 10");
        Some(r)
    } else {
        None
    };
    Ok(Request {
        mode,
        to: a.opt("--to").to_owned(),
        previous: a.opt("--continue").to_owned(),
        background: a.has("--background"),
        no_review: a.has("--no-review"),
        timeout,
        rounds,
        prompt,
    })
}

// ---------------------------------------------------------------- records

fn key(id: &str) -> String {
    format!("job:{id}")
}
fn cancel_key(id: &str) -> String {
    format!("cancel:job:{id}")
}
fn save(db: &Store, job: &V) -> Result<()> {
    db.put(&key(s(&job["id"])), job)
}
fn unfinished(job: &V) -> bool {
    matches!(s(&job["state"]), "queued" | "running")
}
pub fn is_job(db: &Store, id: &str) -> bool {
    !id.is_empty() && db.get(&key(id)).is_ok_and(|v| v.is_object())
}

/// A job whose process is gone is failed, never "running".
fn refresh(db: &Store, job: &mut V) -> Result<()> {
    let gone = |job: &V| {
        if n(&job["pid"]) > 0 {
            !active(n(&job["pid"]))
        } else {
            now().saturating_sub(n(&job["created"])) > START_GRACE_MS
        }
    };
    if !unfinished(job) || !gone(job) {
        return Ok(());
    }
    // It may have finished between the two reads.
    *job = db.get(&key(s(&job["id"])))?;
    if unfinished(job) && gone(job) {
        job["state"] = json!("failed");
        job["error"] = json!(if active(n(&job["workerPid"])) {
            "The job process exited unexpectedly and its worker may still be running. Run cancel to stop it."
        } else {
            "The job process exited unexpectedly. Check git status for partial changes."
        });
        job["pid"] = V::Null;
        save(db, job)?;
    }
    Ok(())
}

pub fn get_job(db: &Store, id: &str) -> Result<V> {
    let mut job = db.get(&key(id))?;
    ensure!(
        job.is_object() && Path::new(s(&job["root"])) == db.root,
        "No such job in this repository: {id}"
    );
    refresh(db, &mut job)?;
    Ok(job)
}

fn jobs(db: &Store) -> Result<Vec<V>> {
    let mut q = db
        .db
        .prepare("SELECT v FROM records WHERE k LIKE 'job:%' ORDER BY rowid")?;
    let rows = q
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut out = vec![];
    for row in rows {
        let mut job: V = serde_json::from_str(&row)?;
        if Path::new(s(&job["root"])) == db.root {
            refresh(db, &mut job)?;
            out.push(job);
        }
    }
    Ok(out)
}

pub fn list_jobs(db: &Store) -> Result<V> {
    Ok(json!(jobs(db)?
        .iter()
        .map(|j| json!({"id":j["id"],"state":j["state"],"mode":j["mode"],"host":j["host"],"created":j["created"],"task":clip(s(&j["task"]), 80)}))
        .collect::<Vec<_>>()))
}

pub fn wait_job(db: &Store, id: &str, timeout_ms: u64) -> Result<V> {
    let start = now();
    loop {
        let job = get_job(db, id)?;
        if !unfinished(&job) {
            return Ok(brief_job(&job));
        }
        if now().saturating_sub(start) >= timeout_ms {
            return Ok(json!({"state":"wait-timeout","id":id}));
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
}

pub fn cancel_job(db: &Store, id: &str) -> Result<V> {
    let mut job = get_job(db, id)?;
    if unfinished(&job) {
        // The job process watches this flag, kills its worker and records it.
        db.put(&cancel_key(id), &json!(true))?;
        let start = now();
        while unfinished(&job) && now().saturating_sub(start) < 5000 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            job = get_job(db, id)?;
        }
    }
    // Still running, or an orphaned worker of a dead job process.
    if active(n(&job["workerPid"])) {
        kill_tree(n(&job["workerPid"]));
    }
    if unfinished(&job) {
        if active(n(&job["pid"])) {
            kill_tree(n(&job["pid"]));
        }
        job["state"] = json!("cancelled");
        job["pid"] = V::Null;
        job["workerPid"] = V::Null;
        save(db, &job)?;
    }
    Ok(brief_job(&job))
}

fn clip(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_owned(),
    }
}

/// The bounded result returned to the calling agent.
pub fn brief_job(job: &V) -> V {
    // (summary, findings, finding text, files, review text)
    for limits in [(1200, 10, 300, 40, 800), (300, 3, 150, 10, 200)] {
        let v = shape(job, limits);
        if v.to_string().chars().count() <= MAX_RESULT_CHARS {
            return v;
        }
    }
    json!({"id":job["id"],"state":job["state"],"host":job["host"],"rounds":job["rounds"],"review":job["review"],"truncated":true,"details":format!("iris-arc job {}", s(&job["id"]))})
}

fn shape(
    job: &V,
    (summary, findings, message, files, text): (usize, usize, usize, usize, usize),
) -> V {
    let mut cut = false;
    let mut v = json!({"id":job["id"],"state":job["state"],"mode":job["mode"],"host":job["host"],"rounds":job["rounds"]});
    let mut short = |value: &str, max: usize| {
        cut |= value.chars().count() > max;
        clip(value, max)
    };
    for (k, max) in [("summary", summary), ("reviewText", text), ("error", 500)] {
        if let Some(value) = job[k].as_str() {
            v[k] = json!(short(value, max));
        }
    }
    if let Some(notes) = job["notes"].as_array().filter(|x| !x.is_empty()) {
        v["notes"] = json!(notes
            .iter()
            .take(4)
            .map(|x| short(s(x), 300))
            .collect::<Vec<_>>());
    }
    let found = list(&job["findings"]);
    if !job["review"].is_null() {
        v["review"] = job["review"].clone();
        v["findings"] = json!(found
            .iter()
            .take(findings)
            .map(|f| json!({"file":short(s(&f["file"]), 160),"line":f["line"].as_u64(),"severity":short(s(&f["severity"]), 20),"message":short(s(&f["message"]), message)}))
            .collect::<Vec<_>>());
    }
    if found.len() > findings {
        v["findingsTotal"] = json!(found.len());
    }
    for k in [
        "changed",
        "changedAlreadyDirty",
        "reviewedFiles",
        "violatedFiles",
    ] {
        let items = list(&job[k]);
        if k == "changed" || !items.is_empty() {
            v[k] = json!(items
                .iter()
                .take(files)
                .map(|x| short(s(x), 160))
                .collect::<Vec<_>>());
        }
        if items.len() > files {
            v[format!("{k}Total")] = json!(items.len());
        }
    }
    for k in [
        "reviewer",
        "tokens",
        "fallback",
        "session",
        "readOnlyViolation",
        "gitChanged",
    ] {
        if !job[k].is_null() {
            v[k] = job[k].clone();
        }
    }
    if job["state"] == "done" && job["mode"] == "implement" {
        v["tests"] = json!(CLAIM);
    }
    let totals = [
        "changedTotal",
        "findingsTotal",
        "changedAlreadyDirtyTotal",
        "reviewedFilesTotal",
        "violatedFilesTotal",
    ];
    if cut || totals.iter().any(|k| !v[*k].is_null()) {
        v["truncated"] = json!(true);
        v["details"] = json!(format!("iris-arc job {}", s(&job["id"])));
    }
    if !job["fullText"].is_null() {
        v["fullText"] = job["fullText"].clone();
    }
    v
}

// ---------------------------------------------------------------- roles

fn allowed(cfg: &V) -> Vec<String> {
    list(&cfg["allow"])
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect()
}

/// (host, model) from "host" or "host/model". A repository pin wins over the
/// setup config. A reviewer of "none" means the lead reviews.
fn role(db: &Store, cfg: &V, name: &str) -> Result<Option<(String, String)>> {
    let value = match meta::pin(db, name)? {
        Some(v) => Some(v),
        None => cfg["roles"][name].as_str().map(String::from),
    };
    Ok(value.map(|v| {
        let (host, model) = v.split_once('/').unwrap_or((&v, ""));
        (host.to_owned(), model.to_owned())
    }))
}

pub fn run(db: &Store, a: &Args, req: Request) -> Result<V> {
    ensure!(
        env::var_os("LOCAL_RESUME_ACTIVE").is_none(),
        "Nested delegation is refused: a worker may not delegate again"
    );
    let cfg = setup::load_config()?;
    let allow = allowed(&cfg);
    let previous = if req.previous.is_empty() {
        V::Null
    } else {
        let job = get_job(db, &req.previous)?;
        ensure!(!unfinished(&job), "That job is still running");
        job
    };
    let mode = if !req.mode.is_empty() {
        req.mode.clone()
    } else {
        previous["mode"].as_str().unwrap_or("implement").to_owned()
    };
    let chosen = match mode.as_str() {
        "implement" => role(db, &cfg, "implementer")?,
        "review" => role(db, &cfg, "reviewer")?,
        _ => match role(db, &cfg, "reviewer")?.filter(|r| r.0 != "none") {
            Some(x) => Some(x),
            None => role(db, &cfg, "implementer")?,
        },
    };
    let (host, model) = if !req.to.is_empty() {
        let model = chosen
            .filter(|c| c.0 == req.to)
            .map(|c| c.1)
            .unwrap_or_default();
        (req.to.clone(), model)
    } else if previous.is_object() {
        (
            s(&previous["host"]).to_owned(),
            s(&previous["model"]).to_owned(),
        )
    } else {
        chosen.context("No worker is configured. The user can run `iris-arc setup`.")?
    };
    if host == "none" {
        return Ok(
            json!({"state":"self","review":"skipped","message":"Setup says the lead reviews. Review the change yourself, or choose an agent with --to."}),
        );
    }
    ensure!(HOSTS.contains(&host.as_str()), "Invalid host: {host}");
    ensure!(
        allow.contains(&host),
        "Host '{host}' is not allowed. The user can allow it with `iris-arc setup --allow {}`.",
        [allow.clone(), vec![host.clone()]].concat().join(",")
    );
    let caller = active_agent(a)?;
    if req.to.is_empty() && !previous.is_object() && caller == host {
        return Ok(if mode == "implement" {
            json!({"state":"self","host":host,"message":"You are the configured implementer. Do the work yourself, then run `iris-arc delegate --mode review --stdin`."})
        } else {
            json!({"state":"self","host":host,"review":"skipped","message":"You are the configured reviewer. No second session was started; do this yourself, or choose another agent with --to."})
        });
    }
    ensure!(find_host(&host).is_some(), "{host} is not installed");
    let lead = cfg["roles"]["lead"].as_str().unwrap_or(&caller).to_owned();
    let task = if previous.is_object() {
        format!("{}\n\nFollow-up:\n{}", s(&previous["task"]), req.prompt)
    } else {
        req.prompt.clone()
    };
    let session = if previous["host"] == host.as_str() {
        previous["session"].clone()
    } else {
        V::Null
    };
    let id = uid();
    let mut job = json!({
        "id": id, "root": db.root, "mode": mode, "host": host, "model": model,
        "caller": caller, "lead": lead, "task": task,
        "maxRounds": req.rounds.or_else(|| cfg["maxRounds"].as_u64()).unwrap_or(2),
        "timeoutMinutes": req.timeout, "noReview": req.no_review, "state": "queued",
        "rounds": 0, "created": now(), "session": session,
        "previous": previous["id"], "previousChanged": previous["changed"],
    });
    {
        // Two callers must not both pass the "no other implement job" check.
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(db.dir.join("jobs.lock"))?;
        fs2::FileExt::lock_exclusive(&lock)?;
        if mode == "implement" {
            if let Some(other) = jobs(db)?
                .iter()
                .find(|j| j["mode"] == "implement" && (unfinished(j) || active(n(&j["workerPid"]))))
            {
                bail!(
                    "Another implement job is active in this repository: {}",
                    s(&other["id"])
                );
            }
        }
        if !req.background {
            job["pid"] = json!(std::process::id());
        }
        save(db, &job)?;
    }
    if !req.background {
        run_job(db, &mut job)?;
        return Ok(brief_job(&job));
    }
    let mut child = process(env::current_exe()?);
    child
        .args(["__job", &id])
        .current_dir(&db.root)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    own_group(&mut child);
    let mut child = child.spawn()?;
    for _ in 0..200 {
        job = db.get(&key(&id))?;
        if job["state"] != "queued" {
            break;
        }
        if child.try_wait()?.is_some() {
            job = db.get(&key(&id))?;
            if job["state"] == "queued" {
                job["state"] = json!("failed");
                job["error"] = json!("The background job did not start");
                save(db, &job)?;
            }
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Ok(brief_job(&job))
}

/// Entry point of the detached background process.
pub fn run_queued(db: &Store, id: &str) -> Result<V> {
    let mut job = get_job(db, id)?;
    ensure!(job["state"] == "queued", "Job is not queued");
    run_job(db, &mut job)?;
    Ok(V::Null)
}

fn run_job(db: &Store, job: &mut V) -> Result<()> {
    job["state"] = json!("running");
    job["pid"] = json!(std::process::id());
    job["notes"] = json!([]);
    job["changed"] = json!([]);
    job["tokens"] = json!({});
    save(db, job)?;
    if let Err(e) = execute(db, job) {
        job["state"] = json!("failed");
        job["error"] = json!(e.to_string());
    }
    job["pid"] = V::Null;
    job["workerPid"] = V::Null;
    save(db, job)
}

fn note(job: &mut V, text: impl Into<String>) {
    let mut notes = list(&job["notes"]);
    notes.push(json!(text.into()));
    job["notes"] = json!(notes);
}

// ---------------------------------------------------------------- snapshots

fn git_bytes(args: &[&str]) -> Result<Vec<u8>> {
    let r = process("git")
        .arg("--no-optional-locks")
        .args(args)
        .output()?;
    ensure!(r.status.success(), "Git could not read the worktree");
    Ok(r.stdout)
}

/// Worktree, index and HEAD before a run. Nothing here is ever written back.
struct Snapshot {
    files: BTreeMap<String, String>,
    blobs: BTreeMap<String, String>,
    head: String,
    index: String,
    dirty: Vec<String>,
    /// Copies of files that already differed from HEAD or the index.
    saved: BTreeMap<String, Vec<u8>>,
}

fn file_hashes() -> Result<BTreeMap<String, String>> {
    use sha2::{Digest, Sha256};
    let mut map = BTreeMap::new();
    let names = git(&[
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
    ])?;
    for f in names.split('\0').filter(|f| !f.is_empty()) {
        let Ok(meta) = fs::symlink_metadata(f) else {
            continue;
        };
        if meta.is_symlink() {
            map.insert(
                f.into(),
                hash(fs::read_link(f)?.to_string_lossy().as_bytes()),
            );
        } else if meta.is_file() {
            let mut digest = Sha256::new();
            std::io::copy(&mut fs::File::open(f)?, &mut digest)?;
            map.insert(f.into(), format!("{:x}", digest.finalize()));
        }
    }
    Ok(map)
}

fn dirty_files() -> Result<Vec<String>> {
    let status = git(&["status", "--porcelain=v1", "-z", "--untracked-files=all"])?;
    let mut parts = status.split('\0').filter(|x| !x.is_empty());
    let mut out = vec![];
    while let Some(entry) = parts.next() {
        let (Some(code), Some(path)) = (entry.get(..2), entry.get(3..)) else {
            continue;
        };
        out.push(path.to_owned());
        if code.contains(['R', 'C']) {
            out.extend(parts.next().map(String::from));
        }
    }
    Ok(out)
}

fn git_state() -> Result<(String, String)> {
    let head = git(&["rev-parse", "--verify", "-q", "HEAD"]).unwrap_or_default();
    Ok((head, git(&["ls-files", "-s", "-z"])?))
}

fn small_file(f: &str) -> Option<Vec<u8>> {
    let meta = fs::symlink_metadata(f).ok()?;
    (meta.is_file() && meta.len() <= MAX_FILE_BYTES)
        .then(|| fs::read(f).ok())
        .flatten()
}

impl Snapshot {
    fn take() -> Result<Self> {
        let files = file_hashes()?;
        let (head, index) = git_state()?;
        let blobs = index
            .split('\0')
            .filter_map(|line| {
                let (info, path) = line.split_once('\t')?;
                Some((path.to_owned(), info.split(' ').nth(1)?.to_owned()))
            })
            .collect();
        let dirty = dirty_files()?;
        let saved = dirty
            .iter()
            .filter(|f| !sensitive(f))
            .filter_map(|f| Some((f.clone(), small_file(f)?)))
            .collect();
        Ok(Self {
            files,
            blobs,
            head,
            index,
            dirty,
            saved,
        })
    }
    /// Files whose content differs now, including ones that were already dirty.
    fn changed(&self) -> Result<Vec<String>> {
        let after = file_hashes()?;
        let mut changed: Vec<String> = after
            .iter()
            .filter(|(k, v)| self.files.get(*k) != Some(*v))
            .map(|(k, _)| k.clone())
            .chain(
                self.files
                    .keys()
                    .filter(|k| !after.contains_key(*k))
                    .cloned(),
            )
            .collect();
        changed.sort();
        Ok(changed)
    }
    fn git_moved(&self) -> Result<bool> {
        let (head, index) = git_state()?;
        Ok(head != self.head || index != self.index)
    }
    /// Content before the run; None means it cannot be reconstructed.
    fn before(&self, f: &str) -> Option<Vec<u8>> {
        if !self.files.contains_key(f) {
            Some(vec![])
        } else if self.dirty.iter().any(|d| d == f) {
            self.saved.get(f).cloned()
        } else {
            let sha = self.blobs.get(f)?;
            git_bytes(&["cat-file", "--filters", &format!("--path={f}"), sha]).ok()
        }
    }
}

/// Bounded unified diff of the given files against their earlier content.
/// Sensitive, binary and very large files are named but not included.
fn diff_of(files: &[String], before: impl Fn(&str) -> Option<Vec<u8>>) -> Result<String> {
    let tmp = tempfile::tempdir()?;
    let mut all = String::new();
    for f in files {
        if all.len() >= MAX_DIFF_BYTES {
            break;
        }
        let pair = (!sensitive(f))
            .then(|| {
                let old = String::from_utf8(before(f)?).ok()?;
                let new = if fs::symlink_metadata(f).is_ok() {
                    String::from_utf8(small_file(f)?).ok()?
                } else {
                    String::new()
                };
                (old.len() as u64 <= MAX_FILE_BYTES).then_some((old, new))
            })
            .flatten();
        let part = pair.and_then(|(old, new)| {
            for (side, body) in [("a", old), ("b", new)] {
                let path = tmp.path().join(side).join(f);
                fs::create_dir_all(path.parent()?).ok()?;
                fs::write(path, body).ok()?;
            }
            let out = process("git")
                .current_dir(tmp.path())
                .args(["diff", "--no-index", "--no-ext-diff", "--no-prefix", "--"])
                .args([format!("a/{f}"), format!("b/{f}")])
                .output()
                .ok()?;
            // Exit code 1 only means the two sides differ.
            matches!(out.status.code(), Some(0 | 1))
                .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
        });
        match part.filter(|p| !secret(p)) {
            Some(part) => all.push_str(&part),
            None => all.push_str(&format!("[diff of {f} not included]\n")),
        }
    }
    if all.len() > MAX_DIFF_BYTES {
        let mut end = MAX_DIFF_BYTES;
        while !all.is_char_boundary(end) {
            end -= 1;
        }
        all.truncate(end);
        all.push_str("\n... [diff truncated]\n");
    }
    Ok(all)
}

// ---------------------------------------------------------------- host calls

fn session_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.:".contains(&c))
}

struct Call<'a> {
    host: &'a str,
    model: &'a str,
    readonly: bool,
    session: Option<&'a str>,
    prompt: &'a str,
    label: String,
}

/// Headless agy ends the whole run without an answer when it asks for a
/// terminal command it may not run, so it is told not to ask.
fn access_note(call: &Call, access: &str) -> &'static str {
    if call.host == "agy" && (call.readonly || access != "full") {
        "\n\nIn this run terminal commands are denied, and asking for one ends the run without an answer. This overrides any earlier instruction to run tests. Use only file reading, search and, if editing is allowed, file editing tools. List tests as not run."
    } else {
        ""
    }
}

/// Command line for one headless run. No user text is ever an argument.
fn build_command(call: &Call, access: &str, repo: &Path, minutes: u64) -> Command {
    let mut cmd = host_command(call.host);
    cmd.env("LOCAL_RESUME_ACTIVE", "1").current_dir(repo);
    // The worker must not look like the calling agent's own session.
    for marker in [
        "CLAUDECODE",
        "CLAUDE_CODE_ENTRYPOINT",
        "CODEX_THREAD_ID",
        "ANTIGRAVITY_AGENT",
    ] {
        cmd.env_remove(marker);
    }
    let full = access == "full" && !call.readonly;
    let sandbox = if call.readonly {
        "read-only"
    } else {
        "workspace-write"
    };
    let model = |cmd: &mut Command, flag: &str| {
        if !call.model.is_empty() {
            cmd.args([flag, call.model]);
        }
    };
    match call.host {
        "claude" => {
            cmd.args(["-p", "--output-format", "stream-json", "--verbose"]);
            if full {
                cmd.arg("--dangerously-skip-permissions");
            } else {
                let mode = if call.readonly { "plan" } else { "acceptEdits" };
                cmd.args(["--permission-mode", mode]);
            }
            model(&mut cmd, "--model");
            if let Some(id) = call.session {
                cmd.args(["--resume", id]);
            }
        }
        "codex" => {
            cmd.arg("exec");
            if let Some(id) = call.session {
                // `exec resume` accepts neither -C nor -s.
                cmd.args(["resume", "--json"]);
                if full {
                    cmd.arg("--dangerously-bypass-approvals-and-sandbox");
                } else {
                    cmd.args(["-c", &format!("sandbox_mode={sandbox}")]);
                }
                model(&mut cmd, "-m");
                cmd.args([id, "-"]);
            } else {
                cmd.args(["--json", "-C"]).arg(repo);
                if full {
                    cmd.arg("--dangerously-bypass-approvals-and-sandbox");
                } else {
                    cmd.args(["-s", sandbox]);
                }
                model(&mut cmd, "-m");
                cmd.arg("-");
            }
        }
        _ => {
            cmd.args(["--output-format", "stream-json", "--print-timeout"])
                .arg(format!("{minutes}m"))
                .arg("--add-dir")
                .arg(repo);
            if let Some(id) = call.session {
                cmd.args(["--conversation", id]);
            }
            if call.readonly {
                cmd.args(["--mode", "plan", "--sandbox"]);
            } else if full {
                cmd.arg("--dangerously-skip-permissions");
            } else {
                cmd.args(["--mode", "accept-edits", "--sandbox"]);
            }
            model(&mut cmd, "--model");
        }
    }
    cmd
}

#[derive(Default)]
struct Stream {
    reply: String,
    session: Option<String>,
    usage: V,
    error: Option<String>,
    completed: bool,
}

/// Final text, session id and usage from a host's JSON lines.
fn parse_stream(host: &str, out: &str) -> Stream {
    let mut r = Stream::default();
    let mut extra = String::new();
    let text = |v: &V| {
        v.as_str()
            .filter(|x| !x.is_empty())
            .map(String::from)
            .or_else(|| v["message"].as_str().map(String::from))
    };
    for e in out
        .lines()
        .filter_map(|l| serde_json::from_str::<V>(l.trim()).ok())
    {
        let body = e["event"].as_str().map(|name| &e[name]);
        for source in std::iter::once(&e).chain(body) {
            for k in ["session_id", "thread_id", "conversation_id"] {
                if let Some(id) = source[k].as_str().filter(|x| session_ok(x)) {
                    r.session = Some(id.to_owned());
                }
            }
        }
        match host {
            "claude" => match s(&e["type"]) {
                "assistant" => {
                    for block in list(&e["message"]["content"]) {
                        if block["type"] == "text" {
                            r.reply = s(&block["text"]).to_owned();
                        }
                    }
                }
                "result" => {
                    r.completed = true;
                    r.usage = e["usage"].clone();
                    if e["is_error"] == true || s(&e["subtype"]).starts_with("error") {
                        r.error = Some(
                            text(&e["result"])
                                .or_else(|| text(&e["error"]))
                                .or_else(|| e["errors"].as_array().map(|_| e["errors"].to_string()))
                                .unwrap_or_else(|| "claude reported an error".into()),
                        );
                    } else if let Some(reply) = e["result"].as_str() {
                        r.reply = reply.to_owned();
                    }
                }
                "error" => {
                    r.error = Some(
                        text(&e["error"])
                            .or_else(|| text(&e["message"]))
                            .unwrap_or_else(|| "claude stream error".into()),
                    )
                }
                _ => {}
            },
            "codex" => match s(&e["type"]) {
                "turn.completed" => {
                    r.completed = true;
                    r.usage = e["usage"].clone();
                }
                "turn.failed" => {
                    r.completed = true;
                    r.error = Some(text(&e["error"]).unwrap_or_else(|| "codex turn failed".into()));
                }
                "error" => extra = text(&e["message"]).unwrap_or_default(),
                _ => {
                    if e["item"]["type"] == "agent_message" {
                        r.reply = s(&e["item"]["text"]).to_owned();
                    }
                }
            },
            _ => {
                if e["event"] == "step_update" && e["step_update"]["step_type"] == "agent_response"
                {
                    extra.push_str(s(&e["step_update"]["text_delta"]));
                } else if e["event"] == "result" && e["result"].is_object() {
                    let result = &e["result"];
                    r.completed = true;
                    r.usage = if result["stats"].is_object() {
                        result["stats"].clone()
                    } else {
                        result["usage"].clone()
                    };
                    r.reply = s(&result["response"]).to_owned();
                    let stopped = matches!(
                        s(&result["finished_reason"]),
                        "print_timeout" | "interrupted" | "error"
                    );
                    if result["status"] == "ERROR" || !result["error"].is_null() || stopped {
                        r.error = Some(text(&result["error"]).unwrap_or_else(|| {
                            format!("agy stopped: {}", s(&result["finished_reason"]))
                        }));
                    } else if r.reply.is_empty() && !list(&result["denied_actions"]).is_empty() {
                        let denied: Vec<String> = list(&result["denied_actions"])
                            .iter()
                            .map(|x| s(&x["action"]).to_owned())
                            .collect();
                        r.error = Some(format!(
                            "agy ended without an answer after an action its access does not allow: {}",
                            denied.join(", ")
                        ));
                    }
                }
            }
        }
    }
    if host == "codex" {
        // A bare "error" event only counts when the turn never ended.
        if !r.completed && !extra.is_empty() {
            r.error = Some(extra);
        }
    } else if r.reply.is_empty() {
        r.reply = extra;
    }
    r
}

/// Quota and auth are read from error channels only, never from the worker's text.
fn failure_kind(error: &str) -> &'static str {
    let lower = error.to_lowercase();
    if ["usage limit", "hit your limit", "resource_exhausted"]
        .iter()
        .any(|x| lower.contains(x))
    {
        "quota"
    } else {
        classify_error(error)
    }
}

enum Outcome {
    Reply(String),
    Failed { kind: &'static str, error: String },
    Cancelled,
    TimedOut,
}

struct Runner<'a> {
    db: &'a Store,
    cfg: V,
    id: String,
    deadline: u64,
}

impl Runner<'_> {
    fn cancelled(&self) -> bool {
        self.db.get(&cancel_key(&self.id)).is_ok_and(|x| x == true)
    }
    fn call(&self, job: &mut V, call: Call) -> Result<(Outcome, Option<String>)> {
        if self.cancelled() {
            return Ok((Outcome::Cancelled, None));
        }
        let left = self.deadline.saturating_sub(now());
        if left == 0 {
            return Ok((Outcome::TimedOut, None));
        }
        let dir = self.db.dir.join("jobs").join(&self.id);
        fs::create_dir_all(&dir)?;
        let out = dir.join(format!("{}.jsonl", call.label));
        let err = dir.join(format!("{}.err", call.label));
        let access = self.cfg["access"][call.host]
            .as_str()
            .unwrap_or("workspace");
        let mut cmd = build_command(&call, access, &self.db.root, left.div_ceil(60_000));
        let exit = run_logged(
            &mut cmd,
            &format!("{}{}", call.prompt, access_note(&call, access)),
            left.div_ceil(1000),
            || self.cancelled(),
            fs::File::create(&out)?,
            fs::File::create(&err)?,
            |pid| {
                job["workerPid"] = json!(pid);
                save(self.db, job)
            },
        );
        job["workerPid"] = V::Null;
        save(self.db, job)?;
        let exit = exit?;
        let stream = parse_stream(call.host, &String::from_utf8_lossy(&fs::read(&out)?));
        let used = &mut job["tokens"][call.host];
        let total = match (super::tokens(&stream.usage), used.as_u64()) {
            (Some(count), Some(total)) => json!(total.saturating_add(count)),
            (Some(count), None) if used.is_null() => json!(count),
            _ => json!("unknown"),
        };
        *used = total;
        let outcome = match exit {
            Exit::Cancelled => Outcome::Cancelled,
            Exit::TimedOut => Outcome::TimedOut,
            Exit::Code(code)
                if code == 0
                    && stream.error.is_none()
                    && stream.completed
                    && !stream.reply.is_empty() =>
            {
                Outcome::Reply(stream.reply)
            }
            Exit::Code(code) => {
                let stderr = String::from_utf8_lossy(&fs::read(&err)?).into_owned();
                let reported = stream.error.clone().unwrap_or_default();
                let kind = if code != 0 || stream.error.is_some() {
                    failure_kind(&format!("{reported}\n{stderr}"))
                } else {
                    "unverified"
                };
                let detail = if !reported.is_empty() {
                    reported
                } else if code != 0 {
                    format!("exit code {code}: {}", clip(stderr.trim(), 200))
                } else {
                    "the output ended without a final answer".into()
                };
                let detail = if secret(&detail) {
                    "details withheld: they look like they contain a secret".into()
                } else {
                    clip(&detail, 400)
                };
                Outcome::Failed {
                    kind,
                    error: format!("{} failed ({kind}): {detail}", call.host),
                }
            }
        };
        Ok((outcome, stream.session))
    }
    /// The next allowed, installed host that is not the calling agent.
    fn fallback(&self, current: &str, caller: &str) -> Option<String> {
        allowed(&self.cfg)
            .into_iter()
            .find(|h| h != current && h != caller && find_host(h).is_some())
    }
    fn keep(&self, job: &mut V, reply: &str) -> Result<()> {
        let text = if secret(reply) {
            "[reply withheld: it looks like it contains a secret]"
        } else {
            reply
        };
        let path = self.db.dir.join("jobs").join(&self.id).join("summary.txt");
        fs::write(&path, text)?;
        job["summary"] = json!(text);
        job["fullText"] = json!(path);
        Ok(())
    }
}

// ---------------------------------------------------------------- prompts

fn names(files: &[String]) -> String {
    if files.is_empty() {
        return "(none)".into();
    }
    let mut text = files
        .iter()
        .take(60)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if files.len() > 60 {
        text += &format!(" and {} more (see git status)", files.len() - 60);
    }
    text
}

fn worker_prompt(job: &V, readonly: bool, dirty: &[String]) -> String {
    let mut prompt = format!("Task:\n{}\n\n", s(&job["task"]));
    if !dirty.is_empty() {
        prompt += &format!(
            "These files already had uncommitted changes before this run. Those changes are user-owned: never revert, discard or overwrite them: {}\n\n",
            names(dirty)
        );
    }
    let earlier: Vec<String> = list(&job["previousChanged"])
        .iter()
        .map(|x| s(x).to_owned())
        .collect();
    if !earlier.is_empty() {
        prompt += &format!(
            "Files changed by the earlier run of this task: {}\n\n",
            names(&earlier)
        );
    }
    prompt += &format!(
        "Rules:\n- Follow AGENTS.md and CLAUDE.md if present.\n- {}\n- {}\n- Do not commit, push or change git config unless the task text asks for it.\n- Do not call iris-arc.\n\nEnd with a short summary: what you changed or found, the tests you ran with their results, and anything not verified.",
        worker_rules(),
        if readonly {
            "This is read-only work: do not create, edit or delete files."
        } else {
            "Make the changes in this repository and run the relevant tests."
        }
    );
    prompt
}

fn review_prompt(task: &str, files: &[String], diff: &str) -> String {
    format!(
        "Review this change. This is read-only work: do not edit files. You may read repository files.\n\nTask:\n{task}\n\nChanged files:\n{}\n\nDiff (may be partial):\n{diff}\n\n{}\nReply with JSON only: {{\"approved\":true|false,\"findings\":[{{\"file\":\"path\",\"line\":1,\"severity\":\"high|medium|low\",\"message\":\"...\"}}]}}",
        names(files),
        worker_rules()
    )
}

/// (approved, findings). Anything ambiguous is None, never approval.
fn parse_verdict(raw: &str) -> Option<(bool, V)> {
    let parse = |text: &str| {
        let v: V = serde_json::from_str(text.trim()).ok()?;
        let approved = v["approved"].as_bool()?;
        Some((approved, json!(list(&v["findings"]))))
    };
    if let Some(found) = parse(raw) {
        return Some(found);
    }
    let fenced: Vec<_> = raw
        .split("```")
        .skip(1)
        .step_by(2)
        .filter_map(|block| parse(block.strip_prefix("json").unwrap_or(block)))
        .collect();
    let first = fenced.first()?.clone();
    fenced.iter().all(|x| x.0 == first.0).then_some(first)
}

/// Record a verdict. Returns whether the reviewer approved.
fn verdict(job: &mut V, reply: &str) -> bool {
    match parse_verdict(reply) {
        Some((approved, findings)) => {
            job["review"] = json!(if approved {
                "approved"
            } else {
                "changes-requested"
            });
            job["findings"] = if secret(&findings.to_string()) {
                json!([{"message":"Findings withheld: they look like they contain a secret"}])
            } else {
                findings
            };
            job["reviewText"] = V::Null;
            approved
        }
        None => {
            job["review"] = json!("unparsed");
            job["findings"] = json!([]);
            job["reviewText"] = json!(if secret(reply) {
                "[withheld]".into()
            } else {
                clip(reply, 800)
            });
            false
        }
    }
}

fn stop(job: &mut V, outcome: &Outcome) {
    match outcome {
        Outcome::Cancelled => job["state"] = json!("cancelled"),
        Outcome::TimedOut => {
            job["state"] = json!("timeout");
            job["error"] = json!("The job reached its --timeout");
        }
        Outcome::Failed { error, .. } => {
            job["state"] = json!("failed");
            job["error"] = json!(error);
        }
        Outcome::Reply(_) => {}
    }
}

// ---------------------------------------------------------------- execution

fn execute(db: &Store, job: &mut V) -> Result<()> {
    let runner = Runner {
        db,
        cfg: setup::load_config()?,
        id: s(&job["id"]).to_owned(),
        deadline: now() + n(&job["timeoutMinutes"]) * 60_000,
    };
    let before = Snapshot::take()?;
    if job["mode"] == "implement" {
        implement(&runner, job, &before)
    } else {
        read_only(&runner, job, &before)
    }
}

/// Review and research runs: one call, then prove nothing changed.
fn read_only(runner: &Runner, job: &mut V, before: &Snapshot) -> Result<()> {
    let review = job["mode"] == "review";
    let mut host = s(&job["host"]).to_owned();
    let mut model = s(&job["model"]).to_owned();
    let mut session = job["session"].as_str().map(String::from);
    let prompt = if review {
        let head = before.head.clone();
        let diff = diff_of(&before.dirty, |f| {
            // A file that is not in HEAD is new: its earlier content is empty.
            if head.is_empty() {
                return Some(vec![]);
            }
            Some(git_bytes(&["cat-file", "--filters", &format!("{head}:{f}")]).unwrap_or_default())
        })?;
        job["reviewedFiles"] = json!(before.dirty);
        review_prompt(s(&job["task"]), &before.dirty, &diff)
    } else {
        worker_prompt(job, true, &before.dirty)
    };
    loop {
        let (outcome, id) = runner.call(
            job,
            Call {
                host: &host,
                model: &model,
                readonly: true,
                session: session.as_deref(),
                prompt: &prompt,
                label: format!("{}-{host}", s(&job["mode"])),
            },
        )?;
        session = id.or(session);
        job["session"] = json!(session);
        let changed = before.changed()?;
        let moved = before.git_moved()?;
        if let Outcome::Failed { kind, .. } = outcome {
            if matches!(kind, "quota" | "auth")
                && changed.is_empty()
                && !moved
                && job["fallback"].is_null()
            {
                if let Some(next) = runner.fallback(&host, s(&job["caller"])) {
                    job["fallback"] = json!({"from":host,"to":next,"reason":kind});
                    job["host"] = json!(next);
                    host = next;
                    model.clear();
                    session = None;
                    continue;
                }
            }
        }
        job["rounds"] = json!(1);
        match &outcome {
            Outcome::Reply(reply) => {
                runner.keep(job, reply)?;
                job["state"] = json!(if !review || verdict(job, reply) {
                    "done"
                } else {
                    "needs-attention"
                });
            }
            other => stop(job, other),
        }
        if !changed.is_empty() || moved {
            violation(job, changed, moved);
        }
        return Ok(());
    }
}

fn violation(job: &mut V, files: Vec<String>, moved: bool) {
    job["readOnlyViolation"] = json!(true);
    job["violatedFiles"] = json!(files);
    if moved {
        job["gitChanged"] = json!(true);
    }
    if job["state"] == "done" || job["state"] == "running" {
        job["state"] = json!("needs-attention");
    }
    note(job, "WARNING: files, HEAD or the index changed during a read-only run. Nothing was reverted; check git status.");
}

fn implement(runner: &Runner, job: &mut V, before: &Snapshot) -> Result<()> {
    let mut host = s(&job["host"]).to_owned();
    let mut model = s(&job["model"]).to_owned();
    let mut session = job["session"].as_str().map(String::from);
    let mut prompt = worker_prompt(job, false, &before.dirty);
    let max = n(&job["maxRounds"]).max(1);
    let mut round = 1;
    loop {
        job["rounds"] = json!(round);
        let (outcome, id) = runner.call(
            job,
            Call {
                host: &host,
                model: &model,
                readonly: false,
                session: session.as_deref(),
                prompt: &prompt,
                label: format!("worker-{round}-{host}"),
            },
        )?;
        session = id.or(session);
        job["session"] = json!(session);
        // Also after a failure, timeout or cancel: report what is on disk.
        let changed = before.changed()?;
        let moved = before.git_moved()?;
        job["changed"] = json!(changed);
        job["changedAlreadyDirty"] = json!(changed
            .iter()
            .filter(|f| before.dirty.contains(f))
            .collect::<Vec<_>>());
        if moved {
            job["gitChanged"] = json!(true);
        }
        let reply = match outcome {
            Outcome::Reply(reply) => reply,
            other => {
                if let Outcome::Failed { kind, .. } = other {
                    if matches!(kind, "quota" | "auth")
                        && changed.is_empty()
                        && !moved
                        && job["fallback"].is_null()
                    {
                        if let Some(next) = runner.fallback(&host, s(&job["caller"])) {
                            job["fallback"] = json!({"from":host,"to":next,"reason":kind});
                            job["host"] = json!(next);
                            host = next;
                            model.clear();
                            session = None;
                            continue;
                        }
                    }
                }
                stop(job, &other);
                if !changed.is_empty() {
                    note(job, "Files were changed before the run stopped. Nothing was reverted and no other host was tried.");
                }
                return Ok(());
            }
        };
        runner.keep(job, &reply)?;
        if moved {
            note(
                job,
                "HEAD or the Git index changed during the run. Check git log and git status.",
            );
        }
        if changed.is_empty() {
            job["state"] = json!("needs-attention");
            let access = runner.cfg["access"][&host].as_str().unwrap_or("workspace");
            if access == "workspace" {
                note(job, format!("The worker changed no files. If workspace access blocked it, the user may choose `iris-arc setup --access {host}=full`; Iris Arc never does this on its own."));
            } else {
                note(job, "The worker changed no files.");
            }
            return Ok(());
        }
        let finished = if moved { "needs-attention" } else { "done" };
        if job["noReview"] == true {
            job["review"] = json!("skipped");
            job["state"] = json!(finished);
            return Ok(());
        }
        let reviewer = role(runner.db, &runner.cfg, "reviewer")?.filter(|(r, _)| {
            r != &host && allowed(&runner.cfg).contains(r) && find_host(r).is_some()
        });
        let Some((reviewer, review_model)) = reviewer else {
            job["review"] = json!("skipped");
            job["state"] = json!(finished);
            note(job, "No separate reviewer: the lead must review.");
            return Ok(());
        };
        job["reviewer"] = json!(reviewer);
        let diff = diff_of(&changed, |f| before.before(f))?;
        let review = review_prompt(s(&job["task"]), &changed, &diff);
        let guard = Snapshot::take()?;
        let (outcome, _) = runner.call(
            job,
            Call {
                host: &reviewer,
                model: &review_model,
                readonly: true,
                session: None,
                prompt: &review,
                label: format!("review-{round}-{reviewer}"),
            },
        )?;
        let touched = guard.changed()?;
        let reviewer_moved = guard.git_moved()?;
        job["state"] = json!("needs-attention");
        let approved = match &outcome {
            Outcome::Reply(reply) => verdict(job, reply),
            other => {
                job["review"] = json!("unavailable");
                job["findings"] = json!([]);
                if let Outcome::Failed { error, .. } = other {
                    note(job, format!("Review did not run: {error}"));
                } else {
                    stop(job, other);
                }
                false
            }
        };
        if !touched.is_empty() || reviewer_moved {
            violation(job, touched, reviewer_moved);
            return Ok(());
        }
        if approved {
            job["state"] = json!(finished);
            return Ok(());
        }
        if job["review"] != "changes-requested" {
            return Ok(());
        }
        if round >= max {
            note(
                job,
                "The reviewer still requests changes after the last round.",
            );
            return Ok(());
        }
        if session.is_none() {
            note(
                job,
                "The worker reported no session id, so the findings were not sent back.",
            );
            return Ok(());
        }
        job["state"] = json!("running");
        prompt = format!(
            "The reviewer requested changes (round {round} of {max}). Fix these findings and run the relevant tests. The earlier rules still apply. End with a short summary.\n{}\n\nTask:\n{}",
            job["findings"],
            s(&job["task"])
        );
        round += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agy_denied_command_is_reported() {
        let denied = r#"{"event":"result","result":{"status":"SUCCESS","response":"","denied_actions":[{"action":"command"}]}}"#;
        let r = parse_stream("agy", denied);
        assert!(r.error.unwrap().ends_with("does not allow: command"));
        // A denial that did not stop the answer is not an error.
        let answered = denied.replace(r#""response":"""#, r#""response":"ok""#);
        let r = parse_stream("agy", &answered);
        assert!(r.error.is_none() && r.reply == "ok");
    }

    #[test]
    fn agy_is_told_when_commands_are_denied() {
        let call = |host, readonly| Call {
            host,
            model: "",
            readonly,
            session: None,
            prompt: "",
            label: String::new(),
        };
        assert!(!access_note(&call("agy", true), "full").is_empty());
        assert!(!access_note(&call("agy", false), "workspace").is_empty());
        assert!(access_note(&call("agy", false), "full").is_empty());
        assert!(access_note(&call("codex", true), "workspace").is_empty());
    }
}
