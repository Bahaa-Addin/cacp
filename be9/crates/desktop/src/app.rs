//! State, keys and time. Nothing here draws.

use crate::{
    Minimize, CloseWindow, Options,
    data::{self, Fresh, Loaded, Watcher},
    input::TextInput,
    layout::{self, Focus, Frame, Layout, P, Rect, Role, Scene, Target, Told, View, p},
    paint,
};
use be9_core::*;
use gpui::{Context, Entity, FocusHandle, Focusable, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, ScrollHandle, Window, prelude::*};
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
    time::{Duration, Instant},
};

const HOLD: Duration = Duration::from_secs(5);

pub enum Mode {
    Normal,
    /// The Card over the canvas.
    Open,
    Help,
    Find { pick: usize },
    Tell { targets: Vec<TellTarget>, ix: usize, pick: Option<usize> },
    Focus(Asking),
}

pub struct TellTarget {
    pub label: String,
    /// Empty: an agent is started for it.
    pub sessions: Vec<String>,
    pub task: Option<String>,
}

pub struct Asking {
    pub queue: Vec<String>,
    pub ix: usize,
    pub pick: usize,
    /// The option just chosen, while it lights up.
    pub chosen: Option<usize>,
    pub since: Instant,
    pub answered: usize,
    pub freed: usize,
}

/// Something the person pressed. It shows at once and happens in five seconds, unless undone.
pub struct Hold {
    pub text: String,
    pub since: Instant,
    acts: Vec<Act>,
    fresh: Option<Fresh>,
    entries: Vec<Entry>,
    /// The question to go back to.
    asked: Option<String>,
}

struct Fly {
    from: (P, f32, f32),
    to: (P, f32, f32),
    start: Instant,
    len: f32,
    smooth: bool,
}

impl Fly {
    fn at(&self, now: Instant) -> (P, f32, f32) {
        let t = if self.len <= 0. { 1. } else { (since(self.start, now) / self.len).clamp(0., 1.) };
        let e = if self.smooth { t * t * (3. - 2. * t) } else { 1. - (1. - t).powi(3) };
        let mix = |a: f32, b: f32| a + (b - a) * e;
        let ((a, ar, aa), (b, br, ba)) = (self.from, self.to);
        (p(mix(a.x, b.x), mix(a.y, b.y)), mix(ar, br), mix(aa, ba))
    }
    fn over(&self, now: Instant) -> bool {
        since(self.start, now) >= self.len
    }
}

/// Errors can come with a drawing under them. The first line says what matters.
pub fn one_line(s: &str) -> String {
    s.lines().next().unwrap_or_default().trim().to_string()
}

/// Seconds, and negative before the start.
pub fn since(start: Instant, now: Instant) -> f32 {
    match now.checked_duration_since(start) {
        Some(d) => d.as_secs_f32(),
        None => -(start - now).as_secs_f32(),
    }
}

pub struct Be9 {
    pub still: bool,
    pub sample: bool,
    store: Option<Store>,
    plan: Plan,
    log: Vec<Entry>,
    seen: Observation,
    /// Pressed and carried out, but not read back from disk yet.
    sent: Vec<(u64, Vec<Entry>)>,
    sent_ids: u64,
    pub snap: Snapshot,
    /// The plan on disk could not be read.
    broken: bool,
    told: Vec<Told>,
    print: String,

    pub view: View,
    pub selected: Option<String>,
    phase: Option<usize>,
    page: usize,
    pub round: Option<usize>,
    item: Option<String>,
    skipped: HashSet<String>,
    /// The column the person is walking down in Chain.
    walk: Option<(Vec<String>, usize)>,
    pub mode: Mode,
    pub hold: Option<Hold>,
    pub notice: Option<(String, Instant)>,
    pub hover: Option<String>,
    pub hover_target: bool,

    pub focus_handle: FocusHandle,
    pub input: Entity<TextInput>,
    pub scroll: ScrollHandle,

    pub frame: Frame,
    pub now_layout: Rc<Layout>,
    pub old_layout: Option<Rc<Layout>>,
    pub changed: Instant,
    scene: String,
    dirty: bool,
    flies: HashMap<String, Fly>,
    landed: HashMap<String, (Instant, Role)>,
    pub wake_moved: Option<Instant>,
    pub count_rose: Option<Instant>,
    /// A message on its way to a task.
    pub message: Option<(Instant, String)>,
    born: Instant,
}

impl Be9 {
    pub fn new(o: Options, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(TextInput::new);
        cx.observe(&input, |this, _, cx| {
            if let Mode::Find { pick } = &mut this.mode {
                *pick = 0;
            }
            cx.notify();
        })
        .detach();
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        let t = now();
        let (plan, log, seen) = match (o.sample, o.large) {
            (true, true) => {
                let plan = data::large(13, 110);
                let (log, seen) = data::large_history(&plan, t);
                (plan, log, seen)
            }
            (true, false) => (sample::plan(), sample::log(t), sample::observation(t)),
            // Read once before the first frame, so that the window never opens on a false "empty".
            _ => Store::find(&o.path)
                .ok()
                .and_then(|s| Some((s.plan().ok()?, s.log().ok()?, Observation::default())))
                .unwrap_or_default(),
        };
        let mut this = Self {
            still: o.still,
            sample: o.sample,
            store: None,
            snap: Snapshot::build(&plan, &log, &seen, t),
            plan,
            log,
            seen,
            broken: false,
            sent: vec![],
            sent_ids: 0,
            told: vec![],
            print: String::new(),
            view: View::Course,
            selected: None,
            phase: None,
            page: 0,
            round: None,
            item: None,
            skipped: HashSet::new(),
            walk: None,
            mode: Mode::Normal,
            hold: None,
            notice: None,
            hover: None,
            hover_target: false,
            focus_handle,
            input,
            scroll: ScrollHandle::new(),
            frame: Frame::new(1280., 800.),
            now_layout: Rc::default(),
            old_layout: None,
            changed: Instant::now() - Duration::from_secs(9),
            scene: String::new(),
            dirty: true,
            flies: HashMap::new(),
            landed: HashMap::new(),
            wake_moved: None,
            count_rose: None,
            message: None,
            born: Instant::now(),
        };
        this.rebuild();

        if !o.sample {
            let mut watcher = Watcher::new(o.path);
            cx.spawn(async move |this, cx| {
                loop {
                    let (w, got) = cx
                        .background_executor()
                        .spawn(async move {
                            let got = watcher.look();
                            (watcher, got)
                        })
                        .await;
                    watcher = w;
                    if let Some(got) = got
                        && this.update(cx, |this, cx| this.take(got, cx)).is_err()
                    {
                        return;
                    }
                    cx.background_executor().timer(Duration::from_millis(700)).await;
                }
            })
            .detach();
        }

        // The clock behind breathing, the runner and the five second hold.
        cx.spawn_in(window, async move |this, cx| {
            let mut wait = 100;
            loop {
                cx.background_executor().timer(Duration::from_millis(wait)).await;
                let Ok(next) = this.update_in(cx, |this, window, cx| this.tick(window, cx)) else { return };
                wait = next;
            }
        })
        .detach();
        cx.on_app_quit(|this, _| {
            // What was pressed and not undone still happens.
            if let (Some(h), Some(store)) = (this.hold.take(), &this.store) {
                let _ = match &h.fresh {
                    Some(m) => data::start_with(store, &this.snap, m),
                    None => be9_adapters::perform(store, &this.snap, &h.acts, None),
                };
            }
            async {}
        })
        .detach();
        this
    }

