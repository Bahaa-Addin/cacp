//! Be9 in the terminal. `app` holds the state, `view` draws it, and this file connects both
//! to the terminal, the `.be9` folder and the agents. Nothing slow ever runs on the screen's thread.

pub mod app;
pub mod text;
pub mod theme;
pub mod view;

use anyhow::{Context, Result};
use app::App;
use be9_core::{Act, Entry, Event, Observation, Plan, Snapshot, Store, now, sample};
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event as Input, KeyEventKind,
};
use ratatui::crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode};
use ratatui::crossterm::{cursor, execute};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};
use theme::Theme;

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Show the made-up project. Nothing is read or written.
    pub sample: bool,
    /// Nothing moves by itself.
    pub still: bool,
}

pub fn run(store: Option<Store>, opts: Options) -> Result<()> {
    let start = Instant::now();
    let (snap, problem, world) = if opts.sample {
        let world = Sample::new();
        (world.snapshot(), None, World::Sample(Box::new(world)))
    } else {
        let store = store.context("There is no Be9 project to show.")?;
        let nothing = Observation::default();
        let (snap, problem) = match store.snapshot(&nothing) {
            Ok(s) => (s, None),
            Err(e) => (Snapshot::build(&Plan::default(), &[], &nothing, now()), Some(one_line(&e, &store))),
        };
        (snap, problem, World::Live(Live::start(store)))
    };
    let mut app = App::new(snap, Theme::detect(), opts.still, opts.sample, start);
    app.problem = problem;

    let screen = Screen::enter()?;
    let mut world = world;
    let result = screen_loop(&mut app, &mut world);
    drop(screen);

    // What was still on hold goes out now, and the person hears how it went.
    app.deliver_all();
    let said = world.finish(&mut app);
    for line in said {
        println!("{line}");
    }
    result
}

fn screen_loop(app: &mut App, world: &mut World) -> Result<()> {
    let mut terminal = Terminal::new(CrosstermBackend::new(std::io::stdout()))?;
    while !app.quit {
        terminal.draw(|f| view::draw(f, app))?;
        // Four frames a second at rest. A key is answered at once.
        if event::poll(Duration::from_millis(250))? {
            loop {
                let at = Instant::now();
                match event::read()? {
                    Input::Key(k) if k.kind != KeyEventKind::Release => app.update(k, at),
                    Input::Mouse(m) => app.mouse(m, at),
                    Input::Paste(s) => app.paste(&s),
                    _ => {}
                }
                if app.quit || !event::poll(Duration::ZERO)? {
                    break;
                }
                // The arrows go by what is on screen, so keep it true between keys.
                terminal.draw(|f| view::draw(f, app))?;
            }
        }
        app.tick(Instant::now());
        world.turn(app);
    }
    Ok(())
}

/// The terminal in full-screen mode, put back however this ends.
struct Screen;

impl Screen {
    fn enter() -> Result<Self> {
        let ui = thread::current().id();
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            // A worker that fails is reported in the view. Its message must not land on the picture.
            if thread::current().id() == ui {
                restore();
                before(info);
            }
        }));
        enable_raw_mode().context("Be9 needs a terminal to draw in.")?;
        let screen = Screen;
        execute!(std::io::stdout(), EnterAlternateScreen, EnableMouseCapture, EnableBracketedPaste, cursor::Hide)?;
        Ok(screen)
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        // After a panic the hook has already done this. Twice would write over its message.
        if !thread::panicking() {
            restore();
            let _ = std::panic::take_hook();
        }
    }
}

fn restore() {
    let _ = execute!(std::io::stdout(), DisableBracketedPaste, DisableMouseCapture, LeaveAlternateScreen, cursor::Show);
    let _ = disable_raw_mode();
}

/// An error as one calm line. Parse errors come with a drawing that does not fit here.
fn one_line(e: &anyhow::Error, store: &Store) -> String {
    let root = format!("{}/", store.root.display());
    let mut parts: Vec<String> = vec![];
    for cause in e.chain() {
        let text = cause.to_string();
        let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let mut keep: Vec<&str> = lines.first().copied().into_iter().collect();
        if lines.len() > 1 {
            keep.push(lines[lines.len() - 1]);
        }
        parts.push(keep.join(", "));
    }
    let mut line = parts.join(": ").replace(&root, "").replace(".be9/", "").replace("TOML parse error at ", "");
    if !line.ends_with('.') {
        line.push('.');
    }
    line
}

fn speaks(acts: &[Act]) -> bool {
    acts.iter().any(|a| matches!(a, Act::Tell { .. } | Act::Start { .. } | Act::Begin { .. }))
}

enum World {
    Sample(Box<Sample>),
    Live(Live),
}

impl World {
    /// Carries out what the person asked for and brings in what changed.
    fn turn(&mut self, app: &mut App) {
        match self {
            World::Sample(s) => s.turn(app),
            World::Live(l) => l.turn(app),
        }
    }

