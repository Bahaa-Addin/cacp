//! Reading the project, off the main thread. Also the in-memory projects.

use be9_core::*;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

/// What one look at the project brought back.
pub struct Loaded {
    pub store: Store,
    pub plan: anyhow::Result<Plan>,
    pub log: Vec<Entry>,
    pub seen: Observation,
}

pub struct Watcher {
    path: PathBuf,
    store: Option<Store>,
    stamp: Vec<(PathBuf, Option<SystemTime>, u64)>,
    seen: Observation,
    looked: Option<Instant>,
}

impl Watcher {
    pub fn new(path: PathBuf) -> Self {
        Self { path, store: None, stamp: vec![], seen: Observation::default(), looked: None }
    }

    /// Files are checked every time, agents every two seconds. `None` when nothing can have changed.
    /// A project that appears later is picked up too.
    pub fn look(&mut self) -> Option<Loaded> {
        if self.store.is_none() {
            self.store = Store::find(&self.path).ok();
        }
        let store = self.store.clone()?;
        let mut fresh = false;
        if self.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            self.seen = be9_adapters::observe(&store.root);
            if let Err(e) = store.record(&self.seen) {
                self.seen.problems.push(format!("New rounds could not be saved: {e}"));
            }
            self.looked = Some(Instant::now());
            fresh = true;
        }
        let stamp = stamp(&store.dir());
        if stamp == self.stamp && !fresh {
            return None;
        }
        self.stamp = stamp;
        let mut seen = self.seen.clone();
        let log = store.log().unwrap_or_else(|e| {
            seen.problems.insert(0, format!("The log could not be read: {e}"));
            vec![]
        });
        Some(Loaded { plan: store.plan(), log, seen, store })
    }
}

fn stamp(dir: &Path) -> Vec<(PathBuf, Option<SystemTime>, u64)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter_map(|e| e.metadata().ok().map(|m| (e.path(), m.modified().ok(), m.len())))
        .collect();
    v.sort();
    v
}

/// Words the person wrote for work that no session is on yet.
pub struct Fresh {
    pub task: Option<String>,
    pub text: String,
}

const PLAN_FIRST: &str = "Do not build anything yet. First write the plan for this project into the .be9 folder: \
phases that can each ship, the parts of the system, and the tasks, with what makes each one done. \
Run `be9 --help` to see how. Ask with `be9 ask` when only the person can decide something. Then stop.";

/// Starts an agent with the task's brief and the person's own words.
pub fn start_with(store: &Store, snap: &Snapshot, m: &Fresh) -> anyhow::Result<String> {
    let all = be9_adapters::adapters();
    let Some(a) = all.iter().find(|a| a.present()) else { anyhow::bail!("No agent tool is installed here.") };
    let (title, brief) = match &m.task {
        Some(id) => {
            let title = snap.task(id).map(|t| format!("{id} {}", t.task.title)).unwrap_or_default();
            (title, format!("{}\nFrom the person, just now: {}\n", snap.brief(id).unwrap_or_default(), m.text))
        }
        None => ("Plan".to_string(), format!("What the person wants built: {}\n\n{PLAN_FIRST}\n", m.text)),
    };
    a.start(&store.root, &title, &brief)?;
    if let Some(id) = &m.task {
        store.append("you", Event::Status { task: id.clone(), status: Status::Doing })?;
    }
    Ok(format!("Started {}.", a.name()))
}

/// The system asks apps to keep still.
pub fn prefers_still() -> bool {
    cfg!(target_os = "macos")
        && std::process::Command::new("defaults")
            .args(["read", "com.apple.universalaccess", "reduceMotion"])
            .output()
            .is_ok_and(|o| o.stdout.starts_with(b"1"))
}

