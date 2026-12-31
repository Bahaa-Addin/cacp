//! What the person is looking at, and what their keys do to it. No drawing, no files, no agents:
//! anything that touches the world leaves through [`App::outbox`].

use crate::text::{Input, count};
use crate::theme::Theme;
use be9_core::{
    Act, Attention, Decision, Event, Judged, Kind, Owner, SessionState, Snapshot, Standing, Status, TaskView,
};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

/// How long an act waits before it happens, so that it can be taken back.
pub const HOLD: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Course,
    Chain,
    Map,
    Rounds,
    You,
}

impl View {
    pub const ALL: [View; 5] = [View::Course, View::Chain, View::Map, View::Rounds, View::You];

    pub fn name(self) -> &'static str {
        ["Course", "Chain", "Map", "Rounds", "You"][self as usize]
    }
}

/// Something on screen that answers to the mouse, or that the arrows can reach.
#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    Task(String),
    Module(String),
    Decision(String),
    Round(String),
    Item(String),
    Action(usize),
    Choice(usize),
    View(View),
    Queue,
}

/// Whom a message goes to.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Session(String),
    Module { name: String, sessions: Vec<String> },
    Every { sessions: Vec<String> },
    /// Nobody works on this ready task: starts an agent on it, with or without words.
    Start(String),
    /// There is no plan yet: starts an agent on what the person describes.
    Plan,
    /// There is nobody to tell. Says why.
    Nobody(String),
}

#[derive(Debug, Clone, Default)]
pub struct Tell {
    pub targets: Vec<Target>,
    pub at: usize,
    pub input: Input,
    pub ready: Vec<String>,
    /// Which ready-made line is highlighted.
    pub pick: Option<usize>,
}

impl Tell {
    /// The ready-made lines only make sense for an agent that is already at work.
    pub fn offers_ready(&self) -> bool {
        let running = matches!(self.targets[self.at], Target::Session(_) | Target::Module { .. } | Target::Every { .. });
        running && self.input.text.is_empty() && !self.ready.is_empty()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Focus {
    pub ids: Vec<String>,
    pub at: usize,
    pub pick: usize,
    pub input: Input,
    /// Answered decisions, with the tasks each one held.
    pub answered: Vec<(String, Vec<String>)>,
    pub finished: Option<Instant>,
    pub titles: bool,
}

#[derive(Debug, Clone)]
pub enum Mode {
    Field,
    Card { scroll: u16 },
    Help,
    Focus(Focus),
    Tell(Tell),
    Find { input: Input, pick: usize },
}

/// Something that can still be taken back.
#[derive(Debug, Clone)]
pub struct Hold {
    pub until: Instant,
    pub line: String,
    /// The queue item this takes care of.
    item: Option<String>,
    what: Held,
}

#[derive(Debug, Clone)]
enum Held {
    /// Happens when the time is up.
    Deliver(Vec<Act>),
    /// Already written. Taking it back writes the opposite.
    Answered(String),
}

pub struct Lane<'a> {
    pub session: String,
    pub tool: String,
    pub title: String,
    pub state: SessionState,
    pub last: i64,
    /// Oldest first.
    pub rounds: Vec<&'a Judged>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dir {
    Left,
    Right,
    Up,
    Down,
}

pub struct App {
    pub snap: Snapshot,
    pub theme: Theme,
    pub still: bool,
    pub sample: bool,
    pub view: View,
    pub mode: Mode,
    /// The one selection every perspective shares.
    pub sel: Option<String>,
    /// The phase Course shows wide. `None` is the open one.
    pub phase: Option<usize>,
    /// Why the plan could not be read. The picture is then the last good one.
    pub problem: Option<String>,
    pub holds: Vec<Hold>,
    pub notice: Option<(String, Instant)>,
    /// Acts to carry out, in order.
    pub outbox: Vec<Vec<Act>>,
    pub quit: bool,
    pub now: Instant,
    pub started: Instant,
    /// Tasks whose dot changed place, and tasks that just got a round.
    pub moved: HashMap<String, Instant>,
    pub landed: HashMap<String, Instant>,
    /// What the last frame drew, for the mouse and the arrows.
    pub hits: RefCell<Vec<(Rect, Hit)>>,
    item: Option<String>,
    round: Option<String>,
    /// The column the person came from in Chain: up and down stay inside it.
    siblings: Vec<String>,
    skipped: Vec<String>,
    /// Queue items already dealt with, until a snapshot shows the result. True once the act is done.
    settling: Vec<(String, bool)>,
    steered: bool,
    /// A second `enter` right after an act must not hit the next item.
    calm_until: Instant,
}

impl App {
    pub fn new(snap: Snapshot, theme: Theme, still: bool, sample: bool, now: Instant) -> Self {
        let sel = snap.default_task().map(String::from);
        App {
            snap,
            theme,
            still,
            sample,
            view: View::Course,
            mode: Mode::Field,
            sel,
            phase: None,
            problem: None,
            holds: vec![],
            notice: None,
            outbox: vec![],
            quit: false,
            now,
            started: now,
            moved: HashMap::new(),
            landed: HashMap::new(),
            hits: RefCell::default(),
            item: None,
            round: None,
            siblings: vec![],
            skipped: vec![],
            settling: vec![],
            steered: false,
            calm_until: now,
        }
    }

    // What the views ask.

