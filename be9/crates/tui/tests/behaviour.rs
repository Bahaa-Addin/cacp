//! What a person relies on: one selection everywhere, nothing sent that they took back,
//! answers that are written, and a picture at any size.

use be9_core::*;
use be9_tui::app::{App, HOLD, Hit, Mode, View};
use be9_tui::{Sample, theme::Theme, view};
use ratatui::crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{Terminal, backend::TestBackend};
use std::time::{Duration, Instant};

struct Hands {
    app: App,
    at: Instant,
    size: (u16, u16),
}

impl Hands {
    fn on(snap: Snapshot) -> Self {
        let at = Instant::now();
        let mut h = Hands { app: App::new(snap, Theme::FULL, false, false, at), at, size: (110, 32) };
        h.draw();
        h
    }

    fn sample() -> Self {
        Self::on(sample::snapshot(now()))
    }

    fn draw(&mut self) -> String {
        let mut t = Terminal::new(TestBackend::new(self.size.0, self.size.1)).unwrap();
        t.draw(|f| view::draw(f, &self.app)).unwrap();
        t.backend().buffer().content().iter().map(|c| c.symbol()).collect()
    }

    fn press(&mut self, key: KeyCode) {
        self.app.update(KeyEvent::from(key), self.at);
        self.draw();
    }

    fn keys(&mut self, keys: &str) {
        keys.chars().for_each(|c| self.press(KeyCode::Char(c)));
    }

    fn wait(&mut self, d: Duration) {
        self.at += d;
        self.app.tick(self.at);
    }

    /// The outbox as one list of acts.
    fn sent(&mut self) -> Vec<Act> {
        self.app.outbox.drain(..).flatten().collect()
    }
}

fn large() -> Plan {
    let mut p = Plan::default();
    p.project.phase = "P3".into();
    for i in 0..12 {
        p.phases.push(Phase { id: format!("P{i}"), name: format!("Phase {i}"), promise: "It can be shown to a real person. ".repeat(4) });
    }
    for i in 0..13usize {
        let needs = if i > 1 { vec![format!("m{}", i / 2)] } else { vec![] };
        p.modules.push(Module { id: format!("m{i}"), name: format!("Module {i}"), job: "Does one thing. ".repeat(8), needs, paths: vec![] });
    }
    for i in 0..110usize {
        p.tasks.push(Task {
            id: format!("T-{i}"),
            title: format!("Task {i} with a title that is far too long for any column 日本語"),
            phase: format!("P{}", (i / 5).min(3) + i / 60 * (i % 9)),
            module: if i % 13 == 0 { String::new() } else { format!("m{}", i % 13) },
            weight: [Weight::Core, Weight::Support, Weight::Core, Weight::Polish][i % 4],
            owner: if i % 9 == 0 { Owner::Person } else { Owner::Agent },
            status: [Status::Todo, Status::Doing, Status::Done, Status::Review][i / 3 % 4],
            needs: if i > 0 { vec![format!("T-{}", i / 20)] } else { vec![] },
            ..Default::default()
        });
        if i / 20 == i {
            p.tasks[i].needs.clear();
        }
    }
    let open = Decision { id: "D".into(), question: "What should it be called? ".repeat(6), holds: vec!["T-1".into()], ..Default::default() };
    p.decisions.push(open);
    p.validate().unwrap();
    p
}

#[test]
fn every_perspective_shares_one_selection() {
    let mut h = Hands::sample();
    assert_eq!(h.app.sel.as_deref(), Some("L-12"));
    h.press(KeyCode::Up);
    assert_eq!(h.app.sel.as_deref(), Some("L-13"));
    for (key, view) in [('2', View::Chain), ('3', View::Map), ('4', View::Rounds), ('5', View::You), ('1', View::Course)] {
        h.keys(&key.to_string());
        assert_eq!((h.app.view, h.app.sel.as_deref()), (view, Some("L-13")));
    }
    // You opened on the item about that task, so moving there moves the selection too.
    h.keys("5");
    assert_eq!(h.app.current_item().unwrap().kind, Kind::Waiting);
    h.press(KeyCode::Up);
    assert_eq!(h.app.sel.as_deref(), Some("L-12"));
}

#[test]
fn every_task_in_the_phase_can_be_reached_with_the_arrows() {
    let mut h = Hands::sample();
    let phase = |id: &str| h.app.snap.task(id).unwrap().task.phase.clone();
    let want: Vec<String> = h.app.snap.tasks.iter().map(|t| t.task.id.clone()).filter(|t| phase(t) == "P2").collect();
    let mut seen = vec!["L-12".to_string()];
    let mut next = 0;
    while next < seen.len() {
        for d in [KeyCode::Left, KeyCode::Right, KeyCode::Up, KeyCode::Down] {
            h.app.select(&seen[next]);
            h.draw();
            h.press(d);
            let id = h.app.sel.clone().unwrap();
            if want.contains(&id) && !seen.contains(&id) {
                seen.push(id);
            }
        }
        next += 1;
    }
    assert_eq!(seen.len(), want.len());
}

#[test]
fn a_decision_is_answered_in_focus_mode_and_can_be_taken_back() {
    let mut h = Hands::sample();
    let mut world = Sample::new();
    h.press(KeyCode::Char(' '));
    h.press(KeyCode::Enter);
    assert!(matches!(h.app.mode, Mode::Focus(_)));
    h.keys("b");
    let want = Act::Log { event: Event::Answer { decision: "D-1".into(), choice: Some(1), note: String::new() } };
    assert_eq!(h.app.outbox, vec![vec![want]]);
    world.turn(&mut h.app);
    assert!(h.app.snap.decision("D-1").unwrap().answered);
    h.keys("u");
    world.turn(&mut h.app);
    assert!(!h.app.snap.decision("D-1").unwrap().answered);
    assert!(h.app.queue().iter().any(|a| a.kind == Kind::Decision));
}