/// A made-up plan with `modules` modules and `tasks` tasks, for looking at scale.
pub fn large(modules: usize, tasks: usize) -> Plan {
    let words = ["Reader", "Writer", "Index", "Cache", "Search", "Export", "Import", "Login", "Billing", "Notices", "Layout", "Charts", "Sync"];
    let verbs = ["Shape", "Load", "Save", "Check", "Show", "Merge", "Speed up", "Test"];
    let mut plan = Plan {
        project: Project { name: "Atlas".into(), intent: "Every record of the company in one place, found in a second.".into(), phase: "P3".into() },
        ..Default::default()
    };
    for (i, name) in ["Skeleton", "Records", "Search", "Sharing", "Billing", "Polish"].iter().enumerate() {
        plan.phases.push(Phase { id: format!("P{}", i + 1), name: name.to_string(), promise: "Someone outside the team can use it for a day without asking for help.".into() });
    }
    for i in 0..modules {
        let needs = match i {
            0..=3 => vec![],
            _ => vec![format!("m{}", i / 2 - 1), format!("m{}", i - 3)],
        };
        plan.modules.push(Module { id: format!("m{i}"), name: words[i % words.len()].to_string() + &if i < words.len() { String::new() } else { format!(" {}", i / words.len() + 1) }, job: "Keeps its own promise and nothing else.".into(), needs, paths: vec![format!("src/m{i}")] });
    }
    for i in 0..tasks {
        let phase = i * 6 / tasks;
        let status = match (phase, i % 5) {
            (0 | 1, _) => Status::Done,
            (2, 0 | 1) => Status::Done,
            (2, 2) => Status::Doing,
            (2, 3) if i % 2 == 0 => Status::Review,
            _ => Status::Todo,
        };
        plan.tasks.push(Task {
            id: format!("T-{i}"),
            title: format!("{} the {}", verbs[i % verbs.len()], words[(i * 7) % words.len()].to_lowercase()),
            phase: format!("P{}", phase + 1),
            module: format!("m{}", (i * 5) % modules),
            size: [Size::S, Size::M, Size::M, Size::L][i % 4],
            weight: [Weight::Core, Weight::Core, Weight::Support, Weight::Core, Weight::Polish][(i / 2) % 5],
            owner: if i % 17 == 9 { Owner::Person } else { Owner::Agent },
            status,
            needs: if i > 3 { vec![format!("T-{}", i - 1 - i % 3), format!("T-{}", i / 2)].into_iter().filter(|x| *x != format!("T-{i}")).collect() } else { vec![] },
            ..Default::default()
        });
        let t = plan.tasks.last_mut().unwrap();
        t.needs.dedup();
    }
    plan
}

/// Rounds and sessions for [`large`].
pub fn large_history(plan: &Plan, now: i64) -> (Vec<Entry>, Observation) {
    let live: Vec<&Task> = plan.tasks.iter().filter(|t| t.status == Status::Doing).collect();
    let tools = ["Claude Code", "Codex", "T3 Code", "Orca"];
    let mut log = vec![];
    for i in 0..60i64 {
        let k = ((i * 7) % 10) as usize;
        let t = live[k % live.len()];
        let ended = now - (60 - i) * 420;
        log.push(Entry {
            at: ended,
            by: tools[k % 4].into(),
            event: Event::Round(Round { id: format!("r{i}"), tool: tools[k % 4].into(), session: format!("s{k}"), task: Some(t.id.clone()), started: ended - 300, ended, files: vec![format!("src/{}/a.rs", if i % 11 == 0 { "elsewhere" } else { &t.module })], commands: 2 }),
        });
    }
    let sessions = (0..10usize)
        .map(|k| Session {
            id: format!("s{k}"),
            tool: tools[k % 4].into(),
            state: [SessionState::Working, SessionState::Waiting, SessionState::Working, SessionState::Idle][k % 4],
            last: now - 60 * k as i64 * 3,
            task: Some(live[k % live.len()].id.clone()),
            can_tell: true,
            ..Default::default()
        })
        .collect();
    (log, Observation { sessions, ..Default::default() })
}
