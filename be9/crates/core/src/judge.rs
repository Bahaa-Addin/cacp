//! The fixed rules. No model is asked anything here: the same plan and log always give the same call,
//! and every call carries the reason a person can check.

use crate::{
    Round,
    plan::{Limits, Plan, Status, Task, Weight},
};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Call {
    /// Moves the open phase toward shipping.
    OnCourse,
    /// Real work, but not what the phase needs now.
    Side,
    /// Outside the task's own part, or not part of the plan at all.
    Off,
}

impl Call {
    pub fn label(self) -> &'static str {
        match self {
            Call::OnCourse => "on course",
            Call::Side => "side work",
            Call::Off => "off course",
        }
    }
}

/// A round with its call.
#[derive(Debug, Clone, Serialize)]
pub struct Judged {
    #[serde(flatten)]
    pub round: Round,
    pub call: Call,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Heading {
    JustStarting,
    /// The person just stepped in or a phase just opened, so the count began again.
    Watching,
    OnCourse,
    Drifting,
    Stalled,
    ReadyToShip,
}

impl Heading {
    pub fn label(self) -> &'static str {
        match self {
            Heading::JustStarting => "Just starting",
            Heading::Watching => "Watching",
            Heading::OnCourse => "On course",
            Heading::Drifting => "Drifting",
            Heading::Stalled => "Stalled",
            Heading::ReadyToShip => "Ready to ship",
        }
    }
}

/// Where the project is heading, with the counts and thresholds that decided it.
#[derive(Debug, Clone, Serialize)]
pub struct Course {
    pub heading: Heading,
    /// One sentence: the heading and its deciding fact.
    pub verdict: String,
    pub on_course: usize,
    pub side: usize,
    pub off: usize,
    /// Drifting starts when `side + off` is more than this share of the counted rounds.
    pub drift_share: f32,
    pub min_rounds: usize,
    /// The commonest reason among the side and off rounds.
    pub main_reason: Option<String>,
}

impl Course {
    pub fn counted(&self) -> usize {
        self.on_course + self.side + self.off
    }
}

/// What was true at the moment a round ended.
pub(crate) struct Moment<'a> {
    pub plan: &'a Plan,
    pub task: Option<&'a Task>,
    /// Index of the open phase at that time.
    pub open: usize,
    pub status: &'a HashMap<String, Status>,
    /// The log said the task was done before this round. A status written in the plan carries no date, so it does not count.
    pub finished: bool,
    /// Rounds the task had used, this one included.
    pub used: u32,
    pub limit: u32,
}

pub(crate) fn judge(round: &Round, m: &Moment) -> (Call, String) {
    let plan = m.plan;
    let inside = |paths: &[String], file: &str| {
        paths.iter().any(|p| {
            let p = p.trim_end_matches('/');
            file == p || file.strip_prefix(p).is_some_and(|rest| rest.starts_with('/'))
        })
    };
    let Some(task) = m.task else {
        let open = plan.phases.get(m.open).map(|p| p.id.as_str()).unwrap_or_default();
        let in_phase = plan.modules.iter().any(|module| {
            plan.tasks.iter().any(|t| t.phase == open && t.module == module.id)
                && round.files.iter().any(|f| inside(&module.paths, f))
        });
        let known = plan.modules.iter().any(|m| !m.paths.is_empty());
        return if in_phase || !known {
            (Call::Side, "Not tied to any task.".into())
        } else {
            (Call::Off, "Not tied to any task, and outside every part this phase needs.".into())
        };
    };

    let module = plan.modules.iter().find(|x| x.id == task.module);
    let allowed: Vec<String> = task.touches.iter().chain(module.into_iter().flat_map(|x| &x.paths)).cloned().collect();
    if !allowed.is_empty() && !round.files.is_empty() {
        let outside = round.files.iter().filter(|f| !inside(&allowed, f)).count();
        if outside * 2 > round.files.len() {
            let part = module.map(|x| x.name.as_str()).unwrap_or("its part");
            return (Call::Off, format!("{outside} of {} changed files are outside {part}.", round.files.len()));
        }
    }

    let phase_of = |t: &Task| plan.phases.iter().position(|p| p.id == t.phase).unwrap_or(0);
    let status_of = |t: &Task| m.status.get(&t.id).copied().unwrap_or(t.status);
    if phase_of(task) > m.open {
        return (Call::Side, format!("Belongs to a later phase, {}.", plan.phases[phase_of(task)].name));
    }
    if m.finished {
        return (Call::Side, "The task was already done.".into());
    }
    if m.used > m.limit {
        return (Call::Side, format!("Round {} on a task with a limit of {}.", m.used, m.limit));
    }
    let core_open = plan
        .tasks
        .iter()
        .filter(|t| phase_of(t) == m.open && t.weight == Weight::Core && matches!(status_of(t), Status::Todo | Status::Doing))
        .count();
    let core_waiting = plan
        .tasks
        .iter()
        .filter(|t| {
            phase_of(t) == m.open
                && t.weight == Weight::Core
                && t.owner == crate::Owner::Agent
                && status_of(t) == Status::Todo
                && t.needs.iter().all(|n| m.status.get(n) == Some(&Status::Done) || plan.tasks.iter().any(|x| &x.id == n && status_of(x) == Status::Done))
        })
        .count();
    match task.weight {
        Weight::Polish if core_open > 0 => {
            (Call::Side, format!("Polish, while {} still open.", count(core_open, "core task is", "core tasks are")))
        }
        Weight::Support if core_waiting > 0 => {
            (Call::Side, format!("Support work, while {} ready and not started.", count(core_waiting, "core task is", "core tasks are")))
        }
        Weight::Core => (Call::OnCourse, "Moved a core task.".into()),
        _ => (Call::OnCourse, "No core task was waiting.".into()),
    }
}