    pub fn selected(&self) -> Option<&TaskView> {
        self.sel.as_deref().and_then(|id| self.snap.task(id))
    }

    pub fn is_selected(&self, id: &str) -> bool {
        self.sel.as_deref() == Some(id)
    }

    pub fn phase_of(&self, t: &TaskView) -> usize {
        self.snap.phases.iter().position(|p| p.phase.id == t.task.phase).unwrap_or(0)
    }

    fn open_phase(&self) -> usize {
        self.snap.phases.iter().position(|p| p.open).unwrap_or(0)
    }

    pub fn shown_phase(&self) -> usize {
        self.phase.unwrap_or(self.open_phase()).min(self.snap.phases.len().saturating_sub(1))
    }

    /// The queue as the person sees it: without what they just dealt with, and with "later" at the end.
    pub fn queue(&self) -> Vec<&Attention> {
        let handled = |id: &str| {
            self.settling.iter().any(|s| s.0 == id) || self.holds.iter().any(|h| h.item.as_deref() == Some(id))
        };
        let mut q: Vec<&Attention> = self.snap.attention.iter().filter(|a| !handled(&a.id)).collect();
        q.sort_by_key(|a| self.skipped.iter().position(|s| *s == a.id).map_or(0, |i| i + 1));
        q
    }

    pub fn current_item(&self) -> Option<&Attention> {
        let q = self.queue();
        q.iter().find(|a| Some(&a.id) == self.item.as_ref()).or(q.first()).copied()
    }

    /// Whether the task is in the queue right now.
    pub fn wants_person(&self, t: &TaskView) -> bool {
        t.needs_you && self.queue().iter().any(|a| a.task.as_deref() == Some(&t.task.id))
    }

    /// Every task in one fixed order: by phase, then done, review, doing, ready, blocked, later.
    pub fn rest(&self) -> Vec<&TaskView> {
        let mut all: Vec<&TaskView> = self.snap.tasks.iter().collect();
        all.sort_by_key(|t| (self.phase_of(t), stage(t.standing)));
        all
    }

    /// One lane per session: working, waiting, idle, then sessions that only the log remembers.
    pub fn lanes(&self) -> Vec<Lane<'_>> {
        let title = |task: Option<&str>, or: &str| {
            task.and_then(|t| self.snap.task(t)).map_or(or.to_string(), |t| t.task.title.clone())
        };
        let mut lanes: Vec<Lane> = self
            .snap
            .sessions
            .iter()
            .map(|s| Lane {
                session: s.id.clone(),
                tool: s.tool.clone(),
                title: title(s.task.as_deref(), &s.title),
                state: s.state,
                last: s.last,
                rounds: vec![],
            })
            .collect();
        let live = lanes.len();
        for r in &self.snap.rounds {
            let i = lanes.iter().position(|l| l.session == r.round.session).unwrap_or_else(|| {
                lanes.push(Lane {
                    session: r.round.session.clone(),
                    tool: r.round.tool.clone(),
                    title: String::new(),
                    state: SessionState::Idle,
                    last: 0,
                    rounds: vec![],
                });
                lanes.len() - 1
            });
            lanes[i].last = lanes[i].last.max(r.round.ended);
            if i >= live {
                lanes[i].title = title(r.round.task.as_deref(), "");
            }
            lanes[i].rounds.push(r);
        }
        lanes.sort_by_key(|l| (matches!(l.state, SessionState::Idle), l.state != SessionState::Working, -l.last));
        lanes
    }

    /// The round under the cursor: the one the person moved to, else the last one of the selected task.
    pub fn round(&self) -> Option<&Judged> {
        let by_id = self.round.as_ref().and_then(|id| self.snap.rounds.iter().find(|r| r.round.id == *id));
        by_id.or_else(|| self.snap.rounds.iter().rev().find(|r| r.round.task.is_some() && r.round.task == self.sel))
    }

    /// The best task to look at in a group: being worked on, else in review, else ready.
    pub fn most_active<'a>(&'a self, ids: impl Iterator<Item = &'a TaskView>) -> Option<&'a TaskView> {
        ids.min_by_key(|t| match t.standing {
            Standing::Doing => 0,
            Standing::Review => 1,
            Standing::Ready => 2,
            Standing::Blocked => 3,
            Standing::Later => 4,
            Standing::Done => 5,
        })
    }

    pub fn module_tasks(&self, id: &str) -> Vec<&TaskView> {
        let mut v: Vec<&TaskView> = self.snap.tasks.iter().filter(|t| t.task.module == id).collect();
        v.sort_by_key(|t| stage(t.standing));
        v
    }

    pub fn find(&self, text: &str) -> Vec<&TaskView> {
        let want = text.trim().to_lowercase();
        let mut found: Vec<(usize, &TaskView)> = self
            .snap
            .tasks
            .iter()
            .filter_map(|t| {
                let title = t.task.title.to_lowercase();
                let id = t.task.id.to_lowercase();
                let rank = if title.starts_with(&want) || id == want { 0 } else { 1 };
                (title.contains(&want) || id.contains(&want)).then_some((rank, t))
            })
            .collect();
        found.sort_by_key(|f| f.0);
        found.into_iter().map(|f| f.1).collect()
    }

    pub fn decision(&self, id: &str) -> Option<&Decision> {
        self.snap.decision(id).map(|d| &d.decision)
    }