#[test]
fn a_question_without_options_takes_a_written_answer() {
    let mut h = Hands::on(Snapshot::build(&large(), &[], &Observation::default(), now()));
    h.keys("fbe9 quits");
    h.press(KeyCode::Enter);
    let want = Act::Log { event: Event::Answer { decision: "D".into(), choice: None, note: "be9 quits".into() } };
    assert_eq!(h.sent(), vec![want]);
}

#[test]
fn a_message_waits_five_seconds_and_undo_stops_it() {
    let mut h = Hands::sample();
    let tell = |h: &mut Hands| {
        h.keys("thello");
        h.press(KeyCode::Enter);
        h.wait(HOLD - Duration::from_millis(1));
        assert!(h.sent().is_empty());
    };
    tell(&mut h);
    h.keys("u");
    h.wait(HOLD * 2);
    h.app.deliver_all();
    assert!(h.sent().is_empty());

    tell(&mut h);
    h.wait(Duration::from_millis(1));
    assert_eq!(h.sent(), vec![Act::Tell { session: "s1".into(), text: "hello".into() }]);

    // Once sent, it shows in the agent's lane.
    let mut world = Sample::new();
    h.app.outbox = vec![vec![Act::Tell { session: "s1".into(), text: "hello".into() }]];
    world.turn(&mut h.app);
    assert_eq!(h.app.snap.told.len(), 1);

    // Quitting delivers what still waits.
    tell(&mut h);
    h.keys("q");
    h.app.deliver_all();
    assert_eq!(h.sent().len(), 1);
}

#[test]
fn a_button_is_held_too_and_its_item_leaves_the_list_once() {
    let mut h = Hands::sample();
    h.keys("5");
    let before = h.app.queue().len();
    while h.app.current_item().unwrap().kind != Kind::Enough {
        h.press(KeyCode::Down);
    }
    h.press(KeyCode::Enter);
    h.press(KeyCode::Enter); // A nervous second press must not reach the next item.
    assert_eq!(h.app.holds.len(), 1);
    assert_eq!(h.app.queue().len(), before - 1);
    assert!(h.draw().contains("Stopping Button hover states here. Press u to undo."));
    h.keys("u");
    assert_eq!(h.app.queue().len(), before);
    h.wait(HOLD * 2);
    assert!(h.sent().is_empty());
}

#[test]
fn a_task_nobody_is_on_offers_to_start_an_agent() {
    let mut h = Hands::sample();
    h.app.select("L-17");
    h.keys("t");
    h.press(KeyCode::Enter);
    h.wait(HOLD);
    assert_eq!(h.sent(), vec![Act::Start { task: "L-17".into() }]);
    h.keys("tkeep it small");
    h.press(KeyCode::Enter);
    h.wait(HOLD);
    assert_eq!(h.sent(), vec![Act::Begin { task: Some("L-17".into()), text: "keep it small".into() }]);
    h.app.select("L-15");
    h.keys("t");
    assert!(h.draw().contains("Nobody is on Conflict message."));
    h.press(KeyCode::Enter);
    h.wait(HOLD);
    assert!(h.sent().is_empty());
}

#[test]
fn an_empty_project_starts_with_the_persons_words() {
    let mut h = Hands::on(Snapshot::build(&Plan::default(), &[], &Observation::default(), now()));
    h.keys("t");
    h.press(KeyCode::Enter); // Nothing said, nothing started.
    assert!(h.app.holds.is_empty());
    h.keys("a trip planner");
    h.press(KeyCode::Enter);
    h.wait(HOLD);
    assert_eq!(h.sent(), vec![Act::Begin { task: None, text: "a trip planner".into() }]);
}

#[test]
fn a_click_selects_a_dot() {
    let mut h = Hands::sample();
    let (r, _) = h.app.hits.borrow().iter().find(|x| x.1 == Hit::Task("L-19".into())).cloned().unwrap();
    let ev = MouseEvent { kind: MouseEventKind::Down(MouseButton::Left), column: r.x, row: r.y, modifiers: ratatui::crossterm::event::KeyModifiers::NONE };
    h.app.mouse(ev, h.at);
    assert_eq!(h.app.sel.as_deref(), Some("L-19"));
}

#[test]
fn it_draws_at_every_size() {
    let t = now();
    let empty = Snapshot::build(&Plan::default(), &[], &Observation::default(), t);
    let big = Snapshot::build(&large(), &sample::log(t), &sample::observation(t), t);
    let modes = ["", "f", "f\t", "thello there, this is a long line", "t", "/a", "?", "\n"];
    for snap in [sample::snapshot(t), empty, big] {
        let mut h = Hands::on(snap);
        for size in [(1, 1), (2, 40), (79, 24), (80, 24), (103, 28), (104, 28), (110, 32), (200, 5), (200, 60)] {
            h.size = size;
            for v in '1'..='5' {
                for mode in modes {
                    h.press(KeyCode::Esc);
                    h.keys(&v.to_string());
                    for c in mode.chars() {
                        h.press(match c {
                            '\t' => KeyCode::Tab,
                            '\n' => KeyCode::Enter,
                            c => KeyCode::Char(c),
                        });
                    }
                    if mode.is_empty() {
                        for k in [KeyCode::Down, KeyCode::Right, KeyCode::Up, KeyCode::Left, KeyCode::Char(']'), KeyCode::Char('['), KeyCode::Char('.')] {
                            h.press(k);
                        }
                    }
                }
            }
        }
    }
}
