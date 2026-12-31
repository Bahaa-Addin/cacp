//! Reads and writes the `.be9` folder.

use crate::{Entry, Event, Observation, Plan, Snapshot, now};
use anyhow::{Context, Result, bail};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct Store {
    /// The project folder: the one that holds `.be9`.
    pub root: PathBuf,
}

impl Store {
    /// Looks for `.be9` in `from` and the folders above it.
    pub fn find(from: &Path) -> Result<Self> {
        let from = from.canonicalize().with_context(|| format!("{} does not exist", from.display()))?;
        for dir in from.ancestors() {
            if dir.join(".be9").is_dir() {
                return Ok(Self { root: dir.into() });
            }
        }
        bail!("No Be9 project here. Run `be9 init` in your project's folder.")
    }

    pub fn dir(&self) -> PathBuf {
        self.root.join(".be9")
    }

    pub fn log_path(&self) -> PathBuf {
        self.dir().join("log.jsonl")
    }

    pub fn plan(&self) -> Result<Plan> {
        let mut files: Vec<_> = fs::read_dir(self.dir())?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        // project.toml first: it owns the project block.
        files.sort_by_key(|p| (p.file_name().is_none_or(|n| n != "project.toml"), p.clone()));
        let mut plan = Plan::default();
        for f in files {
            let text = fs::read_to_string(&f)?;
            plan.merge(Plan::parse(&text).with_context(|| format!("{} could not be read", f.display()))?);
        }
        plan.validate()?;
        Ok(plan)
    }

    pub fn log(&self) -> Result<Vec<Entry>> {
        let text = match fs::read_to_string(self.log_path()) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(e.into()),
        };
        text.lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
            .map(|(i, l)| serde_json::from_str(l).with_context(|| format!("line {} of the log could not be read", i + 1)))
            .collect()
    }

    pub fn append(&self, by: &str, event: Event) -> Result<()> {
        self.append_at(now(), by, event)
    }

    pub fn append_at(&self, at: i64, by: &str, event: Event) -> Result<()> {
        // One write call per line, so that two processes appending together never mix lines.
        let mut line = serde_json::to_string(&Entry { at, by: by.into(), event })?;
        line.push('\n');
        fs::OpenOptions::new().create(true).append(true).open(self.log_path())?.write_all(line.as_bytes())?;
        Ok(())
    }

    pub fn snapshot(&self, seen: &Observation) -> Result<Snapshot> {
        Ok(Snapshot::build(&self.plan()?, &self.log()?, seen, now()))
    }

    /// Saves finished rounds the log does not have yet, so that they outlive the agent's own files.
    pub fn record(&self, seen: &Observation) -> Result<usize> {
        let known: std::collections::HashSet<String> = self
            .log()?
            .into_iter()
            .filter_map(|e| if let Event::Round(r) = e.event { Some(r.id) } else { None })
            .collect();
        let mut n = 0;
        for r in seen.rounds.iter().filter(|r| r.ended > 0 && !known.contains(&r.id)) {
            self.append_at(r.ended, &r.tool, Event::Round(r.clone()))?;
            n += 1;
        }
        Ok(n)
    }
}
