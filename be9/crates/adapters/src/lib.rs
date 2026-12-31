//! Be9's doors to the tools that do the work. Each tool sits behind [`Adapter`].
//! Reading never changes anything. Only [`perform`] acts, and only on what the person pressed.

pub mod claude;
pub mod codex;
mod common;
mod import;
pub mod orca;
pub mod t3;

use anyhow::{Context, Result, anyhow, bail};
use be9_core::{Act, Event, Observation, Plan, Session, SessionState, Snapshot, Status, Store};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
};

pub trait Adapter: Send + Sync {
    /// "claude", "codex", "t3", "orca": what the person types.
    fn id(&self) -> &'static str;
    /// "Claude Code": what the person reads.
    fn name(&self) -> &'static str;
    /// Whether this machine has the tool.
    fn present(&self) -> bool;
    /// Whether it can be asked to act. Reading may work when this does not.
    fn installed(&self) -> bool {
        self.present()
    }
    /// Sessions and rounds of this project.
    fn observe(&self, root: &Path) -> Result<Observation>;
    /// Passes an instruction to a session.
    fn tell(&self, root: &Path, session: &Session, text: &str) -> Result<()>;
    /// Starts new work with this instruction.
    fn start(&self, root: &Path, title: &str, brief: &str) -> Result<()>;
}

/// Every tool Be9 knows, in the order it prefers them.
pub fn adapters() -> Vec<Box<dyn Adapter>> {
    vec![
        Box::new(claude::Claude::default()),
        Box::new(codex::Codex::default()),
        Box::new(t3::T3::default()),
        Box::new(orca::Orca::default()),
    ]
}

/// Everything every present tool shows for this project. A tool that fails is named in `problems`.
pub fn observe(root: &Path) -> Observation {
    observe_with(&adapters(), root)
}

/// [`observe`] with chosen adapters.
pub fn observe_with(adapters: &[Box<dyn Adapter>], root: &Path) -> Observation {
    let root: PathBuf = std::path::absolute(root).unwrap_or_else(|_| root.into());
    let root = root.as_path();
    let results: Vec<(&str, Result<Observation>)> = std::thread::scope(|s| {
        let running: Vec<_> = adapters
            .iter()
            .filter(|a| a.present())
            .map(|a| (a.name(), s.spawn(move || a.observe(root))))
            .collect();
        running
            .into_iter()
            .map(|(name, t)| {
                (
                    name,
                    t.join().unwrap_or_else(|_| Err(anyhow!("its reader stopped unexpectedly"))),
                )
            })
            .collect()
    });
    let mut all = Observation::default();
    for (name, result) in results {
        match result {
            Ok(o) => {
                all.sessions.extend(o.sessions);
                all.rounds.extend(o.rounds);
                all.problems.extend(o.problems);
            }
            Err(e) => all
                .problems
                .push(format!("{name} could not be read: {}.", e.to_string().trim_end_matches('.'))),
        }
    }
    merge(&mut all);
    all
}

/// Marks a hint in which an orchestrator names the agent running inside its session.
const KIND: &str = "\u{1}kind:";
/// Two records of one session are never further apart than this.
const SAME: i64 = 600;

/// The orchestrator's own id for a session that now goes by the agent's id.
static HANDLES: LazyLock<Mutex<HashMap<(String, String), String>>> = LazyLock::new(Default::default);

fn handle(tool: &str, session: &str) -> String {
    HANDLES
        .lock()
        .unwrap()
        .get(&(tool.to_string(), session.to_string()))
        .cloned()
        .unwrap_or_else(|| session.into())
}

/// An agent inside T3 Code or Orca is seen twice: by its transcript and by the orchestrator.
/// Neither orchestrator names the transcript's id, so they are matched by agent, folder and time,
/// and only where the orchestrator has a single session of that agent in that folder.
fn merge(seen: &mut Observation) {
    let kind = |s: &Session| s.hints.iter().find_map(|h| h.strip_prefix(KIND)).map(String::from);
    let tool_of = |k: &str| match k {
        "claude" => "Claude Code",
        "codex" => "Codex",
        _ => "",
    };
    let (outer, mut inner): (Vec<Session>, Vec<Session>) = std::mem::take(&mut seen.sessions)
        .into_iter()
        .partition(|s| s.tool == "T3 Code" || s.tool == "Orca");
    let mut out = vec![];
    for o in &outer {
        let k = kind(o);
        let alone = outer.iter().filter(|x| kind(x) == k && x.cwd == o.cwd).count() == 1;
        let found = k.as_deref().filter(|_| alone).and_then(|k| {
            inner
                .iter()
                .enumerate()
                .filter(|(_, s)| s.tool == tool_of(k) && s.cwd == o.cwd && (s.last - o.last).abs() <= SAME)
                .min_by_key(|(_, s)| (s.last - o.last).abs())
                .map(|(i, _)| i)
        });
        let mut s = o.clone();
        if let Some(i) = found {
            let agent = inner.remove(i);
            HANDLES
                .lock()
                .unwrap()
                .insert((o.tool.clone(), agent.id.clone()), o.id.clone());
            s.id = agent.id;
            s.last = o.last.max(agent.last);
            s.state = [SessionState::Waiting, SessionState::Working]
                .into_iter()
                .find(|x| o.state == *x || agent.state == *x)
                .unwrap_or(SessionState::Idle);
            s.hints.extend(agent.hints);
        }
        out.push(s);
    }
    out.extend(inner);
    for s in &mut out {
        s.hints.retain(|h| !h.starts_with(KIND));
    }
    seen.sessions = out;
}

