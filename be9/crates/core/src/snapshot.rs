//! What it all means now. Views draw this and nothing else.

use crate::{
    duration,
    judge::{self, Course, Facts, Heading, Judged, Moment, count},
    log::{Entry, Event, FindingLevel, Round},
    plan::*,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// What the adapters saw on this machine a moment ago.
#[derive(Debug, Clone, Default)]
pub struct Observation {
    pub sessions: Vec<Session>,
    pub rounds: Vec<Round>,
    /// Tools that could not be read, in one line each. Shown, never hidden.
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionState {
    Working,
    /// Stopped on a question or a permission only the person can answer.
    Waiting,
    #[default]
    Idle,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Session {
    pub id: String,
    /// "Claude Code", "Codex", "T3 Code", "Orca".
    pub tool: String,
    pub title: String,
    pub cwd: String,
    pub state: SessionState,
    pub last: i64,
    /// Filled by the core from `hints`, unless the adapter knows it.
    pub task: Option<String>,
    /// Text that may name a task: the branch, the first instruction.
    #[serde(skip)]
    pub hints: Vec<String>,
    /// False when Be9 can see this session but has no way to pass it an instruction.
    pub can_tell: bool,
}

/// Where a task stands for the person looking at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Standing {
    /// In a phase that has not opened yet.
    Later,
    Blocked,
    Ready,
    Doing,
    Review,
    Done,
}

#[derive(Debug, Clone, Serialize)]
pub struct TaskView {
    #[serde(flatten)]
    pub task: Task,
    pub standing: Standing,
    /// "Blocked by Round judge", "Doing, round 4 of 6".
    pub standing_text: String,
    /// Unfinished tasks and open decisions it waits on.
    pub blocked_by: Vec<String>,
    /// Tasks that need this one directly.
    pub unlocks: Vec<String>,
    /// Every unfinished task downstream, however far.
    pub unlocks_all: usize,
    pub rounds: u32,
    pub limit: u32,
    pub gaps: Vec<String>,
    pub blockers: Vec<String>,
    /// Latest `be9 check`: passed and total.
    pub check: Option<(u32, u32)>,
    /// Sessions on this task, most recent first.
    pub sessions: Vec<String>,
    pub last: Option<i64>,
    /// True when the top of the queue or anything in it points here.
    pub needs_you: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PhaseView {
    #[serde(flatten)]
    pub phase: Phase,
    pub open: bool,
    pub shipped: bool,
    pub core_done: usize,
    pub core_total: usize,
    pub done: usize,
    pub total: usize,
    /// Known gaps across the phase's tasks.
    pub gaps: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModuleView {
    #[serde(flatten)]
    pub module: Module,
    /// 0 for a module that depends on nothing.
    pub depth: usize,
    pub needed_by: Vec<String>,
    /// Ids, ordered done, review, doing, ready, blocked, later.
    pub tasks: Vec<String>,
    pub done: usize,
    /// Rounds in the current window that landed here.
    pub recent_rounds: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecisionView {
    #[serde(flatten)]
    pub decision: Decision,
    pub asked_by: String,
    pub answered: bool,
    pub choice: Option<usize>,
    pub note: String,
    /// Nothing in the open phase waits for it, so it stays out of the queue.
    pub can_wait: bool,
    pub unlocks_all: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Ship,
    Decision,
    Waiting,
    Drift,
    Enough,
    Stalled,
    Yours,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Ship => "Ship",
            Kind::Decision => "Decision",
            Kind::Waiting => "Waiting",
            Kind::Drift => "Drift",
            Kind::Enough => "Enough",
            Kind::Stalled => "Stalled",
            Kind::Yours => "Yours",
        }
    }
}

/// One thing a button does.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Act {
    /// Write this to the log.
    Log { event: Event },
    /// Pass an instruction to a session.
    Tell { session: String, text: String },
    /// Start an agent on a task, with the brief from [`Snapshot::brief`].
    Start { task: String },
    /// Start an agent with the person's own words: on a task, or, without one, on writing the plan.
    Begin { task: Option<String>, text: String },
    /// Open the decision in focus mode.
    Focus { decision: String },
    /// Open the tell line, aimed at this session.
    Compose { session: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct Action {
    pub label: String,
    /// Done in order.
    pub acts: Vec<Act>,
}

/// An instruction the person passed on. Its words are not kept.
#[derive(Debug, Clone, Serialize)]
pub struct Told {
    pub at: i64,
    pub tool: String,
    pub session: String,
    pub task: Option<String>,
}

/// One thing that needs the person.
#[derive(Debug, Clone, Serialize)]
pub struct Attention {
    /// Stable while the reason lasts, so a view can keep its place.
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub why: String,
    pub task: Option<String>,
    pub decision: Option<String>,
    pub unlocks: Vec<String>,
    /// The first one is the recommended one.
    pub actions: Vec<Action>,
    #[serde(skip)]
    rank: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub at: i64,
    pub project: Project,
    pub course: Course,
    /// Ranked: the first is the one thing to do now.
    pub attention: Vec<Attention>,
    /// Id of the open phase.
    pub open_phase: Option<String>,
    pub phases: Vec<PhaseView>,
    pub modules: Vec<ModuleView>,
    pub tasks: Vec<TaskView>,
    pub decisions: Vec<DecisionView>,
    /// Oldest first.
    pub rounds: Vec<Judged>,
    /// Oldest first.
    pub told: Vec<Told>,
    /// Working, then waiting, then idle; most recent first within each.
    pub sessions: Vec<Session>,
    /// The longest unfinished chain of core tasks in the open phase, first to do first.
    pub critical: Vec<String>,
    /// Ready tasks an agent could start, best first.
    pub next: Vec<String>,
    pub problems: Vec<String>,
}

/// Finds a task id inside free text, as a whole word, ignoring case. The longest match wins.
pub fn find_task(text: &str, plan: &Plan) -> Option<String> {
    let hay = text.to_lowercase();
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    plan.tasks
        .iter()
        .filter(|t| {
            let id = t.id.to_lowercase();
            hay.match_indices(&id).any(|(i, _)| edge(hay[..i].chars().next_back()) && edge(hay[i + id.len()..].chars().next()))
        })
        .max_by_key(|t| t.id.len())
        .map(|t| t.id.clone())
}

#[derive(Default)]
struct Answered {
    choice: Option<usize>,
    note: String,
}

impl Snapshot {
    pub fn build(plan: &Plan, log: &[Entry], seen: &Observation, now: i64) -> Self {
        let limits = plan.limits();
        let task_by_id: HashMap<&str, &Task> = plan.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
        let phase_index = |id: &str| plan.phases.iter().position(|p| p.id == id);
        let phase_of = |t: &Task| phase_index(&t.phase).unwrap_or(0);

        // Which session works on which task.
        let mut session_task: HashMap<String, String> = HashMap::new();
        for s in &seen.sessions {
            let task = s.task.clone().filter(|t| task_by_id.contains_key(t.as_str()));
            if let Some(t) = task.or_else(|| s.hints.iter().find_map(|h| find_task(h, plan))) {
                session_task.insert(s.id.clone(), t);
            }
        }
        for e in log {
            if let Event::Link { session, task } = &e.event
                && task_by_id.contains_key(task.as_str())
            {
                session_task.insert(session.clone(), task.clone());
            }
        }

        // One timeline: the log, plus rounds the adapters saw that are not in it yet.
        let logged: HashSet<&str> =
            log.iter().filter_map(|e| if let Event::Round(r) = &e.event { Some(r.id.as_str()) } else { None }).collect();
        let mut line: Vec<Entry> = log.to_vec();
        for r in seen.rounds.iter().filter(|r| r.ended > 0 && !logged.contains(r.id.as_str())) {
            line.push(Entry { at: r.ended, by: r.tool.clone(), event: Event::Round(r.clone()) });
        }
        line.sort_by_key(|e| e.at);

        // Replay. Each round is judged by what was true when it ended.
        let mut open = phase_index(&plan.project.phase).unwrap_or(0);
        let mut status: HashMap<String, Status> = plan.tasks.iter().map(|t| (t.id.clone(), t.status)).collect();
        let mut shipped: HashSet<String> = HashSet::new();
        let mut used: HashMap<String, u32> = HashMap::new();
        let mut allowed: HashMap<String, u32> = HashMap::new();
        let mut gaps: HashMap<String, Vec<String>> = HashMap::new();
        let mut blockers: HashMap<String, Vec<String>> = HashMap::new();
        let mut checks: HashMap<String, (u32, u32)> = HashMap::new();
        let mut last: HashMap<String, i64> = HashMap::new();
        let mut answers: HashMap<String, Answered> = HashMap::new();
        let mut asked: Vec<(Decision, String)> = plan.decisions.iter().map(|d| (d.clone(), "the plan".to_string())).collect();
        let mut rounds: Vec<Judged> = vec![];
        // Starting work ends the quiet, before its first round has landed.
        let mut started: Option<i64> = None;
        let mut told: Vec<Told> = vec![];
        let mut finished: HashSet<String> = HashSet::new();
        let mut counted_from = 0;
        let limit_of = |t: &Task, allowed: &HashMap<String, u32>| {
            let base = match t.size {
                Size::S => limits.rounds_small,
                Size::M => limits.rounds_medium,
                Size::L => limits.rounds_large,
            };
            base + allowed.get(&t.id).copied().unwrap_or(0)
        };
        for e in line {
            match e.event {
                Event::Status { task, status: s } => {
                    if s == Status::Done {
                        blockers.remove(&task);
                        finished.insert(task.clone());
                    } else {
                        finished.remove(&task);
                    }
                    if s == Status::Doing {
                        started = Some(e.at);
                    }
                    last.insert(task.clone(), e.at);
                    status.insert(task, s);
                }
                Event::Round(mut r) => {
                    r.ended = e.at;
                    let known = r.task.clone().filter(|t| task_by_id.contains_key(t.as_str()));
                    r.task = known.or_else(|| session_task.get(&r.session).cloned()).or_else(|| only_task_for(&r, plan, &status));
                    // Talking about the project is not work on it.
                    if r.task.is_none() && r.files.is_empty() {
                        continue;
                    }
                    let task = r.task.as_deref().and_then(|t| task_by_id.get(t).copied());
                    let n = task.map(|t| {
                        let n = used.entry(t.id.clone()).or_default();
                        *n += 1;
                        *n
                    });
                    let moment = Moment {
                        plan,
                        task,
                        open,
                        status: &status,
                        finished: task.is_some_and(|t| finished.contains(&t.id)),
                        used: n.unwrap_or(0),
                        limit: task.map_or(0, |t| limit_of(t, &allowed)),
                    };
                    let (call, reason) = judge::judge(&r, &moment);
                    if let Some(t) = task {
                        last.insert(t.id.clone(), e.at);
                        let s = status.entry(t.id.clone()).or_default();
                        if *s == Status::Todo {
                            *s = Status::Doing;
                        }
                    }
                    rounds.push(Judged { round: r, call, reason });
                }
                Event::Ask { decision } => {
                    asked.retain(|d| d.0.id != decision.id);
                    asked.push((decision, e.by));
                }
                Event::Answer { decision, choice, note } => {
                    answers.insert(decision, Answered { choice, note });
                }
                Event::Reopen { decision } => {
                    answers.remove(&decision);
                }
                Event::Finding { task, text, level: FindingLevel::Gap } => gaps.entry(task).or_default().push(text),
                Event::Finding { task, text, level: FindingLevel::Blocks } => {
                    if let Some(s) = status.get_mut(&task)
                        && matches!(s, Status::Done | Status::Review)
                    {
                        *s = Status::Doing;
                        finished.remove(&task);
                    }
                    blockers.entry(task).or_default().push(text);
                }
                Event::Allow { task, rounds } => *allowed.entry(task).or_default() += rounds,
                Event::Accept => counted_from = rounds.len(),
                Event::Check { task, passed, total } => {
                    checks.insert(task, (passed, total));
                }
                Event::Ship { phase } => {
                    if let Some(i) = phase_index(&phase) {
                        open = open.max((i + 1).min(plan.phases.len().saturating_sub(1)));
                    }
                    counted_from = rounds.len();
                    shipped.insert(phase);
                }
                Event::Phase { phase } => {
                    if let Some(i) = phase_index(&phase) {
                        open = i;
                        counted_from = rounds.len();
                    }
                }
                Event::Told { tool, session, task } => told.push(Told { at: e.at, tool, session, task }),
                Event::Link { .. } => {}
            }
        }

        let done = |id: &str| matches!(status.get(id), Some(Status::Done | Status::Dropped));
        let mut unlocks: HashMap<&str, Vec<&str>> = HashMap::new();
        for t in &plan.tasks {
            for n in &t.needs {
                unlocks.entry(n).or_default().push(&t.id);
            }
        }
        let downstream = |from: &[String], include: bool| -> Vec<String> {
            let mut out: Vec<String> = vec![];
            let mut todo: Vec<&str> = from.iter().rev().map(|s| s.as_str()).collect();
            let start: HashSet<&str> = todo.iter().copied().collect();
            let mut seen = HashSet::new();
            while let Some(id) = todo.pop() {
                if !seen.insert(id) {
                    continue;
                }
                if !done(id) && (include || !start.contains(id)) {
                    out.push(id.to_string());
                }
                todo.extend(unlocks.get(id).into_iter().flatten().rev());
            }
            out
        };

        let decisions: Vec<DecisionView> = asked
            .into_iter()
            .map(|(d, asked_by)| {
                let a = answers.get(&d.id);
                let live: Vec<&Task> = d.holds.iter().filter(|h| !done(h)).filter_map(|h| task_by_id.get(h.as_str()).copied()).collect();
                let can_wait = !d.holds.is_empty() && !live.iter().any(|t| phase_of(t) <= open);
                DecisionView {
                    asked_by,
                    answered: a.is_some(),
                    choice: a.and_then(|a| a.choice),
                    note: a.map(|a| a.note.clone()).unwrap_or_default(),
                    can_wait,
                    unlocks_all: downstream(&d.holds, true).len(),
                    decision: d,
                }
            })
            .collect();
        let pending = |task: &str| decisions.iter().filter(|d| !d.answered && d.decision.holds.iter().any(|h| h == task)).collect::<Vec<_>>();

        let mut sessions: Vec<Session> = seen.sessions.clone();
        for s in &mut sessions {
            s.task = session_task.get(&s.id).cloned();
        }
        sessions.sort_by_key(|s| {
            (
                match s.state {
                    SessionState::Working => 0,
                    SessionState::Waiting => 1,
                    SessionState::Idle => 2,
                },
                -s.last,
                s.id.clone(),
            )
        });

        let mut tasks: Vec<TaskView> = plan
            .tasks
            .iter()
            .filter(|t| status.get(&t.id) != Some(&Status::Dropped))
            .map(|t| {
                let s = status[&t.id];
                let open_needs: Vec<&str> = t.needs.iter().filter(|n| !done(n)).map(|n| n.as_str()).collect();
                let held = pending(&t.id);
                let standing = match s {
                    Status::Done | Status::Dropped => Standing::Done,
                    Status::Review => Standing::Review,
                    Status::Doing => Standing::Doing,
                    Status::Todo if phase_of(t) > open => Standing::Later,
                    Status::Todo if !open_needs.is_empty() || !held.is_empty() => Standing::Blocked,
                    Status::Todo => Standing::Ready,
                };
                let rounds = used.get(&t.id).copied().unwrap_or(0);
                let limit = limit_of(t, &allowed);
                let standing_text = match standing {
                    Standing::Later => "Later".into(),
                    Standing::Ready => "Ready".into(),
                    Standing::Review => "In review".into(),
                    Standing::Done => "Done".into(),
                    Standing::Doing if rounds == 0 => "Doing, no rounds yet".into(),
                    Standing::Doing => format!("Doing, round {rounds} of {limit}"),
                    Standing::Blocked => {
                        let first = open_needs
                            .first()
                            .map(|n| task_by_id[n].title.clone())
                            .or_else(|| held.first().map(|_| "a decision".to_string()))
                            .unwrap_or_default();
                        match open_needs.len() + held.len() {
                            1 => format!("Blocked by {first}"),
                            n => format!("Blocked by {first} and {} more", n - 1),
                        }
                    }
                };
                TaskView {
                    standing,
                    standing_text,
                    blocked_by: open_needs.iter().map(|s| s.to_string()).chain(held.iter().map(|d| d.decision.id.clone())).collect(),
                    unlocks: unlocks.get(t.id.as_str()).map(|v| v.iter().map(|s| s.to_string()).collect()).unwrap_or_default(),
                    unlocks_all: downstream(std::slice::from_ref(&t.id), false).len(),
                    rounds,
                    limit,
                    gaps: gaps.get(&t.id).cloned().unwrap_or_default(),
                    blockers: blockers.get(&t.id).cloned().unwrap_or_default(),
                    check: checks.get(&t.id).copied(),
                    sessions: sessions.iter().filter(|x| x.task.as_deref() == Some(&t.id)).map(|x| x.id.clone()).collect(),
                    last: last.get(&t.id).copied(),
                    needs_you: false,
                    task: t.clone(),
                }
            })
            .collect();

        let phases: Vec<PhaseView> = plan
            .phases
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let mine: Vec<&TaskView> = tasks.iter().filter(|t| phase_of(&t.task) == i).collect();
                let core: Vec<&&TaskView> = mine.iter().filter(|t| t.task.weight == Weight::Core).collect();
                PhaseView {
                    phase: p.clone(),
                    open: i == open,
                    shipped: shipped.contains(&p.id),
                    core_done: core.iter().filter(|t| t.standing == Standing::Done).count(),
                    core_total: core.len(),
                    done: mine.iter().filter(|t| t.standing == Standing::Done).count(),
                    total: mine.len(),
                    gaps: mine.iter().map(|t| t.gaps.len()).sum(),
                }
            })
            .collect();
        let open_view = phases.get(open);

        let from = counted_from.max(rounds.len().saturating_sub(limits.window));
        let recent = &rounds[from..];
        let course = judge::course(Facts {
            limits: &limits,
            recent,
            phase: open_view.map(|p| p.phase.name.as_str()),
            core_total: open_view.map_or(0, |p| p.core_total),
            core_left: open_view.map_or(0, |p| p.core_total - p.core_done),
            // Phases ship in order, and a plan may have been imported with its first ones behind it.
            all_shipped: phases.last().is_some_and(|p| p.shipped),
            again: counted_from > 0,
            last_round: rounds.iter().map(|r| r.round.ended).max().map(|t| t.max(started.unwrap_or(t))),
            now,
        });

        let modules = module_views(plan, &tasks, &rounds[rounds.len().saturating_sub(20)..]);
        let critical = critical_chain(&tasks, open_view.map(|p| p.phase.id.as_str()));
        let mut next: Vec<&TaskView> =
            tasks.iter().filter(|t| t.standing == Standing::Ready && t.task.owner == Owner::Agent && t.sessions.is_empty()).collect();
        next.sort_by_key(|t| (weight_rank(t.task.weight), std::cmp::Reverse(phase_of(&t.task)), std::cmp::Reverse(t.unlocks_all), t.task.id.clone()));
        let next: Vec<String> = next.into_iter().map(|t| t.task.id.clone()).collect();

        let mut snap = Snapshot {
            at: now,
            project: plan.project.clone(),
            course,
            attention: vec![],
            open_phase: open_view.map(|p| p.phase.id.clone()),
            phases,
            modules,
            tasks: vec![],
            decisions,
            rounds,
            told,
            sessions,
            critical,
            next,
            problems: seen.problems.clone(),
        };
        std::mem::swap(&mut snap.tasks, &mut tasks);
        snap.attention = snap.queue(open, &limits, from, &downstream, &phase_of);
        let pointed: HashSet<String> = snap.attention.iter().filter_map(|a| a.task.clone()).collect();
        for t in &mut snap.tasks {
            t.needs_you = pointed.contains(&t.task.id);
        }
        snap
    }

    fn queue(
        &self,
        open: usize,
        limits: &Limits,
        from: usize,
        downstream: &dyn Fn(&[String], bool) -> Vec<String>,
        phase_of: &dyn Fn(&Task) -> usize,
    ) -> Vec<Attention> {
        let mut out: Vec<Attention> = vec![];
        let action = |label: &str, acts: Vec<Act>| Action { label: label.into(), acts };
        let log = |event: Event| Act::Log { event };

        if let Some(p) = self.phases.get(open)
            && self.course.heading == Heading::ReadyToShip
            && !p.shipped
        {
            let rest = p.total - p.done;
            out.push(Attention {
                id: format!("ship:{}", p.phase.id),
                kind: Kind::Ship,
                title: match p.gaps {
                    0 => format!("{} is ready to ship.", p.phase.name),
                    n => format!("{} is ready to ship with {}.", p.phase.name, count(n, "known gap", "known gaps")),
                },
                why: match (rest, self.phases.get(open + 1)) {
                    (0, _) => "Every task is done.".into(),
                    (n, Some(_)) => format!("Every core task is done. The other {n} can go on beside the next phase."),
                    (n, None) => format!("Every core task is done. {} left, none of them core.", count(n, "task is", "tasks are")),
                },
                task: None,
                decision: None,
                unlocks: self.phases.get(open + 1).map_or(vec![], |n| {
                    self.tasks.iter().filter(|t| t.task.phase == n.phase.id && t.standing != Standing::Done).map(|t| t.task.id.clone()).collect()
                }),
                actions: vec![action("Ship it", vec![log(Event::Ship { phase: p.phase.id.clone() })])],
                rank: 9000,
            });
        }

        for d in self.decisions.iter().filter(|d| !d.answered && !d.can_wait) {
            let unlocks = downstream(&d.decision.holds, true);
            out.push(Attention {
                id: format!("decision:{}", d.decision.id),
                kind: Kind::Decision,
                title: d.decision.question.clone(),
                why: d.decision.why.clone(),
                task: d.decision.holds.iter().find(|h| self.task(h).is_some_and(|t| t.standing != Standing::Done)).cloned(),
                decision: Some(d.decision.id.clone()),
                rank: 8000 + unlocks.len().min(99),
                unlocks,
                actions: vec![action("Answer", vec![Act::Focus { decision: d.decision.id.clone() }])],
            });
        }

        for s in self.sessions.iter().filter(|s| s.state == SessionState::Waiting) {
            let task = s.task.as_deref().and_then(|t| self.task(t));
            out.push(Attention {
                id: format!("waiting:{}", s.id),
                kind: Kind::Waiting,
                title: format!("{} is waiting for you on {}.", s.tool, task.map_or(s.title.as_str(), |t| &t.task.title)),
                why: match duration(self.at - s.last).as_str() {
                    "now" => "It stopped a moment ago.".into(),
                    d => format!("It stopped {d} ago."),
                },
                task: s.task.clone(),
                decision: None,
                unlocks: s.task.clone().map_or(vec![], |t| downstream(&[t], false)),
                actions: if s.can_tell { vec![action("Reply", vec![Act::Compose { session: s.id.clone() }])] } else { vec![] },
                rank: 7000,
            });
        }

        if self.course.heading == Heading::Drifting {
            let phase = self.phases.get(open).map_or("the plan", |p| p.phase.name.as_str());
            let goal = self.critical.first().or(self.next.first()).cloned();
            let aim = goal.as_deref().and_then(|t| self.task(t)).map(|t| format!(" Next: {} ({}).", t.task.title, t.task.id)).unwrap_or_default();
            let strayed: HashSet<&str> =
                self.rounds[from..].iter().filter(|r| r.call != judge::Call::OnCourse).map(|r| r.round.session.as_str()).collect();
            let mut steer: Vec<Act> = self
                .sessions
                .iter()
                .filter(|s| s.can_tell && s.state != SessionState::Idle && strayed.contains(s.id.as_str()))
                .map(|s| Act::Tell { session: s.id.clone(), text: format!("Get back to {phase}. Finish only what its core tasks need, and note the rest as a known gap.{aim}") })
                .collect();
            if steer.is_empty()
                && let Some(t) = &goal
                && self.task(t).is_some_and(|t| t.task.owner == Owner::Agent && t.sessions.is_empty())
            {
                steer.push(Act::Start { task: t.clone() });
            }
            let mut actions = vec![];
            if !steer.is_empty() {
                steer.push(log(Event::Accept));
                actions.push(action("Steer back", steer));
            }
            actions.push(action("Let it run", vec![log(Event::Accept)]));
            out.push(Attention {
                id: "drift".into(),
                kind: Kind::Drift,
                title: format!("Agents are drifting from {phase}."),
                why: match &self.course.main_reason {
                    Some(r) => format!("{} of the last {} rounds. Mostly: {r}", self.course.side + self.course.off, self.course.counted()),
                    None => self.course.verdict.clone(),
                },
                unlocks: goal.clone().map_or(vec![], |t| downstream(&[t], false)),
                task: goal,
                decision: None,
                actions,
                rank: 6500,
            });
        }

        for t in self.tasks.iter().filter(|t| t.standing == Standing::Doing && t.rounds >= t.limit) {
            let id = t.task.id.clone();
            let live = t.sessions.first().and_then(|s| self.session(s)).filter(|s| s.can_tell && s.state != SessionState::Idle);
            let left = if t.blockers.is_empty() { "Stopped at its round limit.".to_string() } else { t.blockers.join(" ") };
            let mut stop = vec![
                log(Event::Finding { task: id.clone(), text: left, level: FindingLevel::Gap }),
                log(Event::Status { task: id.clone(), status: Status::Done }),
            ];
            if let Some(s) = live {
                stop.push(Act::Tell { session: s.id.clone(), text: format!("Stop here on {} ({id}). Commit what works, list what is left as known gaps, and do not start anything else.", t.task.title) });
            }
            let more = Action {
                label: "Give it 2 more rounds".into(),
                acts: vec![log(Event::Allow { task: id.clone(), rounds: t.rounds - t.limit + 2 })],
            };
            let stop = action("Stop here", stop);
            let unlocks = downstream(std::slice::from_ref(&id), false);
            // Something the phase cannot ship without is worth more rounds. The rest is not.
            let blocked = !t.blockers.is_empty() && t.task.weight == Weight::Core;
            out.push(Attention {
                id: format!("enough:{id}"),
                kind: Kind::Enough,
                title: format!("{} has used {}. Its limit is {}.", t.task.title, count(t.rounds as usize, "round", "rounds"), t.limit),
                why: match (blocked, unlocks.len()) {
                    (true, _) => format!("Still open: {}", t.blockers[0]),
                    (_, 0) => "Nothing waits for it. What is left can be a known gap.".into(),
                    (_, n) => format!("{} for it. What is left can be a known gap.", count(n, "task waits", "tasks wait")),
                },
                actions: if blocked { vec![more, stop] } else { vec![stop, more] },
                task: Some(id),
                decision: None,
                rank: 6000 + unlocks.len().min(99),
                unlocks,
            });
        }

        let quiet = limits.quiet_hours * 3600;
        if self.course.heading == Heading::Stalled {
            let task = self.critical.iter().chain(&self.next).find(|t| self.task(t).is_some_and(|t| t.standing == Standing::Ready || t.standing == Standing::Doing)).cloned();
            let title = task.as_deref().and_then(|t| self.task(t)).map(|t| t.task.title.clone());
            out.push(Attention {
                id: "stalled".into(),
                kind: Kind::Stalled,
                title: self.course.verdict.trim_start_matches("Stalled. ").to_string(),
                why: title.map_or("Nothing is ready to start.".into(), |t| format!("{t} is the next thing this phase needs.")),
                actions: task.iter().map(|t| action("Start it", vec![Act::Start { task: t.clone() }])).collect(),
                unlocks: task.clone().map_or(vec![], |t| downstream(&[t], false)),
                task,
                decision: None,
                rank: 5000,
            });
        } else {
            for t in self.tasks.iter().filter(|t| {
                t.standing == Standing::Doing && t.task.owner == Owner::Agent && t.rounds < t.limit && t.last.is_some_and(|l| self.at - l > quiet)
            }) {
                let id = t.task.id.clone();
                let s = t.sessions.first().and_then(|s| self.session(s)).filter(|s| s.can_tell);
                out.push(Attention {
                    id: format!("stalled:{id}"),
                    kind: Kind::Stalled,
                    title: format!("{} has not moved in {}.", t.task.title, duration(self.at - t.last.unwrap_or(self.at))),
                    why: "It is marked as being worked on.".into(),
                    actions: vec![match s {
                        Some(s) => action("Nudge", vec![Act::Tell { session: s.id.clone(), text: format!("Pick up {} ({id}) again and finish it, or say what stops you.", t.task.title) }]),
                        None => action("Start it", vec![Act::Start { task: id.clone() }]),
                    }],
                    unlocks: downstream(std::slice::from_ref(&id), false),
                    task: Some(id),
                    decision: None,
                    rank: 3000,
                });
            }
        }

        for t in self.tasks.iter().filter(|t| t.task.owner == Owner::Person && matches!(t.standing, Standing::Ready | Standing::Doing) && phase_of(&t.task) == open) {
            let id = t.task.id.clone();
            let unlocks = downstream(std::slice::from_ref(&id), false);
            out.push(Attention {
                id: format!("yours:{id}"),
                kind: Kind::Yours,
                title: format!("{} is yours to do.", t.task.title),
                why: if t.task.goal.is_empty() { t.task.done_when.first().cloned().unwrap_or_default() } else { t.task.goal.clone() },
                actions: vec![action("Mark done", vec![log(Event::Status { task: id.clone(), status: Status::Done })])],
                task: Some(id),
                decision: None,
                rank: 4000 + unlocks.len().min(99) + if t.task.weight == Weight::Core { 500 } else { 0 },
                unlocks,
            });
        }

        out.sort_by(|a, b| b.rank.cmp(&a.rank).then(a.id.cmp(&b.id)));
        out
    }

    pub fn task(&self, id: &str) -> Option<&TaskView> {
        self.tasks.iter().find(|t| t.task.id == id)
    }

    pub fn session(&self, id: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }

    pub fn decision(&self, id: &str) -> Option<&DecisionView> {
        self.decisions.iter().find(|d| d.decision.id == id)
    }

    pub fn module(&self, id: &str) -> Option<&ModuleView> {
        self.modules.iter().find(|m| m.module.id == id)
    }

    pub fn open(&self) -> Option<&PhaseView> {
        self.phases.iter().find(|p| p.open)
    }

    /// The task every perspective opens on: the top of the queue, else the latest one being worked on, else the next one.
    pub fn default_task(&self) -> Option<&str> {
        let top = self.attention.iter().find_map(|a| a.task.as_deref());
        let doing = self.tasks.iter().filter(|t| t.standing == Standing::Doing).max_by_key(|t| t.last).map(|t| t.task.id.as_str());
        top.or(doing).or(self.next.first().map(|s| s.as_str())).or(self.tasks.first().map(|t| t.task.id.as_str()))
    }

    /// The instruction an agent gets when it starts a task: the intent, the finish line, and when to stop.
    pub fn brief(&self, id: &str) -> Option<String> {
        let t = self.task(id)?;
        let mut s = format!("Be9 task {id}: {}\n", t.task.title);
        if !self.project.intent.is_empty() {
            s += &format!("\nThe project: {}\n", self.project.intent);
        }
        if let Some(p) = self.phases.iter().find(|p| p.phase.id == t.task.phase) {
            s += &format!("This phase, {}, ships when: {}\n", p.phase.name, p.phase.promise);
        }
        if !t.task.goal.is_empty() {
            s += &format!("Goal of this task: {}\n", t.task.goal);
        }
        if !t.task.done_when.is_empty() {
            s += "\nDone when:\n";
            for d in &t.task.done_when {
                s += &format!("- {d}\n");
            }
        }
        for d in self.decisions.iter().filter(|d| d.answered && d.decision.holds.iter().any(|h| h == id)) {
            let choice = d.choice.and_then(|c| d.decision.options.get(c)).map(|c| c.title.as_str()).unwrap_or(&d.note);
            s += &format!("\nAlready decided: {} {choice}\n", d.decision.question);
        }
        for b in &t.blockers {
            s += &format!("\nMust be fixed: {b}\n");
        }
        let module = self.module(&t.task.module);
        let paths: Vec<&str> = t.task.touches.iter().chain(module.into_iter().flat_map(|m| &m.module.paths)).map(|p| p.as_str()).collect();
        if !paths.is_empty() {
            s += &format!("\nStay inside: {}\n", paths.join(", "));
        }
        s += &format!(
            "\nWhen to stop: as soon as every \"Done when\" line is true. You have {} for this. \
             Do not polish, refactor or harden beyond those lines. Record anything else you notice with \
             `be9 gap {id} \"one line\"` and leave it.\n\
             If only the person can decide something, run `be9 ask \"question\" --option \"A\" --option \"B\" --holds {id}` and stop.\n\
             When it is done, run `be9 done {id}`.\n",
            count(t.limit.saturating_sub(t.rounds).max(1) as usize, "round", "rounds"),
        );
        Some(s)
    }
}

/// A round nobody tied to a task still counts for one when its files sit in a module
/// where exactly one task is being worked on.
fn only_task_for(r: &Round, plan: &Plan, status: &HashMap<String, Status>) -> Option<String> {
    let module = plan.modules.iter().find(|m| {
        !r.files.is_empty()
            && r.files.iter().all(|f| m.paths.iter().any(|p| f.strip_prefix(p.trim_end_matches('/')).is_some_and(|x| x.is_empty() || x.starts_with('/'))))
    })?;
    let mut doing = plan.tasks.iter().filter(|t| t.module == module.id && status.get(&t.id) == Some(&Status::Doing));
    let one = doing.next()?;
    doing.next().is_none().then(|| one.id.clone())
}

fn weight_rank(w: Weight) -> u8 {
    match w {
        Weight::Core => 0,
        Weight::Support => 1,
        Weight::Polish => 2,
    }
}

fn module_views(plan: &Plan, tasks: &[TaskView], recent: &[Judged]) -> Vec<ModuleView> {
    fn depth(id: &str, plan: &Plan, memo: &mut HashMap<String, usize>) -> usize {
        if let Some(d) = memo.get(id) {
            return *d;
        }
        let needs = plan.modules.iter().find(|m| m.id == id).map(|m| m.needs.clone()).unwrap_or_default();
        let d = needs.iter().map(|n| depth(n, plan, memo) + 1).max().unwrap_or(0);
        memo.insert(id.into(), d);
        d
    }
    let mut memo = HashMap::new();
    plan.modules
        .iter()
        .map(|m| {
            let mut mine: Vec<&TaskView> = tasks.iter().filter(|t| t.task.module == m.id).collect();
            mine.sort_by_key(|t| match t.standing {
                Standing::Done => 0,
                Standing::Review => 1,
                Standing::Doing => 2,
                Standing::Ready => 3,
                Standing::Blocked => 4,
                Standing::Later => 5,
            });
            ModuleView {
                depth: depth(&m.id, plan, &mut memo),
                needed_by: plan.modules.iter().filter(|x| x.needs.contains(&m.id)).map(|x| x.id.clone()).collect(),
                done: mine.iter().filter(|t| t.standing == Standing::Done).count(),
                recent_rounds: recent.iter().filter(|r| r.round.task.as_deref().is_some_and(|t| mine.iter().any(|x| x.task.id == t))).count(),
                tasks: mine.iter().map(|t| t.task.id.clone()).collect(),
                module: m.clone(),
            }
        })
        .collect()
}

fn critical_chain(tasks: &[TaskView], phase: Option<&str>) -> Vec<String> {
    let live: HashMap<&str, &TaskView> = tasks
        .iter()
        .filter(|t| t.standing != Standing::Done && t.task.weight == Weight::Core && Some(t.task.phase.as_str()) == phase)
        .map(|t| (t.task.id.as_str(), t))
        .collect();
    fn longest<'a>(id: &'a str, live: &HashMap<&'a str, &'a TaskView>, memo: &mut HashMap<&'a str, Vec<&'a str>>) -> Vec<&'a str> {
        if let Some(v) = memo.get(id) {
            return v.clone();
        }
        let mut best: Vec<&str> = vec![];
        for n in &live[id].task.needs {
            if let Some((k, _)) = live.get_key_value(n.as_str()) {
                let c = longest(k, live, memo);
                if c.len() > best.len() {
                    best = c;
                }
            }
        }
        best.push(id);
        memo.insert(id, best.clone());
        best
    }
    let mut memo = HashMap::new();
    let mut ids: Vec<&str> = live.keys().copied().collect();
    ids.sort();
    let mut best: Vec<&str> = vec![];
    for id in ids {
        let c = longest(id, &live, &mut memo);
        if c.len() > best.len() {
            best = c;
        }
    }
    best.into_iter().map(String::from).collect()
}
