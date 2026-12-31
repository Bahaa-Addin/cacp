//! Codex: reads its rollout files, and resumes or starts it with `codex exec`.

use crate::{Adapter, common::*};
use anyhow::{Context, Result, bail};
use be9_core::{Observation, Session, SessionState, now};
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    sync::LazyLock,
};

pub struct Codex {
    pub home: PathBuf,
    pub bin: Option<PathBuf>,
}

impl Default for Codex {
    fn default() -> Self {
        Self {
            home: env_dir("CODEX_HOME", ".codex"),
            bin: which("codex"),
        }
    }
}

static CACHE: LazyLock<Cache> = LazyLock::new(Default::default);

/// The files an `apply_patch` text changes.
fn patched(text: &str) -> impl Iterator<Item = &str> {
    // A patch inside a shell call arrives as JSON, with its line ends still escaped.
    text.split('\n').flat_map(|l| l.split("\\n")).filter_map(|l| {
        ["*** Add File: ", "*** Update File: ", "*** Delete File: ", "*** Move to: "]
            .iter()
            .find_map(|p| l.trim_start().strip_prefix(p))
            .map(str::trim)
    })
}

fn prompt(t: &mut Transcript, text: &str, at: i64) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    if t.prompt.is_empty() {
        t.prompt = clip(text, 200);
    }
    // Very old files have no turn events: each message opens a turn.
    if t.turns.last().is_none_or(|x| x.done) {
        t.begin(at.to_string(), at);
    }
}

