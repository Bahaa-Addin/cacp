//! Orca, through `orca ... --json`. Its rows carry no file changes: rounds come from the agent inside.

use crate::{Adapter, KIND, common::*};
use anyhow::{Context, Result, anyhow, bail};
use be9_core::{Observation, Session, SessionState};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
    time::{Duration, Instant},
};

pub struct Orca {
    pub bin: Option<PathBuf>,
}

impl Default for Orca {
    fn default() -> Self {
        Self { bin: which("orca") }
    }
}

static PS: Recent<PathBuf, Value> = LazyLock::new(Default::default);

fn call(bin: &Path, args: &[&str], cwd: &Path, timeout: Duration) -> Result<Value> {
    let out = run(bin, args, cwd, None, timeout)?;
    let v: Value = serde_json::from_str(out.trim()).context("it did not answer with JSON")?;
    if v["ok"] == false {
        bail!(
            "{}",
            v["error"]["message"].as_str().unwrap_or("it refused").trim_end_matches('.')
        );
    }
    Ok(v)
}

impl Adapter for Orca {
    fn id(&self) -> &'static str {
        "orca"
    }

    fn name(&self) -> &'static str {
        "Orca"
    }

    fn present(&self) -> bool {
        self.bin.is_some()
    }

    fn observe(&self, root: &Path) -> Result<Observation> {
        let Some(bin) = self.bin.as_deref() else {
            return Ok(Default::default());
        };
        let cached = PS
            .lock()
            .unwrap()
            .get(bin)
            .filter(|(at, _)| at.elapsed() < Duration::from_secs(3))
            .map(|c| c.1.clone());
        let v = match cached {
            Some(v) => v,
            None => {
                let v = call(bin, &["worktree", "ps", "--limit", "200", "--json"], root, CLI_TIMEOUT)?;
                PS.lock().unwrap().insert(bin.into(), (Instant::now(), v.clone()));
                v
            }
        };
        let roots = roots(root);
        let mut seen = Observation::default();
        for w in v["result"]["worktrees"].as_array().into_iter().flatten() {
            let path = w["path"].as_str().unwrap_or_default();
            if !roots.iter().any(|r| r == Path::new(path)) {
                continue;
            }
            let branch = w["branch"].as_str().unwrap_or_default().trim_start_matches("refs/heads/");
            for a in w["agents"].as_array().into_iter().flatten() {
                let get = |k: &str| a[k].as_str().unwrap_or_default();
                let id = [get("address"), get("orcaSessionId"), get("paneKey")]
                    .into_iter()
                    .find(|s| !s.is_empty());
                let Some(id) = id else { continue };
                let title = [get("taskTitle"), get("displayName"), get("prompt")]
                    .into_iter()
                    .find(|s| !s.is_empty());
                let mut hints: Vec<String> = [branch, get("prompt")]
                    .into_iter()
                    .filter(|h| !h.is_empty())
                    .map(String::from)
                    .collect();
                hints.push(format!("{KIND}{}", get("agentType")));
                seen.sessions.push(Session {
                    id: id.into(),
                    tool: self.name().into(),
                    title: clip(title.unwrap_or("Agent"), 70),
                    cwd: path.into(),
                    state: match get("state") {
                        "working" => SessionState::Working,
                        "blocked" | "waiting" => SessionState::Waiting,
                        _ => SessionState::Idle,
                    },
                    last: a["updatedAt"].as_i64().unwrap_or(0) / 1000,
                    task: None,
                    hints,
                    // Only a terminal handle can be typed into.
                    can_tell: get("address").starts_with("term_"),
                });
            }
        }
        Ok(seen)
    }

    fn tell(&self, root: &Path, session: &Session, text: &str) -> Result<()> {
        let bin = self.bin.as_deref().context("Orca is not installed here.")?;
        let id = crate::handle(self.name(), &session.id);
        if !id.starts_with("term_") {
            bail!("Orca has no terminal for this session.");
        }
        // The `=` form keeps text that starts with a dash from being read as a flag.
        let (terminal, text) = (format!("--terminal={id}"), format!("--text={text}"));
        call(
            bin,
            &["terminal", "send", &terminal, &text, "--enter", "--json"],
            root,
            Duration::from_secs(20),
        )
        .map(drop)
        .map_err(|e| anyhow!("Orca did not take it: {e}."))
    }

    fn start(&self, root: &Path, title: &str, brief: &str) -> Result<()> {
        let bin = self.bin.as_deref().context("Orca is not installed here.")?;
        let slug: String = title
            .to_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .take(5)
            .collect::<Vec<_>>()
            .join("-");
        let name = format!("--name=be9-{slug}-{}", be9_core::now() % 100_000);
        let repo = format!("--repo=path:{}", root.display());
        let prompt = format!("--prompt={brief}");
        let agent = if which("claude").is_none() && which("codex").is_some() {
            "--agent=codex"
        } else {
            "--agent=claude"
        };
        call(
            bin,
            &["worktree", "create", &repo, &name, agent, &prompt, "--json"],
            root,
            Duration::from_secs(90),
        )
        .map(drop)
        .map_err(|e| anyhow!("Orca did not start it: {e}."))
    }
}
