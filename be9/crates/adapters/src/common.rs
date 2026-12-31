//! What the adapters share: processes, time, git worktrees, growing transcript files.

use anyhow::{Context, Result, anyhow, bail};
use be9_core::Round;
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    os::unix::process::CommandExt,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};

pub const RECENT: i64 = 30 * 86_400;
/// A transcript that changed this recently belongs to a turn that is still running.
pub const LIVE: i64 = 120;
/// An unfinished turn is given up on after this long without a line.
pub const STALE: i64 = 3600;
/// Generous, because the tools are slow to start on a busy machine. Nothing on screen waits for this.
pub const CLI_TIMEOUT: Duration = Duration::from_secs(10);

/// Answers kept for a few seconds, with when they were given.
pub type Recent<K, V> = LazyLock<Mutex<HashMap<K, (Instant, V)>>>;

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

pub fn env_dir(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(fallback))
}

pub fn which(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

/// Runs a short command and returns what it printed. It is killed when the time is up.
pub fn run(bin: &Path, args: &[&str], cwd: &Path, input: Option<&str>, timeout: Duration) -> Result<String> {
    let mut child = Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .context("it did not start")?;
    if let (Some(mut pipe), Some(text)) = (child.stdin.take(), input) {
        let text = text.to_string();
        thread::spawn(move || pipe.write_all(text.as_bytes()));
    }
    fn drain(from: Option<impl Read + Send + 'static>) -> mpsc::Receiver<String> {
        let (tx, rx) = mpsc::channel();
        if let Some(mut from) = from {
            thread::spawn(move || {
                let mut out = Vec::new();
                let _ = from.read_to_end(&mut out);
                let _ = tx.send(String::from_utf8_lossy(&out).into_owned());
            });
        }
        rx
    }
    let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let end = Instant::now() + timeout;
    let left = || end.saturating_duration_since(Instant::now());
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if left().is_zero() {
            let _ = child.kill();
            let _ = child.wait();
            bail!("it did not answer in time");
        }
        thread::sleep(Duration::from_millis(10));
    };
    let grace = Duration::from_millis(500);
    let out = out.recv_timeout(left().max(grace)).unwrap_or_default();
    if !status.success() {
        let err = err.recv_timeout(grace).unwrap_or_default();
        bail!("{}", reason(&out, &err));
    }
    Ok(out)
}

/// Why a command failed, in the tool's own words. Many tools print `{"error":{"message":"..."}}`.
fn reason(out: &str, err: &str) -> String {
    let said = [err, out].into_iter().find_map(|text| {
        let v: Value = serde_json::from_str(text.get(text.find('{')?..)?.trim()).ok()?;
        let e = [&v["error"]["message"], &v["error"], &v["message"]];
        e.into_iter().find_map(|m| m.as_str()).map(|m| clip(m, 160).trim_end_matches('.').to_string())
    });
    said.unwrap_or_else(|| last_line(if err.trim().is_empty() { out } else { err }))
}

/// Runs `f` on every item, several at a time, and keeps the order.
pub fn each<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let threads = thread::available_parallelism().map_or(4, |n| n.get()).min(8).min(items.len());
    let mut out: Vec<(usize, R)> = thread::scope(|s| {
        let work = || {
            let mut mine = vec![];
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(x) = items.get(i) else { return mine };
                mine.push((i, f(x)));
            }
        };
        let running: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        running.into_iter().flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}

fn last_line(text: &str) -> String {
    let line = text
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("it stopped with an error");
    clip(line.trim_end_matches('.'), 160)
}

/// Starts an agent that keeps running after Be9 is closed. A failure in the first moment is reported.
pub fn detach(bin: &Path, args: &[&str], cwd: &Path, root: &Path, name: &str) -> Result<()> {
    let dir = root.join(".be9/run");
    fs::create_dir_all(&dir)?;
    let ignore = dir.join(".gitignore");
    if !ignore.exists() {
        fs::write(ignore, "*\n")?;
    }
    let name: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    let path = dir.join(format!("{name}-{}.log", be9_core::now()));
    let log = fs::OpenOptions::new().create(true).append(true).open(&path)?;
    let mut child = Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(0)
        .spawn()
        .map_err(|e| anyhow!("It did not start: {e}."))?;
    let end = Instant::now() + Duration::from_millis(700);
    while Instant::now() < end {
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                bail!(
                    "It stopped right away: {}.",
                    last_line(&fs::read_to_string(&path).unwrap_or_default())
                );
            }
            return Ok(());
        }
        thread::sleep(Duration::from_millis(20));
    }
    thread::spawn(move || child.wait());
    Ok(())
}

