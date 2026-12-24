use super::*;
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use unicode_normalization::UnicodeNormalization;
pub const HOSTS: [&str; 3] = ["claude", "codex", "agy"];
pub const ROLES: [&str; 5] = ["lead", "planner", "designer", "implementer", "reviewer"];
pub const POLICY: &str = include_str!("../src/skills/auto-complete/SKILL.md");
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn hash(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn uid() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    hash(format!(
        "{}-{}-{}",
        now(),
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ))[..24]
        .into()
}
pub fn s(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
pub fn n(v: &V) -> u64 {
    v.as_u64().unwrap_or_default()
}
pub fn list(v: &V) -> Vec<V> {
    v.as_array().cloned().unwrap_or_default()
}
pub fn split(x: &str) -> Vec<&str> {
    x.split(',')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .collect()
}
pub fn phrase(x: &str) -> bool {
    let a = x.nfc().collect::<String>().to_lowercase();
    let a = a.split_whitespace().collect::<Vec<_>>().join(" ");
    matches!(
        a.strip_suffix(['!', '.']).unwrap_or(&a),
        "继续" | "继续工作" | "resume" | "làm tiếp" | "làm típ" | "tiếp tục" | "continue"
    )
}
pub struct Args(pub Vec<String>);
impl Args {
    pub fn at(&self, i: usize) -> &str {
        self.0.get(i).map(String::as_str).unwrap_or("")
    }
    pub fn has(&self, key: &str) -> bool {
        self.0.iter().any(|a| a == key)
    }
    pub fn opt(&self, key: &str) -> &str {
        self.0
            .iter()
            .position(|a| a == key)
            .map(|i| self.at(i + 1))
            .unwrap_or("")
    }
    pub fn val<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        let v = self.opt(key);
        if v.is_empty() {
            default
        } else {
            v
        }
    }
    pub fn json(&self, key: &str) -> Result<V> {
        Ok(serde_json::from_str(self.val(key, "{}"))?)
    }
}
pub fn process(file: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(file);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}
pub fn capture(
    cmd: &mut Command,
    input: &str,
    timeout: u64,
    cancel: impl Fn() -> bool,
) -> Result<(i32, String, String)> {
    capture_child(cmd, input, timeout, cancel, false, |_| Ok(()))
}
/// Unix needs a separate process group so the whole tree can be killed.
pub fn own_group(_cmd: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        _cmd.process_group(0);
    }
}
pub enum Exit {
    Code(i32),
    Cancelled,
    TimedOut,
}
/// Feed stdin and wait. Cancellation and timeout kill the process tree.
fn wait_child(
    child: &mut std::process::Child,
    input: &str,
    timeout: u64,
    cancel: impl Fn() -> bool,
) -> Result<Exit> {
    let mut pipe = child.stdin.take().context("Missing stdin")?;
    let body = input.to_owned();
    std::thread::spawn(move || {
        let _ = pipe.write_all(body.as_bytes());
    });
    let start = Instant::now();
    loop {
        if let Some(exit) = child.try_wait()? {
            return Ok(Exit::Code(exit.code().unwrap_or(-1)));
        }
        let stopped = if cancel() {
            Some(Exit::Cancelled)
        } else if start.elapsed().as_secs() >= timeout {
            Some(Exit::TimedOut)
        } else {
            None
        };
        if let Some(stopped) = stopped {
            kill_tree(child.id().into());
            let _ = child.kill();
            let _ = child.wait();
            return Ok(stopped);
        }
        std::thread::sleep(Duration::from_millis(70))
    }
}
/// Like capture_child, but the complete output goes to files the caller keeps.
pub fn run_logged(
    cmd: &mut Command,
    input: &str,
    seconds: u64,
    cancel: impl Fn() -> bool,
    out: fs::File,
    err: fs::File,
    started: impl FnOnce(u32) -> Result<()>,
) -> Result<Exit> {
    own_group(cmd);
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err))
        .spawn()
        .context("Không mở được tiến trình")?;
    if let Err(e) = started(child.id()) {
        kill_tree(child.id().into());
        let _ = child.wait();
        return Err(e);
    }
    wait_child(&mut child, input, seconds, cancel)
}
pub fn capture_child(
    start_cmd: &mut Command,
    body: &str,
    seconds: u64,
    check: impl Fn() -> bool,
    durable: bool,
    started: impl FnOnce(u32) -> Result<()>,
) -> Result<(i32, String, String)> {
    let (cmd, input, timeout, cancel) = (start_cmd, body, seconds, check);
    own_group(cmd);
    let mut report = if durable {
        Some(tempfile::tempfile()?)
    } else {
        None
    };
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(if let Some(f) = &report {
            Stdio::from(f.try_clone()?)
        } else {
            Stdio::piped()
        })
        .stderr(if durable {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .spawn()
        .context("Không mở được tiến trình")?;
    if let Err(e) = started(child.id()) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(e);
    }
    fn drain(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut buf = vec![0; 16384];
            let mut data = Vec::new();
            while let Ok(len) = pipe.read(&mut buf) {
                if len == 0 {
                    break;
                }
                data.extend(&buf[..len]);
                if data.len() > 4_194_304 {
                    data.drain(..2_097_152);
                }
            }
            String::from_utf8_lossy(&data).to_string()
        })
    }
    let out = child.stdout.take().map(drain);
    let err = child.stderr.take().map(drain);
    let code = match wait_child(&mut child, input, timeout, cancel)? {
        Exit::Code(code) => code,
        _ => bail!("Đã hủy hoặc quá thời gian chờ"),
    };
    Ok((
        code,
        if let Some(f) = report.as_mut() {
            use std::io::{Seek, SeekFrom};
            let offset = f.metadata()?.len().saturating_sub(4194304);
            f.seek(SeekFrom::Start(offset))?;
            let mut b = Vec::new();
            f.take(4194304).read_to_end(&mut b)?;
            String::from_utf8_lossy(&b).into_owned()
        } else {
            out.unwrap().join().unwrap_or_default()
        },
        err.and_then(|h| h.join().ok()).unwrap_or_default(),
    ))
}
pub fn git(args: &[&str]) -> Result<String> {
    let r = process("git")
        .arg("--no-optional-locks")
        .args(args)
        .output()?;
    ensure!(r.status.success(), "Git không đọc được worktree");
    Ok(String::from_utf8(r.stdout)?
        .trim_end_matches(['\n', '\r'])
        .to_string())
}
pub fn normal(p: &Path) -> Result<PathBuf> {
    let p = p.canonicalize()?;
    #[cfg(windows)]
    if let Some(x) = p.to_string_lossy().strip_prefix(r"\\?\") {
        if !x.starts_with("UNC") {
            return Ok(PathBuf::from(x));
        }
    }
    Ok(p)
}
pub fn safe(file: &str) -> Result<PathBuf> {
    ensure!(
        !file.is_empty()
            && file.len() < 512
            && !file.contains(['\\', ':', '\0', '\n', '\r'])
            && !file.starts_with('-'),
        "Đường dẫn không hợp lệ"
    );
    let mut p = PathBuf::new();
    for part in file.split('/') {
        let lower = part.to_ascii_lowercase();
        ensure!(
            !part.is_empty()
                && !part.ends_with(['.', ' '])
                && !lower.starts_with(".env")
                && !matches!(
                    lower.as_str(),
                    ".git"
                        | "node_modules"
                        | ".codex"
                        | ".agents"
                        | ".claude"
                        | "credentials"
                        | "secrets"
                )
                && !lower.ends_with(".pem")
                && !lower.ends_with(".key"),
            "Đường dẫn bị chặn"
        );
        p.push(part);
        if let Ok(meta) = p.symlink_metadata() {
            ensure!(!meta.is_symlink(), "Không ghi qua liên kết")
        }
    }
    Ok(p)
}
pub fn read(file: &str) -> Result<String> {
    let p = safe(file)?;
    ensure!(p.metadata()?.len() < 2_000_000, "Tệp quá lớn");
    Ok(fs::read_to_string(p)?)
}
pub fn atomic(p: &Path, text: &str, old: Option<&str>) -> Result<()> {
    let parent = p
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(text.as_bytes())?;
    if let Some(previous) = old {
        let m = p.symlink_metadata()?;
        ensure!(
            m.is_file() && fs::read_to_string(p)? == previous,
            "Tệp đã thay đổi"
        );
        tmp.as_file_mut().set_permissions(m.permissions())?;
    }
    tmp.as_file().sync_all()?;
    if old.is_none() {
        tmp.persist_noclobber(p)?;
    } else {
        tmp.persist(p)?;
    }
    Ok(())
}
/// File names whose content is never read into a prompt.
pub fn sensitive(f: &str) -> bool {
    f.split('/')
        .any(|x| x.starts_with(".env") || x.starts_with("credentials") || x.starts_with("secrets"))
        || f.ends_with(".pem")
        || f.ends_with(".key")
}
pub fn files() -> Result<Vec<String>> {
    Ok(git(&[
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
    ])?
    .split('\0')
    .filter(|f| !f.is_empty() && !sensitive(f))
    .map(String::from)
    .collect())
}
pub fn snapshot() -> Result<V> {
    let st = git(&["status", "--porcelain=v2", "--branch"])?;
    let value = |k: &str| st.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("");
    let mut h = Sha256::new();
    h.update(b"[");
    for (i, f) in files()?.iter().enumerate() {
        let data = if fs::symlink_metadata(f).is_ok_and(|m| m.is_file()) {
            let mut d = Sha256::new();
            std::io::copy(&mut fs::File::open(f)?, &mut d)?;
            json!(format!("{:x}", d.finalize()))
        } else {
            V::Null
        };
        if i != 0 {
            h.update(b",")
        }
        h.update(serde_json::to_vec(&(f, data))?);
    }
    h.update(b"]");
    let head = value("# branch.oid ");
    let branch = value("# branch.head ");
    Ok(
        json!({"head":if head=="(initial)"{V::Null}else{json!(head)},"branch":if branch=="(detached)"{"HEAD"}else{branch},"status":st.lines().filter(|l|!l.starts_with("# ")).collect::<Vec<_>>().join("\n"),"inputs":format!("{:x}",h.finalize()),"diff":hash(git(&["diff","--no-ext-diff"])?),"staged":hash(git(&["diff","--cached","--no-ext-diff"])?)}),
    )
}
pub struct Store {
    pub db: Connection,
    pub root: PathBuf,
    pub dir: PathBuf,
    pub project: String,
}
impl Store {
    pub fn location() -> Result<(PathBuf, String, PathBuf)> {
        let root = normal(Path::new(&git(&["rev-parse", "--show-toplevel"])?))?;
        let common = normal(Path::new(&git(&[
            "rev-parse",
            "--path-format=absolute",
            "--git-common-dir",
        ])?))?;
        let project = hash(common.to_string_lossy().as_bytes());
        let base = env::var_os("STATE_HOME").map(PathBuf::from).unwrap_or(
            env::home_dir()
                .context("Thiếu home")?
                .join(".local/state/tasks"),
        );
        let dir = env::current_dir()?.join(base).join(&project);
        Ok((root, project, dir))
    }
    pub fn open() -> Result<Self> {
        let (root, project, dir) = Self::location()?;
        env::set_current_dir(&root)?;
        fs::create_dir_all(&dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        }
        let db = Connection::open(dir.join("state.db"))?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS records(k TEXT PRIMARY KEY,v TEXT)")?;
        Ok(Self {
            db,
            root,
            dir,
            project,
        })
    }
    pub fn get(&self, key: &str) -> Result<V> {
        let v: Option<String> = self
            .db
            .query_row("SELECT v FROM records WHERE k=?", [key], |r| r.get(0))
            .optional()?;
        Ok(serde_json::from_str(v.as_deref().unwrap_or("null"))?)
    }
    pub fn put(&self, key: &str, val: &V) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO records(k,v) VALUES(?,?)",
            [key, &val.to_string()],
        )?;
        Ok(())
    }
    pub fn tasks(&self) -> Result<Vec<V>> {
        let mut q = self
            .db
            .prepare("SELECT v FROM records WHERE k LIKE 'task:%' ORDER BY rowid")?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        let mut tasks = vec![];
        for row in rows {
            let t: V = serde_json::from_str(&row?)?;
            if Path::new(s(&t["root"])) == self.root {
                tasks.push(t)
            }
        }
        Ok(tasks)
    }
    pub fn lock(&self) -> Result<fs::File> {
        let f = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join("rust.lock"))?;
        fs2::FileExt::try_lock_exclusive(&f).context("Đang có tiến trình ghi")?;
        Ok(f)
    }
}
pub fn user_home() -> Result<PathBuf> {
    env::var_os("IRIS_ARC_HOME")
        .map(PathBuf::from)
        .or_else(env::home_dir)
        .context("Thiếu home")
}
pub fn kill_tree(pid: u64) {
    if pid == 0 || pid > i32::MAX as u64 {
        return;
    }
    #[cfg(windows)]
    {
        let _ = process("taskkill.exe")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .output();
    }
    #[cfg(unix)]
    unsafe {
        libc::kill(-(pid as i32), libc::SIGKILL);
    }
}
pub fn active(pid: u64) -> bool {
    if pid == 0 || pid > i32::MAX as u64 {
        return false;
    }
    #[cfg(unix)]
    unsafe {
        return libc::kill(pid as i32, 0) == 0;
    }
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
            fn GetExitCodeProcess(handle: isize, exit: *mut u32) -> i32;
            fn CloseHandle(handle: isize) -> i32;
        }
        unsafe {
            let h = OpenProcess(0x1000, 0, pid as u32);
            if h == 0 {
                return false;
            }
            let mut exit = 0;
            let live = GetExitCodeProcess(h, &mut exit) != 0 && exit == 259;
            CloseHandle(h);
            live
        }
    }
}