    fn finish(self, app: &mut App) -> Vec<String> {
        match self {
            World::Sample(_) => vec![],
            World::Live(l) => l.finish(app),
        }
    }
}

/// The made-up project: a plan, and a log that lives only in memory.
pub struct Sample {
    plan: Plan,
    log: Vec<Entry>,
    seen: Observation,
}

impl Sample {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let at = now();
        Sample { plan: sample::plan(), log: sample::log(at), seen: sample::observation(at) }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot::build(&self.plan, &self.log, &self.seen, now())
    }

    pub fn turn(&mut self, app: &mut App) {
        for acts in std::mem::take(&mut app.outbox) {
            for a in &acts {
                let event = match a {
                    Act::Log { event } => event.clone(),
                    Act::Tell { session, .. } => {
                        let s = self.seen.sessions.iter().find(|s| s.id == *session);
                        Event::Told { tool: s.map(|s| s.tool.clone()).unwrap_or_default(), session: session.clone(), task: None }
                    }
                    _ => continue,
                };
                self.log.push(Entry { at: now(), by: "you".into(), event });
            }
            app.did(Ok("This is the sample project, so no agent was reached.".into()), speaks(&acts));
            app.set_snapshot(self.snapshot());
        }
    }
}

enum News {
    Picture(Box<Snapshot>),
    Unreadable(String),
    Did { result: Result<String, String>, speaks: bool },
}

type Job = (Snapshot, Vec<Act>);

/// A real project. Three threads: one looks at the agents, one reads the folder, one acts.
struct Live {
    news: Receiver<News>,
    jobs: Sender<Job>,
    hands: JoinHandle<()>,
}

impl Live {
    fn start(store: Store) -> Self {
        let (tell_news, news) = channel();
        let (jobs, todo) = channel::<Job>();
        let (show, seen) = channel::<Observation>();

        let s = store.clone();
        thread::spawn(move || {
            loop {
                let look = || {
                    let mut o = be9_adapters::observe(&s.root);
                    if let Err(e) = s.record(&o) {
                        o.problems.push(format!("New rounds could not be saved: {}", one_line(&e, &s)));
                    }
                    o
                };
                let o = catch_unwind(AssertUnwindSafe(look)).unwrap_or_else(|_| Observation {
                    problems: vec!["Be9 could not look at the agents. It keeps trying.".into()],
                    ..Default::default()
                });
                if show.send(o).is_err() {
                    return;
                }
                thread::sleep(Duration::from_secs(2));
            }
        });

        let (s, tx) = (store.clone(), tell_news.clone());
        thread::spawn(move || {
            let mut last = Observation::default();
            let mut stamp = None;
            loop {
                let fresh = match seen.recv_timeout(Duration::from_millis(300)) {
                    Ok(o) => {
                        last = seen.try_iter().last().unwrap_or(o);
                        true
                    }
                    Err(RecvTimeoutError::Timeout) => false,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                let at = folder_stamp(&s);
                if !fresh && stamp.as_ref() == Some(&at) {
                    continue;
                }
                stamp = Some(at);
                let news = match s.snapshot(&last) {
                    Ok(snap) => News::Picture(Box::new(snap)),
                    Err(e) => News::Unreadable(one_line(&e, &s)),
                };
                if tx.send(news).is_err() {
                    return;
                }
            }
        });

        let hands = thread::spawn(move || {
            for (snap, acts) in todo {
                let result = catch_unwind(AssertUnwindSafe(|| be9_adapters::perform(&store, &snap, &acts, None)))
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("That did not work. Nothing else was changed")))
                    .map_err(|e| one_line(&e, &store));
                let _ = tell_news.send(News::Did { result, speaks: speaks(&acts) });
            }
        });
        Live { news, jobs, hands }
    }

    fn send(&self, app: &mut App) {
        for acts in std::mem::take(&mut app.outbox) {
            let _ = self.jobs.send((app.snap.clone(), acts));
        }
    }

    fn turn(&mut self, app: &mut App) {
        self.send(app);
        while let Ok(n) = self.news.try_recv() {
            match n {
                News::Picture(s) => {
                    app.problem = None;
                    app.set_snapshot(*s);
                }
                News::Unreadable(why) => app.problem = Some(why),
                News::Did { result, speaks } => app.did(result, speaks),
            }
        }
    }

    fn finish(self, app: &mut App) -> Vec<String> {
        self.send(app);
        drop(self.jobs);
        let _ = self.hands.join();
        self.news
            .try_iter()
            .filter_map(|n| match n {
                News::Did { result: Ok(line), speaks: true } => Some(line),
                News::Did { result: Err(e), .. } => Some(e),
                _ => None,
            })
            .collect()
    }
}

/// Changes whenever a plan file or the log does.
fn folder_stamp(store: &Store) -> Vec<(std::ffi::OsString, SystemTime, u64)> {
    let mut v: Vec<_> = std::fs::read_dir(store.dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((e.file_name(), m.modified().ok()?, m.len()))
        })
        .collect();
    v.sort();
    v
}