    /// Breathing: true every other 1.2 s.
    pub fn breath(&self) -> bool {
        !self.still && (self.now.saturating_duration_since(self.started).as_millis() / 1200) % 2 == 1
    }

    // What happens over time.

    pub fn set_snapshot(&mut self, snap: Snapshot) {
        let old = std::mem::replace(&mut self.snap, snap);
        self.settling.retain(|s| !s.1);
        if !self.still && !old.tasks.is_empty() {
            for t in &self.snap.tasks {
                if old.task(&t.task.id).is_some_and(|o| o.standing != t.standing) {
                    self.moved.insert(t.task.id.clone(), self.now);
                }
            }
            for r in self.snap.rounds.iter().rev().take(20) {
                if let Some(t) = &r.round.task
                    && !old.rounds.iter().rev().take(200).any(|o| o.round.id == r.round.id)
                {
                    self.landed.insert(t.clone(), self.now);
                }
            }
        }
        let next_phase = old.open_phase != self.snap.open_phase;
        if next_phase {
            self.phase = None;
        }
        if self.selected().is_none() || !self.steered || next_phase {
            self.sel = self.snap.default_task().map(String::from);
        }
    }

    /// The outside world finished one entry of the outbox.
    pub fn did(&mut self, result: Result<String, String>, spoke: bool) {
        for s in &mut self.settling {
            s.1 = true;
        }
        match result {
            Ok(line) if spoke && !line.is_empty() => self.say(line, 4),
            Ok(_) => {}
            Err(e) => self.say(e, 20),
        }
    }

    pub fn say(&mut self, line: impl Into<String>, secs: u64) {
        self.notice = Some((line.into(), self.now + Duration::from_secs(secs)));
    }