pub(crate) fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub(crate) struct Facts<'a> {
    pub limits: &'a Limits,
    /// Rounds that count: the window, after the last time the person answered a drift.
    pub recent: &'a [Judged],
    pub phase: Option<&'a str>,
    pub core_total: usize,
    pub core_left: usize,
    pub all_shipped: bool,
    pub last_round: Option<i64>,
    /// Earlier rounds exist that no longer count.
    pub again: bool,
    pub now: i64,
}

pub(crate) fn course(f: Facts) -> Course {
    let n = |c: Call| f.recent.iter().filter(|j| j.call == c).count();
    let (on_course, side, off) = (n(Call::OnCourse), n(Call::Side), n(Call::Off));
    let total = f.recent.len();
    let not_core = side + off;
    let mut reasons: Vec<(String, usize)> = vec![];
    for j in f.recent.iter().filter(|j| j.call != Call::OnCourse) {
        match reasons.iter_mut().find(|r| r.0 == j.reason) {
            Some(r) => r.1 += 1,
            None => reasons.push((j.reason.clone(), 1)),
        }
    }
    let main_reason = reasons.into_iter().rev().max_by_key(|r| r.1).map(|r| r.0);
    let quiet = f.last_round.map(|t| f.now - t);
    let (heading, verdict) = if f.all_shipped {
        (Heading::ReadyToShip, "Every phase has shipped.".into())
    } else if f.core_total > 0 && f.core_left == 0 {
        (Heading::ReadyToShip, format!("Ready to ship. Every core task of {} is done.", f.phase.unwrap_or("this phase")))
    } else if let Some(q) = quiet.filter(|q| *q > f.limits.quiet_hours * 3600) {
        (Heading::Stalled, format!("Stalled. No round has landed in {}.", crate::duration(q)))
    } else if total < f.limits.min_rounds {
        let rounds = if total == 0 { "No rounds".into() } else { count(total, "round", "rounds") };
        match f.again {
            true => (Heading::Watching, format!("Watching. {rounds} since the count began again, too few to judge.")),
            false => (Heading::JustStarting, format!("Just starting. {rounds} so far, too few to judge.")),
        }
    } else if not_core as f32 > f.limits.drift_share * total as f32 {
        let what = match (side, off) {
            (_, 0) => "side work",
            (0, _) => "off course",
            _ => "side work or off course",
        };
        (Heading::Drifting, format!("Drifting. {not_core} of the last {total} rounds were {what}."))
    } else {
        (Heading::OnCourse, format!("On course. {on_course} of the last {total} rounds moved this phase."))
    };
    Course { heading, verdict, on_course, side, off, drift_share: f.limits.drift_share, min_rounds: f.limits.min_rounds, main_reason }
}
