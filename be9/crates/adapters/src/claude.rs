//! Claude Code: reads its transcripts, and resumes or starts it in print mode.

use crate::{Adapter, common::*};
use anyhow::{Context, Result, bail};
use be9_core::{Observation, Round, Session, SessionState, now};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

pub struct Claude {
    pub config: PathBuf,
    pub bin: Option<PathBuf>,
}

impl Default for Claude {
    fn default() -> Self {
        Self {
            config: env_dir("CLAUDE_CONFIG_DIR", ".claude"),
            bin: which("claude"),
        }
    }
}

static CACHE: LazyLock<Cache> = LazyLock::new(Default::default);

/// How Claude Code names a project's transcript folder.
pub fn slug(path: &Path) -> String {
    path.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

fn text_of(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

fn line(t: &mut Transcript, v: &Value) {
    let at = v["timestamp"].as_str().and_then(time).unwrap_or(0);
    let side = v["isSidechain"].as_bool() == Some(true);
    if let Some(cwd) = v["cwd"].as_str() {
        if t.cwd.is_empty() {
            t.cwd = cwd.into();
        }
        t.now_cwd = cwd.into();
    }
    if let Some(b) = v["gitBranch"].as_str().filter(|b| !b.is_empty()) {
        t.branch = b.into();
    }
    let content = &v["message"]["content"];
    let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
    match v["type"].as_str() {
        Some("user") => {
            let results: Vec<&str> = blocks.iter().filter_map(|b| b["tool_use_id"].as_str()).collect();
            if !results.is_empty() {
                for id in results {
                    t.open.remove(id);
                }
                if let (false, Some(turn)) = (side, t.turns.last_mut()) {
                    turn.last = at;
                }
                return;
            }
            if side || v["isMeta"].as_bool() == Some(true) || v["isCompactSummary"].as_bool() == Some(true) {
                return;
            }
            let text = text_of(content);
            let text = text.trim_start();
            if text.starts_with("[Request interrupted") {
                t.open.clear();
                if let Some(turn) = t.turns.last_mut() {
                    turn.done = true;
                }
                return;
            }
            // Text the program writes in the person's name.
            let injected = ["<local-command", "<bash-", "<task-notification", "<system-reminder"]
                .iter()
                .any(|p| text.starts_with(p));
            if injected || v["origin"]["kind"].as_str().is_some_and(|k| k != "human") || (text.is_empty() && blocks.is_empty()) {
                return;
            }
            if t.prompt.is_empty() {
                t.prompt = clip(text, 200);
            }
            t.begin(v["uuid"].as_str().unwrap_or_default().into(), at);
        }
        Some("assistant") => {
            if !side && let Some(turn) = t.turns.last_mut() {
                let stop = v["message"]["stop_reason"].as_str();
                turn.replied = true;
                turn.last = at;
                turn.done = matches!(stop, Some("end_turn" | "stop_sequence")) || v["message"]["model"] == "<synthetic>";
                turn.soft = stop.is_none() && blocks.last().is_some_and(|b| b["type"] == "text");
            }
            for b in blocks.iter().filter(|b| b["type"] == "tool_use") {
                let name = b["name"].as_str().unwrap_or_default();
                if !side {
                    t.open.insert(b["id"].as_str().unwrap_or_default().into(), name.into());
                }
                match name {
                    "Bash" => t.touch(at, None),
                    "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => {
                        if let Some(f) = b["input"]["file_path"].as_str().or(b["input"]["notebook_path"].as_str()) {
                            t.touch(at, Some(f.into()));
                        }
                    }
                    _ => {}
                }
            }
        }
        Some("system") if v["subtype"] == "turn_duration" => {
            if let Some(turn) = t.turns.last_mut() {
                turn.done = true;
                turn.last = at.max(turn.last);
            }
        }
        _ => {}
    }
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(files(&p));
        } else if p.extension().is_some_and(|x| x == "jsonl") {
            out.push(p);
        }
    }
    out
}