const PLAN_FIRST: &str = "\
Write the Be9 plan for this project, and build nothing yet. Run `be9 format` to see how a plan is written, \
then put it in .be9/project.toml: the intent in the person's words, two to four phases that can each be \
delivered and tested, the modules with their job and paths, and the tasks with what makes each one done. \
Mark as core only what a phase cannot ship without. When only the person can decide something, add it as a \
decision with options. Check your work with `be9 status`, then stop.
";

/// Carries out the acts of one button, in order. Returns one short sentence for the person.
/// `tool` picks the adapter for [`Act::Start`]; `None` uses the preferred one.
/// `Focus` and `Compose` belong to the views and are ignored here.
pub fn perform(store: &Store, snap: &Snapshot, acts: &[Act], tool: Option<&str>) -> Result<String> {
    perform_with(&adapters(), store, snap, acts, tool)
}

/// [`perform`] with chosen adapters.
pub fn perform_with(
    adapters: &[Box<dyn Adapter>],
    store: &Store,
    snap: &Snapshot,
    acts: &[Act],
    tool: Option<&str>,
) -> Result<String> {
    let mut said: Vec<String> = vec![];
    for act in acts {
        match act {
            Act::Log { event } => store.append("you", event.clone())?,
            Act::Tell { session, text } => {
                let s = snap.session(session).context("That session is gone.")?;
                let a = adapters.iter().find(|a| a.name() == s.tool && a.present());
                let a = a.with_context(|| format!("{} is not available here.", s.tool))?;
                // Only Claude Code and Codex explain themselves why a session cannot be told.
                if !s.can_tell && !matches!(a.id(), "claude" | "codex") {
                    bail!("Be9 has no way to tell this {} session.", s.tool);
                }
                if text.trim().is_empty() {
                    bail!("There is nothing to tell.");
                }
                a.tell(&store.root, s, text)?;
                store.append(
                    "you",
                    Event::Told {
                        tool: s.tool.clone(),
                        session: s.id.clone(),
                        task: s.task.clone(),
                    },
                )?;
                said.push(format!("Sent to {}.", s.tool));
            }
            Act::Start { .. } | Act::Begin { .. } => {
                let (task, words) = match act {
                    Act::Begin { task, text } => (task.as_ref(), Some(text.as_str())),
                    Act::Start { task } => (Some(task), None),
                    _ => unreachable!(),
                };
                let (title, mut brief) = match task {
                    Some(id) => {
                        let brief = snap.brief(id).with_context(|| format!("There is no task {id}."))?;
                        (snap.task(id).map(|t| format!("{id} {}", t.task.title)).unwrap_or_default(), brief)
                    }
                    None => ("Plan".to_string(), PLAN_FIRST.to_string()),
                };
                if let Some(w) = words.filter(|w| !w.trim().is_empty()) {
                    brief += &format!("\nThe person's own words, just now: {w}\n");
                }
                let a = match tool {
                    Some(want) => adapters
                        .iter()
                        .find(|a| a.id().eq_ignore_ascii_case(want) || a.name().eq_ignore_ascii_case(want))
                        .with_context(|| format!("Be9 does not know a tool called {want}."))?,
                    None => adapters
                        .iter()
                        .find(|a| a.installed())
                        .context("No agent tool is installed here.")?,
                };
                if !a.installed() {
                    bail!("{} is not installed here.", a.name());
                }
                a.start(&store.root, &title, &brief)?;
                if let Some(id) = task {
                    let doing = Event::Status { task: id.clone(), status: Status::Doing };
                    store.append("you", doing)?;
                }
                said.push(match task {
                    Some(id) => format!("Started {} on {id}.", a.name()),
                    None => format!("{} is writing the plan.", a.name()),
                });
            }
            Act::Focus { .. } | Act::Compose { .. } => {}
        }
    }
    Ok(match said.len() {
        0 => "Saved.".into(),
        1 => said.remove(0),
        n => format!("{} And {} more.", said[0], n - 1),
    })
}

/// Turns a written plan (markdown) into a Be9 plan.
pub fn import_markdown(text: &str) -> Result<Plan> {
    import::markdown(text)
}