pub fn clip(text: &str, max: usize) -> String {
    let line = text.trim().lines().next().unwrap_or_default().trim();
    match line.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", line[..i].trim_end()),
        None => line.to_string(),
    }
}

/// "2026-01-02T03:04:05.123Z" as seconds since 1970. UTC only, which is what the tools write.
pub fn time(text: &str) -> Option<i64> {
    let num = |a: usize, b: usize| text.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    Some(days * 86_400 + num(11, 13)? * 3600 + num(14, 16)? * 60 + num(17, 19)?)
}

/// The project folder in every git worktree of it, the folder itself first.
pub fn roots(root: &Path) -> Vec<PathBuf> {
    static CACHE: Recent<PathBuf, Vec<PathBuf>> = LazyLock::new(Default::default);
    if let Some((at, v)) = CACHE.lock().unwrap().get(root)
        && at.elapsed() < Duration::from_secs(30)
    {
        return v.clone();
    }
    let mut out = vec![root.to_path_buf()];
    let mut complete = false;
    let mut add = |p: PathBuf| {
        if !out.contains(&p) {
            out.push(p);
        }
    };
    if let Ok(real) = root.canonicalize() {
        add(real);
    }
    if let Some(git) = which("git") {
        let ask = |args: &[&str]| run(&git, args, root, None, CLI_TIMEOUT).ok();
        // A project can be a folder inside a repository: the same folder of each worktree counts.
        if let (Some(prefix), Some(list)) = (
            ask(&["rev-parse", "--show-prefix"]),
            ask(&["worktree", "list", "--porcelain"]),
        ) {
            complete = true;
            for w in list.lines().filter_map(|l| l.strip_prefix("worktree ")) {
                let p = Path::new(w).join(prefix.trim().trim_end_matches('/'));
                // `join("")` leaves a trailing slash.
                add(p.components().collect());
            }
        }
    }
    let mut cache = CACHE.lock().unwrap();
    // When git does not answer, the worktrees it named before still count.
    if !complete && let Some((_, before)) = cache.get(root) {
        out = before.clone();
    }
    cache.insert(root.to_path_buf(), (Instant::now(), out.clone()));
    out
}

pub fn inside(path: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|r| path.starts_with(r))
}

/// Joins a path an agent wrote onto its folder and removes "." and "..".
pub fn absolute(cwd: &str, path: &str) -> String {
    let mut out = PathBuf::new();
    for c in Path::new(cwd).join(path).components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out.to_string_lossy().into_owned()
}

fn relative(path: &str, roots: &[PathBuf]) -> String {
    roots
        .iter()
        .filter_map(|r| Some((r.as_os_str().len(), Path::new(path).strip_prefix(r).ok()?)))
        .max_by_key(|(len, _)| *len)
        .map_or_else(|| path.to_string(), |(_, p)| p.to_string_lossy().into_owned())
}

#[derive(Debug, Clone, Default)]
pub struct Turn {
    pub id: String,
    pub started: i64,
    pub last: i64,
    /// The transcript says the turn is over.
    pub done: bool,
    /// Over as far as one can tell: a closing text with no end mark.
    pub soft: bool,
    pub replied: bool,
    pub files: Vec<String>,
    pub commands: u32,
    /// Commands counted from a second kind of record. The larger count wins.
    pub ran: u32,
}

/// Work seen outside any turn: a subagent's own file.
#[derive(Debug, Clone)]
pub struct Touch {
    pub at: i64,
    pub file: Option<String>,
}

/// One transcript, as far as it has been read.
#[derive(Debug, Clone, Default)]
pub struct Transcript {
    pub id: String,
    pub cwd: String,
    /// Where the current turn runs, when that differs from where the session began.
    pub now_cwd: String,
    pub branch: String,
    pub prompt: String,
    /// Set for a subagent: the session it belongs to.
    pub parent: Option<String>,
    pub turns: Vec<Turn>,
    pub loose: Vec<Touch>,
    /// Tool calls with no result yet: call id and tool name.
    pub open: HashMap<String, String>,
}

impl Transcript {
    pub fn begin(&mut self, id: String, at: i64) {
        if let Some(t) = self.turns.last_mut() {
            t.done = true;
        }
        self.open.clear();
        self.turns.push(Turn {
            id,
            started: at,
            last: at,
            ..Default::default()
        });
    }

    pub fn touch(&mut self, at: i64, file: Option<String>) {
        let file = file.map(|f| {
            let cwd = if self.now_cwd.is_empty() { &self.cwd } else { &self.now_cwd };
            absolute(cwd, &f)
        });
        match self.turns.last_mut() {
            Some(t) => add(t, file),
            None => self.loose.push(Touch { at, file }),
        }
    }