impl Claude {
    fn one(&self, path: &Path, roots: &[PathBuf], now: i64) -> Option<(Session, Vec<Round>)> {
        let mut stat_ = stat(path).filter(|s| now - s.mtime < RECENT)?;
        let id = path.file_stem()?.to_string_lossy().into_owned();
        let mut t = CACHE.read(path, &stat_, line)?;
        if t.cwd.is_empty() || !inside(Path::new(&t.cwd), roots) {
            return None;
        }
        t.id = id;
        for sub in files(&path.with_extension("").join("subagents")) {
            let Some(s) = stat(&sub) else { continue };
            if let Some(parsed) = CACHE.read(&sub, &s, line) {
                t.absorb(&parsed);
                stat_.mtime = stat_.mtime.max(s.mtime);
            }
        }
        if t.turns.is_empty() {
            return None;
        }
        let age = (now - stat_.mtime).max(0);
        let unfinished = t.unfinished(age);
        let asking = t.open.values().any(|n| n == "AskUserQuestion" || n == "ExitPlanMode");
        let state = if asking && age < 86_400 {
            SessionState::Waiting
        } else if unfinished && age < LIVE {
            SessionState::Working
        } else {
            SessionState::Idle
        };
        // A quiet file with a call still out may be a long command or a permission prompt in a terminal.
        let busy = unfinished && !t.open.is_empty() && age < STALE;
        let session = Session {
            id: t.id.clone(),
            tool: self.name().into(),
            title: clip(&t.prompt, 70),
            cwd: t.cwd.clone(),
            state,
            last: stat_.mtime,
            task: None,
            hints: t.hints(),
            can_tell: self.bin.is_some() && state == SessionState::Idle && !busy,
        };
        Some((session, t.rounds(self.name(), self.id(), roots, age)))
    }
}

impl Adapter for Claude {
    fn id(&self) -> &'static str {
        "claude"
    }

    fn name(&self) -> &'static str {
        "Claude Code"
    }

    fn present(&self) -> bool {
        self.bin.is_some() || self.config.join("projects").is_dir()
    }

    fn installed(&self) -> bool {
        self.bin.is_some()
    }

    fn observe(&self, root: &Path) -> Result<Observation> {
        let mut seen = Observation::default();
        let dir = self.config.join("projects");
        if !dir.is_dir() {
            return Ok(seen);
        }
        let roots = roots(root);
        // Folder names lose punctuation, so they only narrow the search. The cwd inside decides.
        let slugs: Vec<String> = roots.iter().map(|r| slug(r)).collect();
        let now = now();
        let mut paths = vec![];
        for e in fs::read_dir(&dir)
            .with_context(|| "its transcripts could not be listed")?
            .flatten()
        {
            let name = e.file_name().to_string_lossy().into_owned();
            if !slugs.iter().any(|s| name.starts_with(s)) {
                continue;
            }
            for f in fs::read_dir(e.path()).into_iter().flatten().flatten() {
                if f.path().extension().is_some_and(|x| x == "jsonl") {
                    paths.push(f.path());
                }
            }
        }
        for (session, rounds) in each(&paths, |p| self.one(p, &roots, now)).into_iter().flatten() {
            seen.sessions.push(session);
            seen.rounds.extend(rounds);
        }
        Ok(seen)
    }

    fn tell(&self, root: &Path, session: &Session, text: &str) -> Result<()> {
        let bin = self.bin.as_deref().context("Claude Code is not installed here.")?;
        match session.state {
            SessionState::Working => bail!("Claude Code is in the middle of a round. Tell it when it stops."),
            SessionState::Waiting => bail!("Claude Code is waiting in its own window. Answer it there."),
            SessionState::Idle if !session.can_tell => bail!("Claude Code may still be busy. Tell it when it stops."),
            SessionState::Idle => {}
        }
        if session.id.starts_with('-') {
            bail!("That session id is not valid.");
        }
        let cwd = Some(Path::new(&session.cwd)).filter(|p| p.is_dir()).unwrap_or(root);
        detach(
            bin,
            &["-p", "--resume", &session.id, "--", text],
            cwd,
            root,
            &format!("claude-{}", session.id),
        )
    }

    fn start(&self, root: &Path, title: &str, brief: &str) -> Result<()> {
        let bin = self.bin.as_deref().context("Claude Code is not installed here.")?;
        detach(bin, &["-p", "--", brief], root, root, &format!("claude-{}", clip(title, 30)))
    }
}
