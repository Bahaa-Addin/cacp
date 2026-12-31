//! T3 Code, through `t3 thread`. Its threads carry no file changes: rounds come from the agent inside.

use crate::{Adapter, KIND, common::*};
use anyhow::{Context, Result, anyhow, bail};
use be9_core::{Observation, Session, SessionState, now};
use serde_json::Value;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

pub struct T3 {
    pub bin: Option<PathBuf>,
}

impl Default for T3 {
    fn default() -> Self {
        Self { bin: which("t3") }
    }
}

type Key = (PathBuf, PathBuf);
/// Each call starts a Node program, so the list is kept for a few seconds.
static LIST: Recent<Key, Vec<Value>> = LazyLock::new(Default::default);
/// Branch and worktree of a thread, asked once.
static PLACE: LazyLock<Mutex<HashMap<String, (String, String)>>> = LazyLock::new(Default::default);

fn json(out: &str) -> Result<Value> {
    let from = out.find(['[', '{']).context("it did not answer with JSON")?;
    Ok(serde_json::from_str(&out[from..])?)
}

impl T3 {
    fn list(&self, bin: &Path, root: &Path) -> Result<Vec<Value>> {
        let key = (bin.to_path_buf(), root.to_path_buf());
        let before = LIST.lock().unwrap().get(&key).cloned();
        if let Some((at, rows)) = &before
            && at.elapsed() < Duration::from_secs(15)
        {
            return Ok(rows.clone());
        }
        let path = root.to_string_lossy();
        let rows = match run(bin, &["thread", "list", "--project", &path, "--json"], root, None, CLI_TIMEOUT) {
            Ok(out) => json(&out)?.as_array().cloned().context("its thread list was not a list")?,
            // A project T3 Code has never opened has no threads.
            Err(e) if e.to_string().contains("No T3 Code project matches") => vec![],
            // One slow answer does not make every thread vanish from the screen.
            Err(e) => match before {
                Some((at, rows)) if at.elapsed() < Duration::from_secs(120) => return Ok(rows),
                _ => return Err(e),
            },
        };
        LIST.lock().unwrap().insert(key, (Instant::now(), rows.clone()));
        Ok(rows)
    }

    fn place(&self, bin: &Path, root: &Path, id: &str) -> (String, String) {
        if let Some(p) = PLACE.lock().unwrap().get(id) {
            return p.clone();
        }
        if id.starts_with('-') {
            return Default::default();
        }
        let Ok(v) = run(bin, &["thread", "show", id, "--messages", "0", "--json"], root, None, CLI_TIMEOUT).and_then(|o| json(&o))
        else {
            return Default::default();
        };
        let get = |k: &str| v["thread"][k].as_str().unwrap_or_default().to_string();
        let place = (get("branch"), get("worktreePath"));
        PLACE.lock().unwrap().insert(id.into(), place.clone());
        place
    }
}

impl Adapter for T3 {
    fn id(&self) -> &'static str {
        "t3"
    }

    fn name(&self) -> &'static str {
        "T3 Code"
    }

    fn present(&self) -> bool {
        self.bin.is_some()
    }

    fn observe(&self, root: &Path) -> Result<Observation> {
        let Some(bin) = self.bin.as_deref() else {
            return Ok(Default::default());
        };
        let mut rows = self.list(bin, root)?;
        rows.sort_by(|a, b| b["updatedAt"].as_str().cmp(&a["updatedAt"].as_str()));
        let mut seen = Observation::default();
        let now = now();
        // Asked at the same time, because each answer takes seconds on a busy machine.
        let recent: Vec<&Value> = rows.iter().take(6).filter(|r| r["settled"] != true).collect();
        let places: HashMap<&str, (String, String)> = each(&recent, |r| {
            let id = r["threadId"].as_str().unwrap_or_default();
            (id, self.place(bin, root, id))
        })
        .into_iter()
        .collect();
        for r in &rows {
            let get = |k: &str| r[k].as_str().unwrap_or_default();
            let last = time(get("updatedAt")).unwrap_or(0);
            if get("threadId").is_empty() || now - last >= RECENT {
                continue;
            }
            let state = if r["waitingForInput"] == true || get("status") == "waiting" {
                SessionState::Waiting
            } else if matches!(get("status"), "preparing" | "queued" | "starting" | "running") {
                SessionState::Working
            } else {
                SessionState::Idle
            };
            let (branch, worktree) = places.get(get("threadId")).cloned().unwrap_or_default();
            let provider = get("providerInstanceId").to_lowercase();
            let mut hints: Vec<String> = [branch, get("title").to_string()]
                .into_iter()
                .filter(|h| !h.is_empty())
                .collect();
            hints.extend(
                ["claude", "codex"]
                    .iter()
                    .filter(|k| provider.contains(*k))
                    .map(|k| format!("{KIND}{k}")),
            );
            seen.sessions.push(Session {
                id: get("threadId").into(),
                tool: self.name().into(),
                title: clip(get("title"), 70),
                cwd: if worktree.is_empty() {
                    root.to_string_lossy().into_owned()
                } else {
                    worktree
                },
                state,
                last,
                task: None,
                hints,
                can_tell: r["readOnly"].is_null() || r["readOnly"] == false,
            });
        }
        Ok(seen)
    }

    fn tell(&self, root: &Path, session: &Session, text: &str) -> Result<()> {
        let bin = self.bin.as_deref().context("T3 Code is not installed here.")?;
        let id = crate::handle(self.name(), &session.id);
        if id.starts_with('-') {
            bail!("That thread id is not valid.");
        }
        // "-" makes t3 read the message from input, so no text is ever taken for a flag.
        run(
            bin,
            &["thread", "send", &id, "-", "--json"],
            root,
            Some(text),
            Duration::from_secs(20),
        )
        .map(drop)
        .map_err(|e| anyhow!("T3 Code did not take it: {e}."))
    }

    fn start(&self, root: &Path, title: &str, brief: &str) -> Result<()> {
        let bin = self.bin.as_deref().context("T3 Code is not installed here.")?;
        let path = root.to_string_lossy();
        let title = clip(title.trim_start_matches('-'), 70);
        run(
            bin,
            &["thread", "start", &path, "-", "--title", &title, "--json"],
            root,
            Some(brief),
            Duration::from_secs(60),
        )
        .map(drop)
        .map_err(|e| anyhow!("T3 Code did not start it: {e}."))
    }
}