    /// Returns how long to sleep, in milliseconds.
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> u64 {
        if self.hold.as_ref().is_some_and(|h| h.since.elapsed() >= HOLD) {
            self.commit(cx);
        }
        if self.notice.as_ref().is_some_and(|n| n.1 <= Instant::now()) {
            self.notice = None;
            cx.notify();
        }
        if self.still {
            return 250;
        }
        let covered = matches!(self.mode, Mode::Open | Mode::Help);
        if self.view == View::Chain && !covered && self.runner_at().is_some() {
            cx.notify();
            return 33;
        }
        let breathing = !covered && self.snap.tasks.iter().any(|t| t.standing == Standing::Doing);
        if breathing {
            cx.notify();
        }
        match (breathing, window.is_window_active()) {
            (true, true) => 80,
            // Beside another window it still lives, only slower.
            (true, false) => 200,
            _ => 250,
        }
    }

    /// How far along the longest chain the runner is.
    pub fn runner_at(&self) -> Option<f32> {
        let len = paint::length(&self.now_layout.runner);
        if self.still || len < 1. {
            return None;
        }
        let at = (self.changed.elapsed().as_secs_f32() - 0.8).max(0.) % (len / 240. + 3.) * 240.;
        (at <= len).then_some(at)
    }

    pub fn breath(&self) -> f32 {
        if self.still { 0. } else { (self.born.elapsed().as_secs_f32() / 2.4 * std::f32::consts::TAU).sin() }
    }

    // ---- data ----

    fn take(&mut self, got: Loaded, cx: &mut Context<Self>) {
        let known = self.store.is_some();
        self.store = Some(got.store);
        let mut seen = got.seen;
        let was = std::mem::replace(&mut self.broken, got.plan.is_err());
        match got.plan {
            Ok(plan) => self.plan = plan,
            // The last good plan stays on screen while the file is being fixed.
            Err(e) => seen.problems.insert(0, format!("{e:#}")),
        }
        if !known || got.log.len() >= self.log.len() || self.sent.is_empty() {
            self.log = got.log;
        }
        self.seen = seen;
        if self.rebuild() || was != self.broken {
            self.touch(cx);
        }
    }

    /// Reads everything again from plan, log and what is still on its way. True when anything a view shows changed.
    fn rebuild(&mut self) -> bool {
        let mut log = self.log.clone();
        log.extend(self.sent.iter().flat_map(|s| s.1.clone()));
        log.extend(self.hold.iter().flat_map(|h| h.entries.clone()));
        let snap = Snapshot::build(&self.plan, &log, &self.seen, now());
        // Times are shown to the minute.
        let print = {
            let mut s = snap.clone();
            s.at /= 60;
            format!("{s:?}{}", log.len())
        };
        if print == self.print {
            return false;
        }
        let first = self.print.is_empty();
        self.print = print;
        let old = std::mem::replace(&mut self.snap, snap);
        self.told = log
            .iter()
            .filter_map(|e| if let Event::Told { session, .. } = &e.event { Some(Told { at: e.at, session: session.clone() }) } else { None })
            .collect();
        if !first {
            let known: HashSet<&str> = old.rounds.iter().map(|r| r.round.id.as_str()).collect();
            let fresh: Vec<_> = self.snap.rounds.iter().filter(|r| !known.contains(r.round.id.as_str())).collect();
            if !fresh.is_empty() && !old.rounds.is_empty() {
                self.wake_moved = Some(Instant::now());
                for r in fresh.iter().rev().take(6) {
                    if let Some(t) = &r.round.task {
                        self.landed.insert(t.clone(), (Instant::now(), match r.call {
                            Call::OnCourse => Role::Straw,
                            Call::Side => Role::Mist,
                            Call::Off => Role::Ink,
                        }));
                    }
                }
            }
            if self.snap.attention.len() > old.attention.len() {
                self.count_rose = Some(Instant::now());
            }
        }
        if self.selected.as_ref().is_none_or(|t| self.snap.task(t).is_none()) {
            self.selected = self.snap.default_task().map(String::from);
        }
        if self.round.is_some_and(|r| r >= self.snap.rounds.len()) {
            self.round = None;
        }
        self.dirty = true;
        true
    }

    // ---- what is on screen ----

    /// The queue as the person sees it: skipped items go last.
    pub fn items(&self) -> Vec<&Attention> {
        let (later, now): (Vec<_>, Vec<_>) = self.snap.attention.iter().partition(|a| self.skipped.contains(&a.id));
        now.into_iter().chain(later).collect()
    }