    pub fn tick(&mut self, now: Instant) {
        self.now = now;
        while let Some(i) = self.holds.iter().position(|h| h.until <= now) {
            let h = self.holds.remove(i);
            self.deliver(h);
        }
        if self.notice.as_ref().is_some_and(|n| n.1 <= now) {
            self.notice = None;
        }
        self.moved.retain(|_, t| now.saturating_duration_since(*t) < Duration::from_secs(1));
        self.landed.retain(|_, t| now.saturating_duration_since(*t) < Duration::from_millis(500));
        if let Mode::Focus(f) = &self.mode
            && f.finished.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_millis(1200))
        {
            self.mode = Mode::Field;
        }
    }

    /// On the way out nothing is lost: what still waits is delivered now.
    pub fn deliver_all(&mut self) {
        for h in std::mem::take(&mut self.holds) {
            self.deliver(h);
        }
    }

    fn deliver(&mut self, h: Hold) {
        let Held::Deliver(acts) = h.what else { return };
        if let Some(id) = h.item {
            self.settling.push((id, false));
        }
        self.outbox.push(acts);
    }

    fn hold(&mut self, line: String, item: Option<String>, acts: Vec<Act>) {
        self.notice = None;
        self.holds.push(Hold { until: self.now + HOLD, line, item, what: Held::Deliver(acts) });
        self.calm_until = self.now + Duration::from_millis(400);
        self.item = None;
        self.follow_item();
    }

    fn undo(&mut self) {
        let Some(h) = self.holds.pop() else {
            self.say("Nothing to undo.", 2);
            return;
        };
        self.item = h.item;
        if let Held::Answered(d) = h.what {
            self.outbox.push(vec![Act::Log { event: Event::Reopen { decision: d.clone() } }]);
            let id = self.snap.attention.iter().find(|a| a.decision.as_ref() == Some(&d)).map(|a| a.id.clone());
            self.settling.retain(|s| Some(&s.0) != id.as_ref());
            self.item = id;
            if let Mode::Focus(f) = &mut self.mode {
                f.answered.retain(|a| a.0 != d);
                f.finished = None;
                f.at = f.ids.iter().position(|i| *i == d).unwrap_or(f.at);
                let at = f.ids[f.at].clone();
                f.pick = self.snap.decision(&at).map_or(0, |x| x.decision.recommended);
            }
        }
        self.follow_item();
        self.say("Taken back.", 2);
    }

    // Keys.

    pub fn update(&mut self, key: KeyEvent, now: Instant) {
        self.tick(now);
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        match std::mem::replace(&mut self.mode, Mode::Field) {
            Mode::Field => self.field_key(key),
            Mode::Card { scroll } => match key.code {
                KeyCode::Down | KeyCode::Char('j') => self.mode = Mode::Card { scroll: scroll.saturating_add(1) },
                KeyCode::Up | KeyCode::Char('k') => self.mode = Mode::Card { scroll: scroll.saturating_sub(1) },
                KeyCode::PageDown => self.mode = Mode::Card { scroll: scroll.saturating_add(10) },
                KeyCode::PageUp => self.mode = Mode::Card { scroll: scroll.saturating_sub(10) },
                KeyCode::Esc | KeyCode::Enter => {}
                _ => self.field_key(key),
            },
            Mode::Help => match key.code {
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('?') => {}
                _ => self.field_key(key),
            },
            Mode::Focus(f) => self.focus_key(f, key),
            Mode::Tell(t) => self.tell_key(t, key),
            Mode::Find { input, pick } => self.find_key(input, pick, key),
        }
    }

    pub fn paste(&mut self, text: &str) {
        match &mut self.mode {
            Mode::Tell(t) => {
                t.pick = None;
                t.input.insert(text);
            }
            Mode::Find { input, .. } => input.insert(text),
            Mode::Focus(f) => f.input.insert(text),
            _ => {}
        }
    }

    fn field_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char(c @ '1'..='5') => self.go(View::ALL[c as usize - '1' as usize]),
            KeyCode::Tab => self.go(View::ALL[(self.view as usize + 1) % 5]),
            KeyCode::BackTab => self.go(View::ALL[(self.view as usize + 4) % 5]),
            KeyCode::Left | KeyCode::Char('h') => self.go_dir(Dir::Left),
            KeyCode::Right | KeyCode::Char('l') => self.go_dir(Dir::Right),
            KeyCode::Up | KeyCode::Char('k') => self.go_dir(Dir::Up),
            KeyCode::Down | KeyCode::Char('j') => self.go_dir(Dir::Down),
            KeyCode::Enter => self.enter(),
            KeyCode::Char(' ') => self.go_top(),
            KeyCode::Char('f') => self.open_focus(None),
            KeyCode::Char('t') => self.open_tell(None),
            KeyCode::Char(c @ 'a'..='d') if self.view == View::You => self.press(c as usize - 'a' as usize),
            KeyCode::Char('s') if self.view == View::You => self.skip(),
            KeyCode::Char('u') => self.undo(),
            KeyCode::Char('[') => self.page(false),
            KeyCode::Char(']') => self.page(true),
            KeyCode::Char('.') => self.next_live(),
            KeyCode::Char('/') => self.mode = Mode::Find { input: Input::default(), pick: 0 },
            KeyCode::Char('?') => self.mode = Mode::Help,
            KeyCode::Char('q') => self.quit = true,
            _ => {}
        }
    }

    fn go(&mut self, view: View) {
        self.view = view;
        self.siblings.clear();
        if view == View::You {
            let here = self.queue().iter().find(|a| a.task.is_some() && a.task == self.sel).map(|a| a.id.clone());
            self.item = here;
            self.follow_item();
        }
    }

    fn go_top(&mut self) {
        self.view = View::You;
        self.item = None;
        self.follow_item();
    }

    pub fn select(&mut self, id: &str) {
        let Some(t) = self.snap.task(id) else { return };
        let phase = self.phase_of(t);
        self.sel = Some(id.to_string());
        self.phase = (phase != self.open_phase()).then_some(phase);
        self.round = None;
        self.steered = true;
    }

    /// In You, the selection is whatever the current item points at.
    fn follow_item(&mut self) {
        if self.view == View::You
            && let Some(t) = self.current_item().and_then(|a| a.task.clone())
        {
            self.select(&t);
        }
    }

    fn enter(&mut self) {
        match self.view {
            View::You => {
                if self.now >= self.calm_until {
                    self.press(0)
                }
            }
            View::Map => self.step_in_module(1),
            _ => {
                if self.sel.is_some() {
                    self.mode = Mode::Card { scroll: 0 };
                }
            }
        }
    }

    fn step_in_module(&mut self, by: usize) {
        let Some(t) = self.selected() else { return };
        let tasks = self.module_tasks(&t.task.module);
        let at = tasks.iter().position(|x| x.task.id == t.task.id).unwrap_or(0);
        let id = tasks[(at + by) % tasks.len()].task.id.clone();
        self.select(&id);
    }

    fn skip(&mut self) {
        let Some(id) = self.current_item().map(|a| a.id.clone()) else { return };
        self.skipped.retain(|s| *s != id);
        self.skipped.push(id);
        self.item = None;
        self.follow_item();
    }

    fn page(&mut self, forward: bool) {
        match self.view {
            View::Course if !self.snap.phases.is_empty() => {
                let last = self.snap.phases.len() - 1;
                let to = if forward { (self.shown_phase() + 1).min(last) } else { self.shown_phase().saturating_sub(1) };
                let best = self.most_active(self.snap.tasks.iter().filter(|t| self.phase_of(t) == to)).map(|t| t.task.id.clone());
                if let Some(id) = best {
                    self.select(&id);
                }
                self.phase = Some(to);
            }
            View::Rounds => self.move_round(if forward { 10 } else { -10 }),
            _ => {}
        }
    }

    fn next_live(&mut self) {
        let working = |t: &TaskView| {
            t.sessions.iter().filter_map(|s| self.snap.session(s)).any(|s| s.state == SessionState::Working)
        };
        let mut live: Vec<&TaskView> = self.snap.tasks.iter().filter(|t| working(t)).collect();
        if live.is_empty() {
            live = self.snap.tasks.iter().filter(|t| t.standing == Standing::Doing).collect();
        }
        if live.is_empty() {
            self.say("No agent is working right now.", 3);
            return;
        }
        let at = live.iter().position(|t| self.is_selected(&t.task.id)).map_or(0, |i| (i + 1) % live.len());
        let id = live[at].task.id.clone();
        self.select(&id);
    }

    // Moving.

    fn go_dir(&mut self, d: Dir) {
        match self.view {
            View::Course => {
                let tasks = |h: &Hit| if let Hit::Task(id) = h { Some(id.clone()) } else { None };
                if let Some(id) = self.nearest(d, self.sel.clone(), tasks) {
                    self.select(&id);
                }
            }
            View::Chain => self.walk(d),
            View::Map => {
                let here = self.selected().map(|t| t.task.module.clone());
                let pods = |h: &Hit| if let Hit::Module(id) = h { Some(id.clone()) } else { None };
                match self.nearest(d, here, pods) {
                    Some(m) => {
                        let id = self.most_active(self.snap.tasks.iter().filter(|t| t.task.module == m)).map(|t| t.task.id.clone());
                        if let Some(id) = id {
                            self.select(&id);
                        }
                    }
                    None if matches!(d, Dir::Left | Dir::Right) && self.selected().is_some() => {
                        let n = self.selected().map_or(1, |t| self.module_tasks(&t.task.module).len());
                        self.step_in_module(if d == Dir::Right { 1 } else { n - 1 });
                    }
                    None => {}
                }
            }
            View::Rounds => match d {
                Dir::Left => self.move_round(-1),
                Dir::Right => self.move_round(1),
                Dir::Up => self.move_lane(-1),
                Dir::Down => self.move_lane(1),
            },
            View::You => {
                let q = self.queue();
                let Some(at) = self.current_item().and_then(|c| q.iter().position(|a| a.id == c.id)) else { return };
                let to = match d {
                    Dir::Up => at.saturating_sub(1),
                    Dir::Down => (at + 1).min(q.len() - 1),
                    _ => return,
                };
                self.item = Some(q[to].id.clone());
                self.follow_item();
            }
        }
    }

    /// The closest thing on screen in that direction. Staying on the same row beats being near.
    fn nearest(&self, d: Dir, from: Option<String>, id: impl Fn(&Hit) -> Option<String>) -> Option<String> {
        let hits = self.hits.borrow();
        let spots: Vec<(String, i32, i32)> = hits
            .iter()
            .filter_map(|(r, h)| id(h).map(|i| (i, r.x as i32, r.y as i32)))
            .collect();
        let Some((_, x, y)) = from.as_ref().and_then(|f| spots.iter().find(|s| s.0 == *f)).cloned() else {
            return spots.first().map(|s| s.0.clone());
        };
        spots
            .iter()
            .filter(|s| (s.1, s.2) != (x, y) && Some(&s.0) != from.as_ref())
            .filter_map(|(i, sx, sy)| {
                let (dx, dy) = (sx - x, (sy - y) * 2);
                let (ahead, aside) = match d {
                    Dir::Left => (-dx, dy.abs()),
                    Dir::Right => (dx, dy.abs()),
                    Dir::Up => (-dy, dx.abs()),
                    Dir::Down => (dy, dx.abs()),
                };
                let far = if matches!(d, Dir::Left | Dir::Right) && aside > 0 { 1000 } else { 0 };
                (ahead > 0).then_some((far + ahead + aside * 2, i))
            })
            .min_by_key(|c| c.0)
            .map(|c| c.1.clone())
    }

    fn walk(&mut self, d: Dir) {
        let Some(t) = self.selected() else { return };
        let ids = match d {
            Dir::Left => t.task.needs.clone(),
            Dir::Right => t.unlocks.clone(),
            Dir::Up | Dir::Down => {
                let list = match self.siblings.len() {
                    0 | 1 => self.rest().iter().map(|t| t.task.id.clone()).collect(),
                    _ => self.siblings.clone(),
                };
                let at = list.iter().position(|i| self.is_selected(i)).unwrap_or(0);
                let to = if d == Dir::Up { at.saturating_sub(1) } else { (at + 1).min(list.len() - 1) };
                let siblings = std::mem::take(&mut self.siblings);
                self.select(&list[to]);
                self.siblings = siblings;
                return;
            }
        };
        let ids: Vec<String> = ids.into_iter().filter(|i| self.snap.task(i).is_some()).collect();
        let open = |i: &&String| self.snap.task(i).is_some_and(|t| t.standing != Standing::Done);
        let to = ids.iter().find(|i| self.snap.critical.contains(i)).or(ids.iter().find(open)).or(ids.first()).cloned();
        if let Some(to) = to {
            self.select(&to);
            self.siblings = ids;
        }
    }

    fn set_round(&mut self, r: Option<(String, Option<String>)>) {
        let Some((id, task)) = r else { return };
        if let Some(t) = task {
            self.select(&t);
        }
        self.round = Some(id);
    }

    fn move_round(&mut self, by: i32) {
        let to = match self.round() {
            None => self.snap.rounds.last(),
            Some(r) => {
                let lane: Vec<&Judged> = self.snap.rounds.iter().filter(|x| x.round.session == r.round.session).collect();
                let at = lane.iter().position(|x| x.round.id == r.round.id).unwrap_or(0) as i32;
                Some(lane[(at + by).clamp(0, lane.len() as i32 - 1) as usize])
            }
        };
        self.set_round(to.map(|r| (r.round.id.clone(), r.round.task.clone())));
    }

    fn move_lane(&mut self, by: i32) {
        let to = {
            let lanes: Vec<Lane> = self.lanes().into_iter().filter(|l| !l.rounds.is_empty()).collect();
            let cur = self.round();
            let at = cur.and_then(|r| lanes.iter().position(|l| l.session == r.round.session));
            match at {
                None => self.snap.rounds.last().map(|r| (r.round.id.clone(), r.round.task.clone())),
                Some(i) => {
                    let to = (i as i32 + by).clamp(0, lanes.len() as i32 - 1) as usize;
                    let from_end = lanes[i].rounds.iter().rev().position(|r| Some(&r.round.id) == cur.map(|c| &c.round.id)).unwrap_or(0);
                    let l = &lanes[to].rounds;
                    let r = l[l.len() - 1 - from_end.min(l.len() - 1)];
                    Some((r.round.id.clone(), r.round.task.clone()))
                }
            }
        };
        self.set_round(to);
    }

    pub fn mouse(&mut self, ev: MouseEvent, now: Instant) {
        self.tick(now);
        match ev.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let at = Position::new(ev.column, ev.row);
                let hit = self.hits.borrow().iter().rev().find(|(r, _)| r.contains(at)).map(|h| h.1.clone());
                let Some(hit) = hit else { return };
                match hit {
                    Hit::Choice(i) => {
                        if let Mode::Focus(f) = std::mem::replace(&mut self.mode, Mode::Field) {
                            self.answer(f, Some(i), String::new());
                        }
                        return;
                    }
                    // A half-written message or a decision is never lost to a stray click.
                    _ if matches!(self.mode, Mode::Focus(_) | Mode::Tell(_) | Mode::Find { .. }) => return,
                    _ => self.mode = Mode::Field,
                }
                match hit {
                    Hit::Task(id) => {
                        self.select(&id);
                        self.siblings.clear();
                    }
                    Hit::Module(m) => {
                        let id = self.most_active(self.snap.tasks.iter().filter(|t| t.task.module == m)).map(|t| t.task.id.clone());
                        if let Some(id) = id {
                            self.select(&id);
                        }
                    }
                    Hit::Decision(id) => self.open_focus(Some(id)),
                    Hit::Round(id) => {
                        let r = self.snap.rounds.iter().find(|r| r.round.id == id).map(|r| (id, r.round.task.clone()));
                        self.set_round(r);
                    }
                    Hit::Item(id) => {
                        self.item = Some(id);
                        self.follow_item();
                    }
                    Hit::Action(i) => self.press(i),
                    Hit::View(v) => self.go(v),
                    Hit::Queue => self.go_top(),
                    Hit::Choice(_) => {}
                }
            }
            MouseEventKind::ScrollDown | MouseEventKind::ScrollUp => {
                let code = if ev.kind == MouseEventKind::ScrollDown { KeyCode::Down } else { KeyCode::Up };
                let scrolls = match self.mode {
                    Mode::Card { .. } => true,
                    Mode::Field => matches!(self.view, View::You | View::Rounds | View::Map),
                    _ => false,
                };
                if scrolls {
                    self.update(KeyEvent::from(code), now);
                }
            }
            _ => {}
        }
    }

    // Acting.

    /// Presses button `i` of the current item in You.
    fn press(&mut self, i: usize) {
        let Some(item) = self.current_item() else { return };
        let Some(action) = item.actions.get(i) else {
            if item.actions.is_empty() {
                self.say("Be9 cannot reply for you here. Answer it in its own window.", 5);
            }
            return;
        };
        let (id, acts) = (item.id.clone(), action.acts.clone());
        for a in &acts {
            match a {
                Act::Focus { decision } => return self.open_focus(Some(decision.clone())),
                Act::Compose { session } => return self.open_tell(Some(session.clone())),
                _ => {}
            }
        }
        let line = self.describe(&acts).unwrap_or_else(|| format!("{}.", action.label));
        self.hold(line, Some(id), acts);
    }

    /// What a button is doing, while it can still be taken back.
    fn describe(&self, acts: &[Act]) -> Option<String> {
        let title = |id: &str| self.snap.task(id).map_or(id.to_string(), |t| t.task.title.clone());
        let phase = |id: &str| self.snap.phases.iter().find(|p| p.phase.id == id).map_or(id.to_string(), |p| p.phase.name.clone());
        let tells: Vec<&String> = acts.iter().filter_map(|a| if let Act::Tell { session, .. } = a { Some(session) } else { None }).collect();
        let gap = acts.iter().any(|a| matches!(a, Act::Log { event: Event::Finding { .. } }));
        let steer = acts.iter().any(|a| matches!(a, Act::Tell { .. } | Act::Start { .. }));
        for a in acts {
            match a {
                Act::Log { event: Event::Ship { phase: p } } => return Some(format!("Shipping {}.", phase(p))),
                Act::Log { event: Event::Allow { task, rounds } } => {
                    return Some(format!("Giving {} {} more.", title(task), count(*rounds as usize, "round", "rounds")));
                }
                Act::Log { event: Event::Status { task, status: Status::Done } } => {
                    return Some(if gap { format!("Stopping {} here.", title(task)) } else { format!("Marking {} done.", title(task)) });
                }
                Act::Log { event: Event::Accept } if steer => {
                    let to = self.snap.open().map_or("the plan".into(), |p| p.phase.name.clone());
                    return Some(format!("Steering back to {to}."));
                }
                Act::Log { event: Event::Accept } => return Some("Letting it run.".into()),
                _ => {}
            }
        }
        match acts {
            [Act::Start { task } | Act::Begin { task: Some(task), .. }] => return Some(format!("Starting an agent on {}.", title(task))),
            [Act::Begin { task: None, .. }] => return Some("Starting an agent on the plan.".into()),
            _ => {}
        }
        match tells.as_slice() {
            [] => None,
            [one] => Some(format!("Telling {}.", self.snap.session(one).map_or("the agent", |s| &s.tool))),
            many => Some(format!("Telling {} agents.", many.len())),
        }
    }

    // Focus mode.

    fn open_focus(&mut self, first: Option<String>) {
        let mut ids: Vec<String> = self.queue().iter().filter(|a| a.kind == Kind::Decision).filter_map(|a| a.decision.clone()).collect();
        let waiting = |id: &String| self.snap.decision(id).is_some_and(|d| !d.answered);
        ids.retain(waiting);
        if ids.is_empty() {
            let answered = |id: &str| self.holds.iter().any(|h| matches!(&h.what, Held::Answered(d) if d == id));
            ids = self.snap.decisions.iter().filter(|d| !d.answered && !answered(&d.decision.id)).map(|d| d.decision.id.clone()).collect();
        }
        if let Some(d) = first.filter(waiting) {
            ids.retain(|i| *i != d);
            ids.insert(0, d);
        }
        let Some(d) = ids.first().and_then(|d| self.decision(d)) else {
            self.say("No decision is waiting for you.", 3);
            return;
        };
        let pick = d.recommended;
        self.mode = Mode::Focus(Focus { ids, pick, ..Default::default() });
    }

    /// Goes to the next unanswered decision, or to the end.
    fn next_decision(&mut self, mut f: Focus) {
        let left = |i: &usize| !f.answered.iter().any(|a| a.0 == f.ids[*i]);
        match (f.at + 1..f.ids.len()).find(left) {
            Some(i) => {
                f.at = i;
                f.pick = self.decision(&f.ids[i]).map_or(0, |d| d.recommended);
                f.input = Input::default();
                f.titles = false;
                self.mode = Mode::Focus(f);
            }
            None if f.answered.is_empty() => self.mode = Mode::Field,
            None => {
                f.finished = Some(self.now);
                self.mode = Mode::Focus(f);
            }
        }
        self.follow_item();
    }

    fn answer(&mut self, mut f: Focus, choice: Option<usize>, note: String) {
        let id = f.ids[f.at].clone();
        let Some(d) = self.snap.decision(&id) else { return };
        if choice.is_some_and(|c| c >= d.decision.options.len()) {
            self.mode = Mode::Focus(f);
            return;
        }
        let item = self.snap.attention.iter().find(|a| a.decision.as_ref() == Some(&id));
        let held = item.map_or_else(|| d.decision.holds.clone(), |a| a.unlocks.clone());
        if let Some(a) = item {
            self.settling.push((a.id.clone(), false));
        }
        self.outbox.push(vec![Act::Log { event: Event::Answer { decision: id.clone(), choice, note } }]);
        self.notice = None;
        self.holds.push(Hold { until: self.now + HOLD, line: "Answered.".into(), item: None, what: Held::Answered(id.clone()) });
        f.answered.push((id, held));
        self.item = None;
        self.next_decision(f);
    }

    fn focus_key(&mut self, mut f: Focus, key: KeyEvent) {
        if f.finished.is_some() {
            if key.code == KeyCode::Char('u') {
                self.mode = Mode::Focus(f);
                self.undo();
            }
            return;
        }
        let options = self.decision(&f.ids[f.at]).map_or(0, |d| d.options.len());
        match key.code {
            KeyCode::Esc => return,
            KeyCode::Char('q') if options > 0 => self.quit = true,
            KeyCode::Tab => f.titles = !f.titles,
            KeyCode::Enter if options == 0 => {
                let note = f.input.text.trim().to_string();
                if !note.is_empty() {
                    return self.answer(f, None, note);
                }
            }
            _ if options == 0 => f.input.key(key),
            KeyCode::Enter => {
                let pick = f.pick;
                return self.answer(f, Some(pick), String::new());
            }
            KeyCode::Char(c @ 'a'..='d') => return self.answer(f, Some(c as usize - 'a' as usize), String::new()),
            KeyCode::Down | KeyCode::Char('j') => f.pick = (f.pick + 1).min(options - 1),
            KeyCode::Up | KeyCode::Char('k') => f.pick = f.pick.saturating_sub(1),
            KeyCode::Char('s') => {
                let id = self.snap.attention.iter().find(|a| a.decision.as_ref() == Some(&f.ids[f.at])).map(|a| a.id.clone());
                if let Some(id) = id {
                    self.skipped.retain(|s| *s != id);
                    self.skipped.push(id);
                }
                return self.next_decision(f);
            }
            KeyCode::Char('u') => {
                self.mode = Mode::Focus(f);
                return self.undo();
            }
            _ => {}
        }
        self.mode = Mode::Focus(f);
    }

    // Tell.

    fn open_tell(&mut self, to: Option<String>) {
        let mut targets: Vec<Target> = vec![];
        let live: Vec<_> = self.snap.sessions.iter().filter(|s| s.can_tell && s.state != SessionState::Idle).collect();
        let task = self.selected();
        if let Some(id) = to {
            targets.push(Target::Session(id));
        } else if let Some(t) = task {
            let here: Vec<_> = t.sessions.iter().filter_map(|s| self.snap.session(s)).collect();
            let title = &t.task.title;
            targets.push(match here.iter().find(|s| s.can_tell) {
                Some(s) => Target::Session(s.id.clone()),
                None if !here.is_empty() => Target::Nobody(format!("Be9 can see {} on {title}, but cannot pass it a message.", here[0].tool)),
                None if t.task.owner == Owner::Person => Target::Nobody(format!("{title} is yours. No agent is on it.")),
                None if t.standing == Standing::Ready => Target::Start(t.task.id.clone()),
                None => Target::Nobody(format!("Nobody is on {title}. {}.", t.standing_text)),
            });
        }
        let first: Vec<String> = match targets.first() {
            Some(Target::Session(s)) => vec![s.clone()],
            _ => vec![],
        };
        if let Some(m) = task.and_then(|t| self.snap.module(&t.task.module)) {
            let on: Vec<String> =
                live.iter().filter(|s| s.task.as_ref().is_some_and(|t| m.tasks.contains(t))).map(|s| s.id.clone()).collect();
            if !on.is_empty() && on != first {
                targets.push(Target::Module { name: m.module.name.clone(), sessions: on });
            }
        }
        let every: Vec<String> = live.iter().map(|s| s.id.clone()).collect();
        if !every.is_empty() && every != first {
            targets.push(Target::Every { sessions: every });
        }
        if self.snap.tasks.is_empty() {
            targets.push(Target::Plan);
        }
        if targets.is_empty() {
            targets.push(Target::Nobody("No agent is running here.".into()));
        }
        let mut ready = vec!["Stop here. Ship it with the known gaps.".to_string()];
        if let Some(t) = task {
            ready.push(format!("Get back to {}.", t.task.title));
        }
        ready.push("Pause.".into());
        if task.is_none() {
            ready.clear();
        }
        self.mode = Mode::Tell(Tell { targets, ready, ..Default::default() });
    }

    fn tell_key(&mut self, mut t: Tell, key: KeyEvent) {
        let target = t.targets[t.at].clone();
        let writes = !matches!(target, Target::Nobody(_));
        match key.code {
            KeyCode::Esc => return,
            KeyCode::Tab | KeyCode::BackTab => {
                let by = if key.code == KeyCode::Tab { 1 } else { t.targets.len() - 1 };
                t.at = (t.at + by) % t.targets.len();
                t.pick = None;
            }
            KeyCode::Enter => {
                let text = match t.pick {
                    Some(i) => t.ready[i].clone(),
                    None => t.input.text.trim().to_string(),
                };
                let sessions = match target {
                    Target::Session(s) => vec![s],
                    Target::Module { sessions, .. } | Target::Every { sessions } => sessions,
                    Target::Plan if text.is_empty() => vec![],
                    Target::Start(_) | Target::Plan => {
                        let task = if let Target::Start(id) = target { Some(id) } else { None };
                        let act = match task {
                            Some(task) if text.is_empty() => Act::Start { task },
                            task => Act::Begin { task, text },
                        };
                        let line = self.describe(std::slice::from_ref(&act)).unwrap_or_default();
                        return self.hold(line, None, vec![act]);
                    }
                    Target::Nobody(_) => return,
                };
                if !text.is_empty() {
                    // Replying takes care of the item that asked for it.
                    let item = match sessions.as_slice() {
                        [one] => self.snap.attention.iter().find(|a| a.id == format!("waiting:{one}")).map(|a| a.id.clone()),
                        _ => None,
                    };
                    let acts: Vec<Act> = sessions.into_iter().map(|session| Act::Tell { session, text: text.clone() }).collect();
                    let line = self.describe(&acts).unwrap_or_default();
                    return self.hold(line, item, acts);
                }
            }
            KeyCode::Up if t.offers_ready() => {
                t.pick = Some(t.pick.map_or(t.ready.len() - 1, |p| p.saturating_sub(1)));
            }
            KeyCode::Down if t.offers_ready() => {
                t.pick = t.pick.and_then(|p| (p + 1 < t.ready.len()).then_some(p + 1));
            }
            _ if writes => {
                t.pick = None;
                t.input.key(key);
            }
            _ => {}
        }
        self.mode = Mode::Tell(t);
    }

    fn find_key(&mut self, mut input: Input, mut pick: usize, key: KeyEvent) {
        let n = self.find(&input.text).len();
        match key.code {
            KeyCode::Esc => return,
            KeyCode::Enter => {
                let id = self.find(&input.text).get(pick).map(|t| t.task.id.clone());
                match id {
                    Some(id) => {
                        self.siblings.clear();
                        self.select(&id);
                        if self.view == View::You {
                            self.view = View::Course;
                        }
                    }
                    None => self.say("No task has that in its title.", 3),
                }
                return;
            }
            KeyCode::Down => pick = (pick + 1).min(n.saturating_sub(1)),
            KeyCode::Up => pick = pick.saturating_sub(1),
            _ => {
                input.key(key);
                pick = 0;
            }
        }
        self.mode = Mode::Find { input, pick };
    }

    /// Tasks set free by the answers given in this visit to focus mode.
    pub fn freed(f: &Focus) -> usize {
        f.answered.iter().flat_map(|a| &a.1).collect::<BTreeSet<_>>().len()
    }
}

/// The order dots fill a row in.
fn stage(s: Standing) -> u8 {
    match s {
        Standing::Done => 0,
        Standing::Review => 1,
        Standing::Doing => 2,
        Standing::Ready => 3,
        Standing::Blocked => 4,
        Standing::Later => 5,
    }
}