fn line(t: &mut Transcript, v: &Value) {
    let at = v["timestamp"].as_str().and_then(time).unwrap_or(0);
    let p = &v["payload"];
    let kind = p["type"].as_str().unwrap_or_default();
    match v["type"].as_str() {
        Some("session_meta") if t.id.is_empty() => {
            t.id = p["id"].as_str().unwrap_or_default().into();
            t.cwd = p["cwd"].as_str().unwrap_or_default().into();
            t.branch = p["git"]["branch"].as_str().unwrap_or_default().into();
            if !p["source"]["subagent"].is_null() {
                t.parent = Some(p["parent_thread_id"].as_str().unwrap_or_default().into());
            }
        }
        Some("turn_context") => {
            if let Some(cwd) = p["cwd"].as_str() {
                t.now_cwd = cwd.into();
            }
        }
        Some("event_msg") => match kind {
            "task_started" | "turn_started" => t.begin(p["turn_id"].as_str().map_or_else(|| at.to_string(), String::from), at),
            "task_complete" | "turn_complete" | "turn_aborted" => {
                t.open.clear();
                if let Some(turn) = t.turns.last_mut() {
                    turn.done = true;
                    turn.replied = true;
                    turn.last = at;
                }
            }
            "user_message" => prompt(t, p["message"].as_str().unwrap_or_default(), at),
            "patch_apply_end" if p["success"] != false => {
                for f in p["changes"].as_object().into_iter().flatten() {
                    t.touch(at, Some(f.0.clone()));
                }
            }
            "item_completed" => {
                let item = &p["item"];
                match item["type"].as_str() {
                    Some("UserMessage") => {
                        let text: Vec<&str> = item["content"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|c| c["text"].as_str())
                            .collect();
                        prompt(t, &text.join("\n"), at);
                    }
                    Some("FileChange") if item["status"] != "failed" && item["status"] != "declined" => {
                        for f in item["changes"].as_object().into_iter().flatten() {
                            t.touch(at, Some(f.0.clone()));
                        }
                    }
                    Some("CommandExecution") => {
                        if let Some(turn) = t.turns.last_mut() {
                            turn.ran += 1;
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        },
        Some("response_item") => {
            if let Some(turn) = t.turns.last_mut() {
                turn.last = at;
                turn.replied |= kind != "message" || p["role"] == "assistant";
            }
            let name = p["name"].as_str().unwrap_or_default();
            let id = p["call_id"].as_str().unwrap_or_default();
            match kind {
                "function_call" | "custom_tool_call" => {
                    t.open.insert(id.into(), name.into());
                    let input = p["arguments"].as_str().or(p["input"].as_str()).unwrap_or_default();
                    if matches!(name, "shell" | "shell_command" | "exec_command" | "container.exec") {
                        t.touch(at, None);
                    }
                    let input = serde_json::from_str::<Value>(input)
                        .ok()
                        .and_then(|v| v["input"].as_str().map(String::from))
                        .unwrap_or_else(|| input.into());
                    for f in patched(&input) {
                        t.touch(at, Some(f.trim_end_matches(['"', '\'']).into()));
                    }
                }
                "local_shell_call" => t.touch(at, None),
                "function_call_output" | "custom_tool_call_output" => {
                    t.open.remove(id);
                }
                _ => {}
            }
        }
        _ => {}
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { walk(&p, out) } else { out.push(p) }
    }
}

/// The folder a rollout began in, read from its first line and kept.
fn began_in(path: &Path) -> Option<String> {
    static SEEN: LazyLock<std::sync::Mutex<std::collections::HashMap<PathBuf, String>>> = LazyLock::new(Default::default);
    if let Some(c) = SEEN.lock().unwrap().get(path) {
        return Some(c.clone());
    }
    let mut first = String::new();
    BufReader::new(fs::File::open(path).ok()?).read_line(&mut first).ok()?;
    let v: Value = serde_json::from_str(&first).ok()?;
    let cwd = v["payload"]["cwd"].as_str()?.to_string();
    SEEN.lock().unwrap().insert(path.into(), cwd.clone());
    Some(cwd)
}

impl Adapter for Codex {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn name(&self) -> &'static str {
        "Codex"
    }

    fn present(&self) -> bool {
        self.bin.is_some() || self.home.join("sessions").is_dir()
    }

    fn installed(&self) -> bool {
        self.bin.is_some()
    }

    fn observe(&self, root: &Path) -> Result<Observation> {
        let mut seen = Observation::default();
        let roots = roots(root);
        let now = now();
        let mut paths = vec![];
        walk(&self.home.join("sessions"), &mut paths);
        let mut found = vec![];
        let mut packed = 0;
        for path in paths {
            let name = path.to_string_lossy();
            let Some(stat) = stat(&path).filter(|s| now - s.mtime < RECENT) else {
                continue;
            };
            if name.ends_with(".jsonl.zst") {
                packed += 1;
            }
            if !name.ends_with(".jsonl") || !began_in(&path).is_some_and(|c| inside(Path::new(&c), &roots)) {
                continue;
            }
            if let Some(t) = CACHE.read(&path, &stat, line) {
                found.push((t, stat.mtime));
            }
        }
        if packed > 0 {
            seen.problems
                .push(format!("Codex has {packed} compressed sessions that Be9 cannot read."));
        }
        let (subs, mains): (Vec<_>, Vec<_>) = found.into_iter().partition(|(t, _)| t.parent.is_some());
        for (mut t, mut mtime) in mains {
            let id = t.id.clone();
            for (sub, m) in subs.iter().filter(|(s, _)| s.parent.as_deref() == Some(&id)) {
                t.absorb(sub);
                mtime = mtime.max(*m);
            }
            if t.id.is_empty() || t.turns.is_empty() {
                continue;
            }
            let age = (now - mtime).max(0);
            let unfinished = t.unfinished(age);
            let state = if t.open.values().any(|n| n == "request_user_input") && age < 86_400 {
                SessionState::Waiting
            } else if unfinished && age < LIVE {
                SessionState::Working
            } else {
                SessionState::Idle
            };
            let busy = unfinished && !t.open.is_empty() && age < STALE;
            seen.rounds.extend(t.rounds(self.name(), self.id(), &roots, age));
            seen.sessions.push(Session {
                id: t.id.clone(),
                tool: self.name().into(),
                title: clip(&t.prompt, 70),
                cwd: t.cwd.clone(),
                state,
                last: mtime,
                task: None,
                hints: t.hints(),
                can_tell: self.bin.is_some() && state == SessionState::Idle && !busy,
            });
        }
        Ok(seen)
    }

    fn tell(&self, root: &Path, session: &Session, text: &str) -> Result<()> {
        let bin = self.bin.as_deref().context("Codex is not installed here.")?;
        match session.state {
            SessionState::Working => bail!("Codex is in the middle of a round. Tell it when it stops."),
            SessionState::Waiting => bail!("Codex is waiting in its own window. Answer it there."),
            SessionState::Idle if !session.can_tell => bail!("Codex may still be busy. Tell it when it stops."),
            SessionState::Idle => {}
        }
        if session.id.starts_with('-') {
            bail!("That session id is not valid.");
        }
        let cwd = Some(Path::new(&session.cwd)).filter(|p| p.is_dir()).unwrap_or(root);
        detach(
            bin,
            &["exec", "resume", &session.id, "--", text],
            cwd,
            root,
            &format!("codex-{}", session.id),
        )
    }

    fn start(&self, root: &Path, title: &str, brief: &str) -> Result<()> {
        let bin = self.bin.as_deref().context("Codex is not installed here.")?;
        detach(bin, &["exec", "--", brief], root, root, &format!("codex-{}", clip(title, 30)))
    }
}
