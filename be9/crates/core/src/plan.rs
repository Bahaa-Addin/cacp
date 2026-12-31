//! The plan: the person's intent, broken into phases, modules, tasks and decisions.

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Project {
    pub name: String,
    /// One or two sentences. Everything is judged against this.
    pub intent: String,
    /// Id of the open phase. Empty means the first one.
    pub phase: String,
}

/// The thresholds behind every judgment. All of them can be changed in the plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    /// Rounds a task may take before Be9 says "enough", by size.
    pub rounds_small: u32,
    pub rounds_medium: u32,
    pub rounds_large: u32,
    /// How many recent rounds the course is judged on.
    pub window: usize,
    /// Fewer rounds than this is too few to judge.
    pub min_rounds: usize,
    /// Drifting when more than this share of the window did not move a core task.
    pub drift_share: f32,
    /// Stalled when an unfinished phase has had no round for this many hours.
    pub quiet_hours: i64,
}

impl Default for Limits {
    fn default() -> Self {
        Self { rounds_small: 3, rounds_medium: 5, rounds_large: 8, window: 12, min_rounds: 4, drift_share: 0.4, quiet_hours: 48 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase {
    pub id: String,
    pub name: String,
    /// What can be delivered and tested when the phase ships.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub promise: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    pub id: String,
    pub name: String,
    /// What this part is for, in one line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub job: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    /// Path prefixes, relative to the project. Used to tell whether a round stayed in its part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Size {
    S,
    #[default]
    M,
    L,
}

/// How much the phase depends on the task. A phase ships when its core tasks are done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weight {
    #[default]
    Core,
    Support,
    Polish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Owner {
    #[default]
    Agent,
    Person,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Todo,
    Doing,
    Review,
    Done,
    Dropped,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub phase: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub module: String,
    #[serde(default)]
    pub size: Size,
    #[serde(default)]
    pub weight: Weight,
    #[serde(default)]
    pub owner: Owner,
    /// Starting status. The log overrides it.
    #[serde(default)]
    pub status: Status,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub goal: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub done_when: Vec<String>,
    /// Commands that prove the task is done. Run only by `be9 check`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<String>,
    /// Paths this task may change, when that is narrower or wider than its module.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub touches: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub title: String,
    /// What happens if this is chosen, in one line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub then: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub id: String,
    pub question: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    #[serde(default, rename = "option")]
    pub options: Vec<Choice>,
    /// Index into `options`.
    #[serde(default)]
    pub recommended: usize,
    /// Tasks that cannot finish until this is answered.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holds: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Plan {
    pub project: Project,
    pub limits: Option<Limits>,
    #[serde(rename = "phase", skip_serializing_if = "Vec::is_empty")]
    pub phases: Vec<Phase>,
    #[serde(rename = "module", skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<Module>,
    #[serde(rename = "task", skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<Task>,
    #[serde(rename = "decision", skip_serializing_if = "Vec::is_empty")]
    pub decisions: Vec<Decision>,
}

impl Plan {
    pub fn parse(text: &str) -> Result<Self> {
        Ok(toml::from_str(text)?)
    }

    /// Adds another file's contents. A later file fills gaps but never overrides the project block.
    pub fn merge(&mut self, other: Plan) {
        if self.project.name.is_empty() {
            self.project = other.project;
        }
        self.limits = self.limits.take().or(other.limits);
        self.phases.extend(other.phases);
        self.modules.extend(other.modules);
        self.tasks.extend(other.tasks);
        self.decisions.extend(other.decisions);
    }

    pub fn limits(&self) -> Limits {
        self.limits.clone().unwrap_or_default()
    }

    /// Refuses a plan that would make the views lie: repeated ids, unknown references, loops.
    pub fn validate(&self) -> Result<()> {
        fn ids<'a>(what: &str, it: impl Iterator<Item = &'a str>) -> Result<HashSet<&'a str>> {
            let mut set = HashSet::new();
            for id in it {
                if id.is_empty() {
                    bail!("a {what} has an empty id");
                }
                if !set.insert(id) {
                    bail!("two {what}s have the id {id}");
                }
            }
            Ok(set)
        }
        let phases = ids("phase", self.phases.iter().map(|p| p.id.as_str()))?;
        let modules = ids("module", self.modules.iter().map(|m| m.id.as_str()))?;
        let tasks = ids("task", self.tasks.iter().map(|t| t.id.as_str()))?;
        ids("decision", self.decisions.iter().map(|d| d.id.as_str()))?;
        if !self.project.phase.is_empty() && !phases.contains(self.project.phase.as_str()) {
            bail!("the project's phase {} is not in the plan", self.project.phase);
        }
        for m in &self.modules {
            for n in &m.needs {
                if !modules.contains(n.as_str()) {
                    bail!("module {} needs {n}, which is not in the plan", m.id);
                }
            }
        }
        for t in &self.tasks {
            if !t.phase.is_empty() && !phases.contains(t.phase.as_str()) {
                bail!("task {} is in phase {}, which is not in the plan", t.id, t.phase);
            }
            if !t.module.is_empty() && !modules.contains(t.module.as_str()) {
                bail!("task {} is in module {}, which is not in the plan", t.id, t.module);
            }
            for n in &t.needs {
                if !tasks.contains(n.as_str()) {
                    bail!("task {} needs {n}, which is not in the plan", t.id);
                }
            }
        }
        for d in &self.decisions {
            validate_decision(d, |id| tasks.contains(id))?;
        }
        if let Some(l) = find_loop(self.tasks.iter().map(|t| (t.id.as_str(), &t.needs))) {
            bail!("these tasks wait on each other: {}", l.join(" → "));
        }
        if let Some(l) = find_loop(self.modules.iter().map(|m| (m.id.as_str(), &m.needs))) {
            bail!("these modules depend on each other: {}", l.join(" → "));
        }
        Ok(())
    }
}

pub fn validate_decision(d: &Decision, is_task: impl Fn(&str) -> bool) -> Result<()> {
    if d.options.len() > 4 {
        bail!("decision {} has more than four options", d.id);
    }
    if !d.options.is_empty() && d.recommended >= d.options.len() {
        bail!("decision {} recommends an option that does not exist", d.id);
    }
    if let Some(t) = d.holds.iter().find(|t| !is_task(t)) {
        bail!("decision {} holds {t}, which is not in the plan", d.id);
    }
    Ok(())
}

fn find_loop<'a>(nodes: impl Iterator<Item = (&'a str, &'a Vec<String>)>) -> Option<Vec<&'a str>> {
    let g: HashMap<&str, &Vec<String>> = nodes.collect();
    let mut done = HashSet::new();
    fn visit<'a>(n: &'a str, g: &HashMap<&'a str, &'a Vec<String>>, path: &mut Vec<&'a str>, done: &mut HashSet<&'a str>) -> bool {
        if done.contains(n) {
            return false;
        }
        if let Some(i) = path.iter().position(|p| *p == n) {
            path.drain(..i);
            path.push(n);
            return true;
        }
        path.push(n);
        for m in g.get(n).into_iter().flat_map(|v| v.iter()) {
            if visit(m, g, path, done) {
                return true;
            }
        }
        path.pop();
        done.insert(n);
        false
    }
    let mut keys: Vec<_> = g.keys().copied().collect();
    keys.sort();
    keys.into_iter().find_map(|n| {
        let mut path = vec![];
        visit(n, &g, &mut path, &mut done).then_some(path)
    })
}