/// When a running process started. An id is reused after its process ends; the
/// id together with this value names one process. None if it cannot be read.
pub fn started_at(pid: u64) -> Option<String> {
    if pid == 0 || pid > i32::MAX as u64 {
        return None;
    }
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
            fn GetProcessTimes(
                handle: isize,
                created: *mut u64,
                exited: *mut u64,
                kernel: *mut u64,
                user: *mut u64,
            ) -> i32;
            fn CloseHandle(handle: isize) -> i32;
        }
        unsafe {
            let h = OpenProcess(0x1000, 0, pid as u32);
            if h == 0 {
                return None;
            }
            let (mut created, mut exited, mut kernel, mut user) = (0, 0, 0, 0);
            let read = GetProcessTimes(h, &mut created, &mut exited, &mut kernel, &mut user) != 0;
            CloseHandle(h);
            read.then(|| created.to_string())
        }
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // The command name may hold spaces and ')', so count from the last ')'.
        let start = stat.rsplit_once(')')?.1.split_whitespace().nth(19)?;
        // Start times count from boot.
        let boot = fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
        Some(format!("{}:{start}", boot.trim()))
    }
    #[cfg(target_os = "macos")]
    unsafe {
        let mut info: libc::proc_bsdinfo = std::mem::zeroed();
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
        let read = libc::proc_pidinfo(
            pid as libc::c_int,
            libc::PROC_PIDTBSDINFO,
            0,
            (&mut info as *mut libc::proc_bsdinfo).cast(),
            size,
        );
        (read == size).then(|| format!("{}.{}", info.pbi_start_tvsec, info.pbi_start_tvusec))
    }
    #[cfg(not(any(
        windows,
        target_os = "linux",
        target_os = "android",
        target_os = "macos"
    )))]
    {
        None
    }
}

// Short, internal rules. No external plugin or install step is needed.
pub const CAVEMAN: &str = "Read only relevant context. Omit repeated logs. Keep the first error, paths, warnings, test counts and uncertainty. Keep explanations clear.";
pub const PONYTAIL: &str = "Check existing code and tests first. Reuse helpers. Fix the cause with the smallest safe change. Preserve tests and avoid unrelated edits or new dependencies.";
pub const BUILTINS: [&str; 3] = ["auto-complete", "caveman", "ponytail"];
pub fn worker_rules() -> String {
    format!("{CAVEMAN} {PONYTAIL}")
}
#[cfg(test)]
pub static TEST_CWD_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