    /// Gives a subagent's work to the turns it happened in.
    pub fn absorb(&mut self, sub: &Transcript) {
        let theirs = sub.turns.iter().flat_map(|t| {
            let files = t.files.iter().map(|f| Touch {
                at: t.started,
                file: Some(f.clone()),
            });
            files.chain((0..t.commands.max(t.ran)).map(|_| Touch {
                at: t.started,
                file: None,
            }))
        });
        for x in sub.loose.iter().cloned().chain(theirs) {
            if let Some(t) = self.turns.iter_mut().rev().find(|t| t.started <= x.at) {
                add(t, x.file);
            }
        }
    }

    /// Whether the last turn is still open, given when the file last changed.
    pub fn unfinished(&self, age: i64) -> bool {
        self.turns.last().is_some_and(|t| !t.done && !(t.soft && age >= LIVE))
    }

    pub fn rounds(&self, tool: &str, key: &str, roots: &[PathBuf], age: i64) -> Vec<Round> {
        let n = self.turns.len();
        let mut out = vec![];
        for (i, t) in self.turns.iter().enumerate() {
            let running = i + 1 == n && self.unfinished(age) && age < STALE;
            // A slash command that the tool handled by itself is not a round.
            if !t.replied && !running {
                continue;
            }
            let mut files: Vec<String> = vec![];
            for f in t.files.iter().map(|f| relative(f, roots)) {
                if !files.contains(&f) {
                    files.push(f);
                }
            }
            out.push(Round {
                id: format!("{key}:{}:{}", self.id, t.id),
                tool: tool.into(),
                session: self.id.clone(),
                task: None,
                started: t.started,
                ended: if running { 0 } else { t.last.max(t.started) },
                files,
                commands: t.commands.max(t.ran),
            });
        }
        out
    }

    pub fn hints(&self) -> Vec<String> {
        [&self.branch, &self.prompt]
            .into_iter()
            .filter(|h| !h.is_empty() && *h != "HEAD")
            .cloned()
            .collect()
    }
}

fn add(t: &mut Turn, file: Option<String>) {
    match file {
        Some(f) if !t.files.contains(&f) => t.files.push(f),
        Some(_) => {}
        None => t.commands += 1,
    }
}

pub struct Seen {
    pub size: u64,
    /// Seconds since 1970.
    pub mtime: i64,
}

pub fn stat(path: &Path) -> Option<Seen> {
    let m = fs::metadata(path).ok()?;
    let mtime = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    Some(Seen { size: m.len(), mtime })
}

/// Whether this file is compressed.
pub fn packed(path: &Path) -> bool {
    path.extension().is_some_and(|x| x == "zst")
}

/// Opens a transcript for reading from its start, compressed or not.
pub fn open(path: &Path) -> Option<Box<dyn BufRead>> {
    let file = fs::File::open(path).ok()?;
    Some(if packed(path) {
        Box::new(BufReader::new(zstd::Decoder::new(file).ok()?))
    } else {
        Box::new(BufReader::new(file))
    })
}

#[derive(Default, Clone)]
struct Cached {
    size: u64,
    mtime: i64,
    offset: u64,
    parsed: Transcript,
}

/// Parsed transcripts, kept so that only new lines are ever read again.
#[derive(Default)]
pub struct Cache(Mutex<HashMap<PathBuf, Cached>>);

impl Cache {
    pub fn read(&self, path: &Path, seen: &Seen, line: impl Fn(&mut Transcript, &Value)) -> Option<Transcript> {
        let map = || self.0.lock().unwrap_or_else(|e| e.into_inner());
        // Not held while reading, so that several files can be read at once.
        let mut c = map().get(path).cloned().unwrap_or_default();
        if c.size == seen.size && c.mtime == seen.mtime {
            return Some(c.parsed);
        }
        // A compressed file has no place to go on from.
        if seen.size < c.size || packed(path) {
            c = Cached::default();
        }
        let mut reader = if packed(path) {
            open(path)?
        } else {
            let mut file = fs::File::open(path).ok()?;
            file.seek(SeekFrom::Start(c.offset)).ok()?;
            Box::new(BufReader::new(file))
        };
        let mut buf = Vec::new();
        loop {
            buf.clear();
            let n = reader.read_until(b'\n', &mut buf).ok()?;
            // A line still being written is left for the next read.
            if n == 0 || buf.last() != Some(&b'\n') {
                break;
            }
            c.offset += n as u64;
            if let Ok(v) = serde_json::from_slice(&buf) {
                line(&mut c.parsed, &v);
            }
        }
        (c.size, c.mtime) = (seen.size, seen.mtime);
        let parsed = c.parsed.clone();
        map().insert(path.to_path_buf(), c);
        Some(parsed)
    }
}