    pub fn item_ix(&self) -> usize {
        let items = self.items();
        self.item.as_ref().and_then(|id| items.iter().position(|a| a.id == *id)).unwrap_or(0)
    }

    pub fn phase_ix(&self) -> usize {
        self.phase.unwrap_or_else(|| self.snap.phases.iter().position(|x| x.open).unwrap_or(0))
    }

    /// Called at the top of every frame. Returns true while something is moving.
    pub fn prepare(&mut self, window: &Window, now: Instant) -> bool {
        let size = window.viewport_size();
        let frame = Frame::new(size.width.into(), size.height.into());
        let resized = frame != self.frame;
        if self.dirty || resized {
            self.frame = frame;
            self.arrange(resized, window, now);
            self.dirty = false;
        }
        let old_done = since(self.changed, now) > 0.12;
        if old_done {
            self.old_layout = None;
        }
        self.landed.retain(|_, l| since(l.0, now) < 0.6 || (self.still && since(l.0, now) < 1.));
        let gone = |t: Option<Instant>, len: f32| t.is_none_or(|t| since(t, now) > len);
        if gone(self.wake_moved, 0.3) {
            self.wake_moved = None;
        }
        if gone(self.count_rose, 0.4) {
            self.count_rose = None;
        }
        if gone(self.message.as_ref().map(|m| m.0), 0.4) {
            self.message = None;
        }
        self.flies.values().any(|f| !f.over(now))
            || since(self.changed, now) < 0.9
            || !self.landed.is_empty()
            || self.wake_moved.is_some()
            || self.count_rose.is_some()
            || self.message.is_some()
            || matches!(&self.mode, Mode::Focus(a) if since(a.since, now) < 0.3)
    }

    fn arrange(&mut self, resized: bool, window: &Window, now: Instant) {
        let measure = |t: &str, s: f32, b: bool| f32::from(paint::shape(t, s, b, b && s >= 18., gpui::black(), window).width());
        let view = if matches!(self.mode, Mode::Focus(_)) { View::Focus } else { self.view };
        let items = self.items();
        let new = layout::layout(
            &Scene {
                snap: &self.snap,
                told: &self.told,
                view,
                selected: self.selected.as_deref(),
                phase: self.phase_ix(),
                page: self.page,
                round: self.round,
                items: &items,
                item: self.item_ix(),
                focus: match &self.mode {
                    Mode::Focus(a) => Some(Focus { queue: &a.queue, ix: a.ix, released: a.chosen.is_some() }),
                    _ => None,
                },
                broken: self.broken,
                measure: &measure,
            },
            &self.frame,
        );
        // Which picture this is. A new picture travels; the same one only settles.
        let scene = match view {
            View::Chain => format!("chain {:?}", self.selected),
            View::Course => format!("course {}", self.phase_ix()),
            View::You => format!("you {}", self.item_ix()),
            View::Focus => "focus".into(),
            v => format!("{v:?}"),
        };
        let fresh = scene != self.scene;
        let first = self.scene.is_empty();
        let whole = fresh && scene.split(' ').next() != self.scene.split(' ').next();
        self.scene = scene;
        if fresh && !first {
            self.old_layout = Some(std::mem::take(&mut self.now_layout));
            self.changed = now;
        }
        let quiet = first || self.still || (resized && !fresh);
        for (i, d) in new.dots.iter().enumerate() {
            let here = self.flies.get(&d.id).map(|f| f.at(now));
            let to = (if d.shown { d.at } else { here.map_or(d.at, |h| h.0) }, d.r, if d.shown { 1. } else { 0. });
            if self.flies.get(&d.id).is_some_and(|f| f.to == to) {
                continue;
            }
            // Coming back from nowhere: appear in place.
            let from = match here {
                Some(h) if h.2 > 0.01 => h,
                _ => (to.0, to.1, 0.),
            };
            let (delay, len) = match (quiet, fresh) {
                (true, _) => (0., 0.),
                (_, true) => ((i as f32 * 0.002).min(0.2), 0.45),
                _ if self.landed.contains_key(&d.id) => (0., 0.5),
                _ => (0., 0.4),
            };
            let from = if quiet { to } else { from };
            self.flies.insert(d.id.clone(), Fly { from, to, start: now + Duration::from_secs_f32(delay), len, smooth: whole });
        }
        let ids: HashSet<&str> = new.dots.iter().map(|d| d.id.as_str()).collect();
        self.flies.retain(|id, _| ids.contains(id.as_str()));
        self.now_layout = Rc::new(new);
    }

    /// The dots as they look now, the selected one last.
    pub fn looks(&self, now: Instant) -> Vec<paint::Look> {
        let breath = self.breath();
        let whole = if self.still { (since(self.changed, now) / 0.12).clamp(0., 1.) } else { 1. };
        let letting_go: Vec<&str> = match &self.mode {
            Mode::Focus(a) if a.chosen.is_some() => {
                a.queue.get(a.ix).and_then(|d| self.snap.decision(d)).map(|d| d.decision.holds.iter().map(|h| h.as_str()).collect()).unwrap_or_default()
            }
            _ => vec![],
        };
        let mut v: Vec<(bool, paint::Look)> = self
            .now_layout
            .dots
            .iter()
            .filter_map(|d| {
                let t = self.snap.task(&d.id)?;
                let (at, r, alpha) = self.flies.get(&d.id)?.at(now);
                let picked = self.selected.as_deref() == Some(&d.id) && !matches!(self.mode, Mode::Focus(_));
                let doing = t.standing == Standing::Doing;
                let landed = self.landed.get(&d.id).map(|(t, role)| (if self.still { 0.3 } else { (since(*t, now) / 0.6).clamp(0., 1.) }, *role));
                Some((
                    picked,
                    paint::Look {
                        at,
                        r: if doing { r + breath * (r / 7.).clamp(0.4, 1.) } else { r },
                        ring: d.ring,
                        alpha: alpha * whole,
                        standing: t.standing,
                        person: layout::is_person(t),
                        needs_you: t.needs_you && !letting_go.contains(&d.id.as_str()),
                        selected: picked,
                        used: if doing && t.limit > 0 { t.rounds as f32 / t.limit as f32 } else { 0. },
                        landed,
                    },
                ))
            })
            .collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| x.1).collect()
    }

    /// Where a task's dot is at this instant.
    pub fn dot_now(&self, id: &str, now: Instant) -> Option<(P, f32)> {
        self.flies.get(id).map(|f| f.at(now)).filter(|f| f.2 > 0.5).map(|f| (f.0, f.1))
    }

    // ---- moving about ----

    fn touch(&mut self, cx: &mut Context<Self>) {
        self.dirty = true;
        cx.notify();
    }

    pub fn go(&mut self, view: View, cx: &mut Context<Self>) {
        self.mode = Mode::Normal;
        self.view = view;
        self.walk = None;
        self.hover = None;
        if view != View::Rounds {
            self.round = None;
            self.page = 0;
        }
        if view == View::You {
            self.pick_item(self.item_ix(), cx);
        }
        self.touch(cx);
    }

    pub fn select(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.snap.task(id).is_some() {
            self.selected = Some(id.into());
            if let Some(r) = self.round
                && self.snap.rounds[r].round.task.as_deref() != Some(id)
            {
                self.round = None;
            }
            self.touch(cx);
        }
    }

    fn pick_item(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some((id, task)) = self.items().get(i).map(|a| (a.id.clone(), a.task.clone())) else {
            self.item = None;
            return;
        };
        self.item = Some(id);
        if let Some(t) = task {
            self.select(&t, cx);
        }
        self.touch(cx);
    }

    pub fn needs_me(&mut self, cx: &mut Context<Self>) {
        self.item = None;
        self.go(View::You, cx);
    }

    fn pick_round(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(r) = self.snap.rounds.get(i) else { return };
        let task = r.round.task.clone();
        self.round = Some(i);
        let page = self.now_layout.page.max(1);
        self.page = (self.snap.rounds.len() - 1 - i) / page;
        if let Some(t) = task {
            self.select(&t, cx);
        }
        self.touch(cx);
    }

    pub fn follow(&mut self, t: Target, window: &mut Window, cx: &mut Context<Self>) {
        match t {
            Target::Module(id) => self.pick_module(&id, cx),
            Target::Decision(id) => self.ask(Some(&id), window, cx),
            Target::Round(i) => self.pick_round(i, cx),
            Target::Item(i) => self.pick_item(i, cx),
            Target::Phase(i) => {
                self.phase = Some(i);
                self.touch(cx);
            }
        }
    }

    fn pick_module(&mut self, id: &str, cx: &mut Context<Self>) {
        let best = self.snap.module(id).and_then(|m| {
            m.tasks.iter().filter_map(|t| self.snap.task(t)).min_by_key(|t| match t.standing {
                Standing::Doing => 0,
                Standing::Review => 1,
                Standing::Ready => 2,
                Standing::Blocked => 3,
                Standing::Later => 4,
                Standing::Done => 5,
            })
        });
        if let Some(t) = best.map(|t| t.task.id.clone()) {
            self.select(&t, cx);
        }
    }

    /// The closest thing in that direction, sideways distance counting double.
    fn toward(from: P, dir: (f32, f32), spots: impl Iterator<Item = (String, P)>) -> Option<String> {
        spots
            .filter_map(|(id, q)| {
                let (dx, dy) = (q.x - from.x, q.y - from.y);
                let along = dx * dir.0 + dy * dir.1;
                let aside = (dx * dir.1).abs() + (dy * dir.0).abs();
                (along > 2. && aside < along * 3. + 6.).then_some((id, along + aside * 2.))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }

    fn arrow(&mut self, dir: (f32, f32), cx: &mut Context<Self>) {
        let step = if dir.0 + dir.1 > 0. { 1i64 } else { -1 };
        let shift = |i: usize, n: usize| (i as i64 + step).clamp(0, n.max(1) as i64 - 1) as usize;
        match self.view {
            View::You => {
                let n = self.items().len();
                if n > 0 {
                    self.pick_item(shift(self.item_ix(), n), cx);
                }
            }
            View::Rounds if dir.0 != 0. => {
                let n = self.snap.rounds.len();
                if n > 0 {
                    self.pick_round(self.round.map_or(n - 1, |r| shift(r, n)), cx);
                }
            }
            View::Rounds => {
                let list = layout::lanes(&self.snap);
                if list.is_empty() {
                    return;
                }
                let mine = self.round.and_then(|r| self.snap.rounds.get(r)).map(|r| r.round.session.clone());
                let at = mine.and_then(|m| list.iter().position(|l| l.session == m));
                let lane = &list[at.map_or(0, |i| shift(i, list.len()))];
                let (s, task) = (lane.session.to_string(), lane.task.map(String::from));
                match self.snap.rounds.iter().rposition(|r| r.round.session == s) {
                    Some(r) => self.pick_round(r, cx),
                    None => {
                        if let Some(t) = task {
                            self.select(&t, cx);
                        }
                    }
                }
            }
            View::Chain => {
                let Some(id) = self.selected.clone() else { return };
                if dir.0 != 0. {
                    let near = layout::neighbours(&self.snap, &id).0;
                    let col: Vec<String> = near[if step < 0 { 1 } else { 2 }].iter().map(|t| t.task.id.clone()).collect();
                    if !col.is_empty() {
                        let i = col.len().div_ceil(2) - 1;
                        self.select(&col[i].clone(), cx);
                        self.walk = Some((col, i));
                    }
                } else {
                    let (col, i) = self.walk.take().unwrap_or_else(|| {
                        let col = self.snap.critical.clone();
                        let i = col.iter().position(|t| *t == id).unwrap_or(0);
                        (col, i)
                    });
                    let i = shift(i, col.len());
                    if let Some(t) = col.get(i).cloned() {
                        self.select(&t, cx);
                    }
                    self.walk = Some((col, i));
                }
            }
            View::Map => {
                let l = self.now_layout.clone();
                let middle = |r: &Rect| p(r.x + r.w / 2., r.y + r.w / 2.);
                let pods: Vec<(String, P)> =
                    l.hits.iter().filter_map(|(r, t)| if let Target::Module(m) = t { Some((m.clone(), middle(r))) } else { None }).collect();
                let mine = self.selected.as_ref().and_then(|t| self.snap.task(t)).map(|t| t.task.module.clone()).unwrap_or_default();
                let from = pods.iter().find(|x| x.0 == mine).map_or(self.frame_middle(), |x| x.1);
                // Empty parts have no task to select, so they are stepped over.
                let full = pods.into_iter().filter(|x| self.snap.module(&x.0).is_some_and(|m| !m.tasks.is_empty()));
                if let Some(m) = Self::toward(from, dir, full) {
                    self.pick_module(&m, cx);
                }
            }
            View::Course | View::Focus => {
                let l = self.now_layout.clone();
                let from = self.selected.as_ref().and_then(|t| l.dot(t)).filter(|d| d.shown).map_or(self.frame_middle(), |d| d.at);
                let me = self.selected.clone().unwrap_or_default();
                let spots = l.dots.iter().filter(|d| d.shown && d.id != me).map(|d| (d.id.clone(), d.at));
                if let Some(t) = Self::toward(from, dir, spots) {
                    self.select(&t, cx);
                }
            }
        }
    }

    fn frame_middle(&self) -> P {
        let f = self.frame.field;
        p(f.x + f.w / 2., f.y + f.h / 2.)
    }

    // ---- doing things ----

    pub fn say(&mut self, text: impl Into<String>, secs: u64, cx: &mut Context<Self>) {
        self.notice = Some((one_line(&text.into()), Instant::now() + Duration::from_secs(secs)));
        cx.notify();
    }

    pub fn press(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(a) = self.items().get(self.item_ix()).and_then(|a| a.actions.get(i)).cloned() else { return };
        if let Some(Act::Focus { decision }) = a.acts.iter().find(|a| matches!(a, Act::Focus { .. })) {
            return self.ask(Some(&decision.clone()), window, cx);
        }
        if let Some(Act::Compose { session }) = a.acts.iter().find(|a| matches!(a, Act::Compose { .. })) {
            return self.tell(Some(&session.clone()), window, cx);
        }
        self.start_hold(a.acts, None, None, cx);
    }

    fn start_hold(&mut self, acts: Vec<Act>, fresh: Option<Fresh>, asked: Option<String>, cx: &mut Context<Self>) {
        // One thing is held at a time. The one before it has had its chance.
        self.commit(cx);
        let at = now();
        let mut entries: Vec<Entry> = vec![];
        let mut put = |event| entries.push(Entry { at, by: "you".into(), event });
        for a in &acts {
            match a {
                Act::Log { event } => put(event.clone()),
                Act::Tell { session, .. } => {
                    let s = self.snap.session(session);
                    put(Event::Told { tool: s.map(|s| s.tool.clone()).unwrap_or_default(), session: session.clone(), task: s.and_then(|s| s.task.clone()) });
                }
                Act::Start { task } => put(Event::Status { task: task.clone(), status: Status::Doing }),
                Act::Focus { .. } | Act::Compose { .. } => {}
            }
        }
        if let Some(Fresh { task: Some(t), .. }) = &fresh {
            put(Event::Status { task: t.clone(), status: Status::Doing });
        }
        let text = self.describe(&acts, fresh.as_ref());
        self.notice = None;
        self.hold = Some(Hold { text, since: Instant::now(), acts, fresh, entries, asked });
        self.rebuild();
        cx.notify();
    }

    fn describe(&self, acts: &[Act], fresh: Option<&Fresh>) -> String {
        let title = |id: &str| self.snap.task(id).map_or(id.to_string(), |t| t.task.title.clone());
        if let Some(m) = fresh {
            return match &m.task {
                Some(t) => format!("Starting an agent on {}.", title(t)),
                None => "Starting an agent on the plan.".into(),
            };
        }
        let event = |f: &dyn Fn(&Event) -> Option<String>| acts.iter().find_map(|a| if let Act::Log { event } = a { f(event) } else { None });
        let tools: Vec<&str> =
            acts.iter().filter_map(|a| if let Act::Tell { session, .. } = a { self.snap.session(session).map(|s| s.tool.as_str()) } else { None }).collect();
        event(&|e| match e {
            Event::Finding { task, .. } => Some(format!("Stopped {}.", title(task))),
            Event::Ship { phase } => {
                Some(format!("Shipped {}.", self.snap.phases.iter().find(|x| x.phase.id == *phase).map_or(phase.as_str(), |x| &x.phase.name)))
            }
            Event::Answer { .. } => Some("Answered.".into()),
            Event::Allow { task, rounds } => Some(format!("{} gets {rounds} more rounds.", title(task))),
            Event::Status { task, status: Status::Done } => Some(format!("{} is done.", title(task))),
            _ => None,
        })
        .or(match tools.len() {
            0 => None,
            1 => Some(format!("Told {}.", tools[0])),
            n => Some(format!("Told {n} agents.")),
        })
        .or_else(|| acts.iter().find_map(|a| if let Act::Start { task } = a { Some(format!("Starting {}.", title(task))) } else { None }))
        .unwrap_or("Letting it run.".into())
    }

    /// The five seconds are over: now it really happens.
    fn commit(&mut self, cx: &mut Context<Self>) {
        let Some(h) = self.hold.take() else { return };
        if self.sample {
            self.log.extend(h.entries);
            self.rebuild();
            return cx.notify();
        }
        let Some(store) = self.store.clone() else {
            self.rebuild();
            return self.say("There is no Be9 project here yet. Run be9 init in your project's folder.", 8, cx);
        };
        self.sent_ids += 1;
        let id = self.sent_ids;
        self.sent.push((id, h.entries));
        let snap = self.snap.clone();
        cx.spawn(async move |this, cx| {
            let (done, log) = cx
                .background_executor()
                .spawn(async move {
                    let done = match &h.fresh {
                        Some(m) => data::start_with(&store, &snap, m),
                        None => be9_adapters::perform(&store, &snap, &h.acts, None),
                    };
                    (done, store.log())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.sent.retain(|s| s.0 != id);
                if let Ok(log) = log {
                    this.log = log;
                }
                this.rebuild();
                match done {
                    Ok(s) if s == "Saved." => cx.notify(),
                    Ok(s) => this.say(s, 4, cx),
                    Err(e) => this.say(format!("That did not work. {e:#}"), 10, cx),
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(h) = self.hold.take() else { return };
        self.message = None;
        self.rebuild();
        if let Some(d) = h.asked {
            self.ask(Some(&d), window, cx);
        }
        self.say("Undone.", 2, cx);
    }

    // ---- decisions ----

    pub fn ask(&mut self, first: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let mut queue: Vec<String> = self.items().iter().filter_map(|a| a.decision.clone()).collect();
        if let Some(d) = first {
            queue.retain(|x| x != d);
            queue.insert(0, d.into());
        }
        if queue.is_empty() {
            return self.say("No decision is waiting for you.", 3, cx);
        }
        let mut a = Asking { queue, ix: 0, pick: 0, chosen: None, since: Instant::now(), answered: 0, freed: 0 };
        a.pick = self.snap.decision(&a.queue[0]).map_or(0, |d| d.decision.recommended);
        self.mode = Mode::Focus(a);
        self.ready_input(window, cx);
        self.touch(cx);
    }

    /// A question without options is answered in words.
    fn ready_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.asking().is_some_and(|d| d.decision.options.is_empty()) {
            self.open_input("Your answer", window, cx);
        } else {
            self.focus_handle.focus(window, cx);
        }
    }

    pub fn asking(&self) -> Option<&DecisionView> {
        let Mode::Focus(a) = &self.mode else { return None };
        a.queue.get(a.ix).and_then(|d| self.snap.decision(d))
    }

    pub fn answer(&mut self, choice: Option<usize>, cx: &mut Context<Self>) {
        let note = if choice.is_none() { self.input.read(cx).content.trim().to_string() } else { String::new() };
        let Some(d) = self.asking() else { return };
        if choice.map_or(note.is_empty(), |c| c >= d.decision.options.len()) {
            return;
        }
        let (id, freed) = (d.decision.id.clone(), d.unlocks_all);
        let Mode::Focus(a) = &mut self.mode else { return };
        if a.chosen.is_some() {
            return;
        }
        a.chosen = Some(choice.unwrap_or(0));
        self.touch(cx);
        // Let the choice light up and its tasks go before the next question comes in.
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(320)).await;
            let _ = this.update(cx, |this, cx| {
                this.start_hold(vec![Act::Log { event: Event::Answer { decision: id.clone(), choice, note } }], None, Some(id), cx);
                if let Mode::Focus(a) = &mut this.mode {
                    a.answered += 1;
                    a.freed += freed;
                }
                this.next_question(cx);
            });
        })
        .detach();
    }

    fn next_question(&mut self, cx: &mut Context<Self>) {
        let Mode::Focus(a) = &mut self.mode else { return };
        a.chosen = None;
        a.since = Instant::now();
        let left = |d: &String| self.snap.decision(d).is_some_and(|d| !d.answered);
        a.ix = (a.ix + 1..a.queue.len()).find(|i| left(&a.queue[*i])).unwrap_or(a.queue.len());
        a.pick = a.queue.get(a.ix).and_then(|d| self.snap.decision(d)).map_or(0, |d| d.decision.recommended);
        if a.ix == a.queue.len() {
            if a.answered == 0 {
                return self.leave(cx);
            }
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(1200)).await;
                let _ = this.update(cx, |this, cx| {
                    if matches!(&this.mode, Mode::Focus(a) if a.ix >= a.queue.len()) {
                        this.leave(cx);
                    }
                });
            })
            .detach();
        }
        self.touch(cx);
    }

    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.mode = Mode::Normal;
        self.touch(cx);
    }

    // ---- tell and find ----

    fn open_input(&mut self, hint: &str, window: &mut Window, cx: &mut Context<Self>) {
        let hint = hint.to_string();
        self.input.update(cx, |i, cx| {
            i.reset(window, cx);
            i.placeholder = hint.into();
        });
        let handle = self.input.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    }

    pub fn tell(&mut self, session: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.sample && self.store.is_none() {
            return self.say("Run be9 init in your project's folder first. This window will notice.", 8, cx);
        }
        if self.broken && self.snap.tasks.is_empty() {
            return self.say("The plan has to be readable first.", 4, cx);
        }
        let reach = |s: &&Session| s.can_tell;
        let one = |s: &Session| {
            let on = s.task.as_ref().and_then(|t| self.snap.task(t)).map_or(s.title.clone(), |t| t.task.title.clone());
            TellTarget { label: format!("To {} on {on}:", s.tool), sessions: vec![s.id.clone()], task: s.task.clone() }
        };
        let mut targets: Vec<TellTarget> = vec![];
        let task = self.selected.as_deref().and_then(|t| self.snap.task(t));
        if let Some(s) = session.and_then(|s| self.snap.session(s)).filter(reach) {
            targets.push(one(s));
        } else if let Some(t) = task {
            targets.extend(t.sessions.iter().filter_map(|s| self.snap.session(s)).filter(reach).map(one));
            if targets.is_empty() {
                targets.push(TellTarget { label: format!("To a new agent on {}:", t.task.title), sessions: vec![], task: Some(t.task.id.clone()) });
            }
        }
        let live: Vec<&Session> = self.snap.sessions.iter().filter(reach).filter(|s| s.state != SessionState::Idle).collect();
        if let Some(m) = task.and_then(|t| self.snap.module(&t.task.module)) {
            let there: Vec<String> =
                live.iter().filter(|s| s.task.as_ref().is_some_and(|t| m.tasks.contains(t))).map(|s| s.id.clone()).collect();
            if !there.is_empty() {
                targets.push(TellTarget { label: format!("To every agent on {}:", m.module.name), sessions: there, task: None });
            }
        }
        if !live.is_empty() {
            targets.push(TellTarget { label: "To every agent:".into(), sessions: live.iter().map(|s| s.id.clone()).collect(), task: None });
        }
        if targets.is_empty() {
            targets.push(TellTarget { label: "To a new agent:".into(), sessions: vec![], task: None });
        }
        self.mode = Mode::Tell { targets, ix: 0, pick: None };
        self.open_input(if self.snap.tasks.is_empty() { "Say what you want built" } else { "Say it in your own words" }, window, cx);
        self.touch(cx);
    }

    pub fn ready_lines(&self) -> Vec<String> {
        let Mode::Tell { targets, ix, .. } = &self.mode else { return vec![] };
        if targets[*ix].sessions.is_empty() {
            return vec![];
        }
        let title = targets[*ix].task.as_ref().or(self.selected.as_ref()).and_then(|t| self.snap.task(t)).map(|t| t.task.title.clone());
        ["Stop here. Ship it with the known gaps.".to_string()].into_iter().chain(title.map(|t| format!("Get back to {t}."))).chain(["Pause.".into()]).collect()
    }

    pub fn send(&mut self, text: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.input.read(cx).content.trim().to_string();
        let ready = self.ready_lines();
        let Mode::Tell { targets, ix, pick } = &self.mode else { return };
        let text = text.or((!typed.is_empty()).then_some(typed)).or(pick.and_then(|p| ready.get(p).cloned()));
        let Some(text) = text else { return };
        let t = &targets[*ix];
        let (sessions, task) = (t.sessions.clone(), t.task.clone());
        let land = task.clone().or_else(|| self.selected.clone());
        self.mode = Mode::Normal;
        self.focus_handle.focus(window, cx);
        if sessions.is_empty() {
            self.start_hold(vec![], Some(Fresh { task, text }), None, cx);
        } else {
            let acts = sessions.into_iter().map(|session| Act::Tell { session, text: text.clone() }).collect();
            self.start_hold(acts, None, None, cx);
        }
        if let Some(t) = land.filter(|_| !self.still) {
            self.message = Some((Instant::now(), t));
        }
        self.touch(cx);
    }

    fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = Mode::Find { pick: 0 };
        self.open_input("A word from its title", window, cx);
        self.touch(cx);
    }

    pub fn found(&self, cx: &Context<Self>) -> Vec<String> {
        let q = self.input.read(cx).content.trim().to_lowercase();
        if q.is_empty() {
            return vec![];
        }
        let mut v: Vec<(usize, &TaskView)> = self
            .snap
            .tasks
            .iter()
            .filter_map(|t| {
                let title = t.task.title.to_lowercase();
                title.find(&q).map(|i| if i == 0 { 0 } else { 1 }).or((t.task.id.to_lowercase() == q).then_some(0)).map(|r| (r, t))
            })
            .collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().take(6).map(|x| x.1.task.id.clone()).collect()
    }

    pub fn open_found(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = Mode::Normal;
        self.focus_handle.focus(window, cx);
        self.select(id, cx);
    }

    // ---- keys and pointer ----

    pub fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = &e.keystroke.modifiers;
        if m.platform || m.control || m.alt {
            return;
        }
        let name = e.keystroke.key.as_str();
        // What was typed, whatever the keyboard layout.
        let k = match e.keystroke.key_char.as_deref() {
            Some(c) if c.chars().count() == 1 && !c.trim().is_empty() => c,
            _ => name,
        };
        if self.type_key(name, m.shift, window, cx) || self.command_key(k, name, m.shift, window, cx) {
            cx.stop_propagation();
        }
    }

    /// Keys that steer an open input line. The rest of the keys are text.
    fn type_key(&mut self, name: &str, shift: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let empty = self.input.read(cx).content.is_empty();
        let ready = self.ready_lines().len();
        let found = if matches!(self.mode, Mode::Find { .. }) { self.found(cx) } else { vec![] };
        let words = self.asking().is_some_and(|d| d.decision.options.is_empty());
        match (&mut self.mode, name) {
            (Mode::Tell { .. } | Mode::Find { .. }, "escape") => {
                self.focus_handle.focus(window, cx);
                self.leave(cx);
            }
            (Mode::Tell { targets, ix, pick }, "tab") => {
                let n = targets.len();
                *ix = (*ix + if shift { n - 1 } else { 1 }) % n;
                *pick = None;
                cx.notify();
            }
            (Mode::Tell { pick, .. }, "up" | "down") if empty && ready > 0 => {
                *pick = Some(match (*pick, name) {
                    (None, "up") => ready - 1,
                    (None, _) => 0,
                    (Some(i), "up") => i.saturating_sub(1),
                    (Some(i), _) => (i + 1).min(ready - 1),
                });
                cx.notify();
            }
            (Mode::Tell { .. }, "enter") => self.send(None, window, cx),
            (Mode::Find { pick }, "up" | "down") => {
                *pick = if name == "up" { pick.saturating_sub(1) } else { (*pick + 1).min(found.len().saturating_sub(1)) };
                cx.notify();
            }
            (Mode::Find { pick }, "enter") => {
                if let Some(id) = found.get(*pick).cloned() {
                    self.open_found(&id, window, cx);
                }
            }
            (Mode::Focus(_), "enter") if words => self.answer(None, cx),
            (Mode::Focus(_), "escape") if words => {
                self.focus_handle.focus(window, cx);
                self.leave(cx);
            }
            _ => return false,
        }
        true
    }

    fn command_key(&mut self, k: &str, name: &str, shift: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match &mut self.mode {
            Mode::Tell { .. } | Mode::Find { .. } => return false,
            Mode::Focus(a) => {
                if a.ix >= a.queue.len() && k != "u" {
                    self.leave(cx);
                    return true;
                }
                let n = a.queue.get(a.ix).and_then(|d| self.snap.decision(d)).map_or(0, |d| d.decision.options.len());
                if n == 0 && a.ix < a.queue.len() {
                    return false;
                }
                match k {
                    "up" | "k" => a.pick = a.pick.saturating_sub(1),
                    "down" | "j" => a.pick = (a.pick + 1).min(n.saturating_sub(1)),
                    "a" | "b" | "c" | "d" => {
                        let i = (k.as_bytes()[0] - b'a') as usize;
                        self.answer(Some(i), cx);
                    }
                    "enter" => {
                        let i = a.pick;
                        self.answer(Some(i), cx);
                    }
                    "s" => {
                        self.next_question(cx);
                        self.ready_input(window, cx);
                    }
                    "u" => self.undo(window, cx),
                    "escape" | "f" => self.leave(cx),
                    "q" => cx.quit(),
                    _ => return false,
                }
                cx.notify();
                return true;
            }
            Mode::Help => {
                self.leave(cx);
                return true;
            }
            Mode::Open if matches!(k, "escape" | "enter") => {
                self.leave(cx);
                return true;
            }
            _ => {}
        }
        let tab = |d: usize| View::TABS[(View::TABS.iter().position(|v| *v == self.view).unwrap_or(0) + d) % 5];
        match k {
            "1" | "2" | "3" | "4" | "5" => self.go(View::TABS[(k.as_bytes()[0] - b'1') as usize], cx),
            _ if name == "tab" => self.go(tab(if shift { 4 } else { 1 }), cx),
            "left" | "h" => self.arrow((-1., 0.), cx),
            "right" | "l" => self.arrow((1., 0.), cx),
            "up" | "k" => self.arrow((0., -1.), cx),
            "down" | "j" => self.arrow((0., 1.), cx),
            _ if name == "space" => self.needs_me(cx),
            "enter" if self.view == View::You => self.press(0, window, cx),
            "enter" if self.view == View::Map => {
                let next = self.selected.as_ref().and_then(|t| {
                    let m = self.snap.module(&self.snap.task(t)?.task.module)?;
                    let i = m.tasks.iter().position(|x| x == t)?;
                    m.tasks.get((i + 1) % m.tasks.len()).cloned()
                });
                if let Some(t) = next {
                    self.select(&t, cx);
                }
            }
            "enter" => {
                self.mode = Mode::Open;
                self.scroll.set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
                cx.notify();
            }
            "escape" => {
                self.round = None;
                self.phase = None;
                self.page = 0;
                self.touch(cx);
            }
            "f" => self.ask(None, window, cx),
            "t" => self.tell(None, window, cx),
            "a" | "b" | "c" | "d" if self.view == View::You => self.press((k.as_bytes()[0] - b'a') as usize, window, cx),
            "s" if self.view == View::You => {
                let i = self.item_ix();
                if let Some(id) = self.items().get(i).map(|a| a.id.clone()) {
                    // Pressed again on a skipped item, it goes to the very end all the same.
                    self.skipped.insert(id);
                    self.item = None;
                    self.pick_item(i.min(self.items().len() - 1), cx);
                }
            }
            "u" => self.undo(window, cx),
            "[" | "]" if self.view == View::Course && !self.snap.phases.is_empty() => {
                let n = self.snap.phases.len();
                let i = self.phase_ix();
                self.phase = Some(if k == "[" { i.saturating_sub(1) } else { (i + 1).min(n - 1) });
                self.touch(cx);
            }
            "[" | "]" if self.view == View::Rounds => {
                let last = self.snap.rounds.len().saturating_sub(1) / self.now_layout.page.max(1);
                self.page = if k == "[" { (self.page + 1).min(last) } else { self.page.saturating_sub(1) };
                self.round = None;
                self.touch(cx);
            }
            "." => {
                let doing: Vec<String> = self.snap.tasks.iter().filter(|t| t.standing == Standing::Doing).map(|t| t.task.id.clone()).collect();
                let at = doing.iter().position(|t| Some(t) == self.selected.as_ref()).map_or(0, |i| i + 1);
                match doing.get(at % doing.len().max(1)).cloned() {
                    Some(t) => self.select(&t, cx),
                    None => self.say("No agent is working on a task.", 3, cx),
                }
            }
            "/" => self.find(window, cx),
            "?" => {
                self.mode = Mode::Help;
                cx.notify();
            }
            "q" => cx.quit(),
            _ => return false,
        }
        true
    }

    fn dot_under(&self, at: P) -> Option<String> {
        self.now_layout
            .dots
            .iter()
            .filter(|d| d.shown)
            .map(|d| (d, (d.at.x - at.x).hypot(d.at.y - at.y)))
            .filter(|(d, far)| *far <= d.r.max(5.) + 5.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(d, _)| d.id.clone())
    }

    pub fn point(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let at = p(e.position.x.into(), e.position.y.into());
        let on = !matches!(self.mode, Mode::Open | Mode::Help);
        let hover = if on { self.dot_under(at) } else { None };
        let target = on && !matches!(self.mode, Mode::Focus(_)) && self.now_layout.hits.iter().any(|h| h.0.contains(at));
        if hover != self.hover || target != self.hover_target {
            (self.hover, self.hover_target) = (hover, target);
            cx.notify();
        }
    }

    pub fn click(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if e.button != MouseButton::Left || matches!(self.mode, Mode::Focus(_) | Mode::Open | Mode::Help) {
            return;
        }
        let at = p(e.position.x.into(), e.position.y.into());
        if let Some(id) = self.dot_under(at) {
            self.walk = None;
            return self.select(&id, cx);
        }
        if let Some((_, t)) = self.now_layout.hits.iter().rev().find(|h| h.0.contains(at)).cloned() {
            self.follow(t, window, cx);
        }
    }

    pub fn minimize(&mut self, _: &Minimize, window: &mut Window, _: &mut Context<Self>) {
        window.minimize_window();
    }

    pub fn close(&mut self, _: &CloseWindow, window: &mut Window, _: &mut Context<Self>) {
        window.remove_window();
    }
}
