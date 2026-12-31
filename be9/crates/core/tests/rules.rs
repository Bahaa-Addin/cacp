use be9_core::*;

const NOW: i64 = 1_800_000_000;

fn at(min_ago: i64, event: Event) -> Entry {
    Entry { at: NOW - min_ago * 60, by: "test".into(), event }
}
fn round(id: &str, task: Option<&str>, files: &[&str]) -> Event {
    Event::Round(Round { id: id.into(), tool: "Codex".into(), session: "s".into(), task: task.map(Into::into), ended: 1, files: files.iter().map(|s| s.to_string()).collect(), ..Default::default() })
}
fn build(log: &[Entry]) -> Snapshot {
    Snapshot::build(&sample::plan(), log, &Observation::default(), NOW)
}
fn done(task: &str) -> Event {
    Event::Status { task: task.into(), status: Status::Done }
}

#[test]
fn sample_reads_as_drifting_with_a_ranked_queue() {
    let plan = sample::plan();
    plan.validate().unwrap();
    let s = sample::snapshot(NOW);
    assert_eq!(s.course.heading, Heading::Drifting, "{}", s.course.verdict);
    let kinds: Vec<Kind> = s.attention.iter().map(|a| a.kind).collect();
    assert_eq!(kinds, [Kind::Decision, Kind::Waiting, Kind::Drift, Kind::Enough, Kind::Yours]);
    // A decision only the next phase needs stays out of the queue.
    assert!(s.decision("D-2").unwrap().can_wait);
    // Decision, drift and enough point at tasks; the default selection is the top one.
    assert_eq!(s.default_task(), Some("L-12"));
    serde_json::to_string(&s).unwrap();
}

#[test]
fn each_call_has_its_reason() {
    let s = build(&[
        at(9, round("a", Some("L-12"), &["crates/sync/src/a.rs"])),
        at(8, round("b", Some("L-21"), &["packages/kit/a.css"])),
        at(7, round("c", Some("L-12"), &["docs/a.md", "docs/b.md", "crates/sync/a.rs"])),
        at(6, round("d", Some("L-30"), &["services/flights/a.rs"])),
        at(5, round("e", None, &["apps/phone/a.ts"])),
        at(4, round("f", None, &["elsewhere/a.ts"])),
        at(3, round("g", None, &[])),
        // A folder whose name only starts the same is not inside the module.
        at(2, round("h", Some("L-12"), &["crates/sync-old/a.rs"])),
    ]);
    let calls: Vec<Call> = s.rounds.iter().map(|r| r.call).collect();
    use Call::*;
    assert_eq!(calls, [OnCourse, Side, Off, Side, Side, Off, Off]);
    assert!(s.rounds.iter().all(|r| !r.reason.is_empty()));
}

#[test]
fn past_its_limit_a_task_becomes_side_work_and_asks_to_stop() {
    let mut log: Vec<Entry> = (0..9).map(|i| at(60 - i, round(&format!("r{i}"), Some("L-12"), &["crates/sync/a.rs"]))).collect();
    let s = build(&log);
    assert_eq!(s.rounds.iter().filter(|r| r.call == Call::OnCourse).count(), 8);
    assert_eq!(s.rounds[8].call, Call::Side);
    let a = s.attention.iter().find(|a| a.kind == Kind::Enough).unwrap();
    assert_eq!(a.actions[0].label, "Stop here");

    // Pressing it ends the task and leaves a known gap.
    for act in &a.actions[0].acts {
        if let Act::Log { event } = act {
            log.push(at(0, event.clone()));
        }
    }
    let s = build(&log);
    let t = s.task("L-12").unwrap();
    assert_eq!((t.standing, t.gaps.len()), (Standing::Done, 1));
    assert!(!s.attention.iter().any(|a| a.kind == Kind::Enough));

    // More rounds instead: the queue lets go until they are used.
    let mut log: Vec<Entry> = log[..9].to_vec();
    log.push(at(0, Event::Allow { task: "L-12".into(), rounds: 3 }));
    assert!(!build(&log).attention.iter().any(|a| a.kind == Kind::Enough));
}

#[test]
fn a_judgment_does_not_change_later() {
    let mut log = vec![at(50, round("a", Some("L-21"), &["packages/kit/a.css"]))];
    let before = build(&log).rounds[0].reason.clone();
    for t in ["L-12", "L-13", "L-14", "L-15", "L-16", "L-17"] {
        log.push(at(10, done(t)));
    }
    let s = build(&log);
    assert_eq!(s.rounds[0].reason, before);
    // With every core task done the phase is ready, though polish is open.
    assert_eq!(s.course.heading, Heading::ReadyToShip);
    assert_eq!(s.attention[0].kind, Kind::Ship);
    log.push(at(1, Event::Ship { phase: "P2".into() }));
    let s = build(&log);
    assert_eq!(s.open_phase.as_deref(), Some("P3"));
    assert_eq!(s.task("L-30").unwrap().standing, Standing::Blocked);
    assert!(s.attention.iter().any(|a| a.decision.as_deref() == Some("D-2")));
}

#[test]
fn a_blocker_reopens_a_done_task_but_a_gap_does_not() {
    let f = |level| at(1, Event::Finding { task: "L-11".into(), text: "x".into(), level });
    assert_eq!(build(&[f(FindingLevel::Gap)]).task("L-11").unwrap().standing, Standing::Done);
    assert_eq!(build(&[f(FindingLevel::Blocks)]).task("L-11").unwrap().standing, Standing::Doing);
}

#[test]
fn answering_a_drift_starts_the_count_again() {
    let mut log: Vec<Entry> = (0..5).map(|i| at(60 - i, round(&format!("r{i}"), None, &["elsewhere/a"]))).collect();
    assert_eq!(build(&log).course.heading, Heading::Drifting);
    log.push(at(1, Event::Accept));
    assert_eq!(build(&log).course.heading, Heading::JustStarting);
}

#[test]
fn quiet_is_stalled_and_empty_is_starting() {
    let log = [Entry { at: NOW - 3 * 86_400, by: "t".into(), event: Event::Round(Round { id: "a".into(), task: Some("L-12".into()), ended: NOW - 3 * 86_400, files: vec!["crates/sync/a".into()], ..Default::default() }) }];
    assert_eq!(build(&log).course.heading, Heading::Stalled);
    let started = [log[0].clone(), at(1, Event::Status { task: "L-13".into(), status: Status::Doing })];
    assert_ne!(build(&started).course.heading, Heading::Stalled);
    let s = Snapshot::build(&Plan::default(), &[], &Observation::default(), NOW);
    assert_eq!(s.course.heading, Heading::JustStarting);
    assert!(s.attention.is_empty() && s.default_task().is_none());
}

#[test]
fn only_a_dated_finish_makes_later_rounds_side_work() {
    let r = |min, id| at(min, round(id, Some("L-11"), &["crates/sync/a.rs"]));
    let s = build(&[r(9, "a"), at(5, done("L-11")), r(3, "b")]);
    assert_eq!([s.rounds[0].call, s.rounds[1].call], [Call::OnCourse, Call::Side]);
}

#[test]
fn bad_plans_are_refused() {
    let bad = |t: &str| Plan::parse(t).and_then(|p| p.validate()).unwrap_err().to_string();
    assert!(bad("[[task]]\nid='a'\ntitle='a'\nneeds=['b']\n[[task]]\nid='b'\ntitle='b'\nneeds=['a']").contains("wait on each other"));
    assert!(bad("[[task]]\nid='a'\ntitle='a'\nneeds=['zz']").contains("zz"));
    assert!(bad("[[task]]\nid='a'\ntitle='a'\n[[task]]\nid='a'\ntitle='b'").contains("two tasks"));
}

#[test]
fn ids_match_whole_words_only() {
    let p = sample::plan();
    assert_eq!(snapshot::find_task("feature/l-12-merge", &p).as_deref(), Some("L-12"));
    assert_eq!(snapshot::find_task("L-123", &p), None);
    assert_eq!(snapshot::find_task("été L-1", &p).as_deref(), Some("L-1"));
}

#[test]
fn the_log_survives_a_round_trip_and_never_counts_twice() {
    let dir = std::env::temp_dir().join(format!("be9-core-{}", std::process::id()));
    std::fs::create_dir_all(dir.join(".be9")).unwrap();
    std::fs::write(dir.join(".be9/project.toml"), include_str!("../src/sample.toml")).unwrap();
    let store = Store::find(&dir).unwrap();
    let mut seen = sample::observation(now());
    seen.rounds = sample::log(now()).into_iter().filter_map(|e| if let Event::Round(r) = e.event { Some(r) } else { None }).collect();
    assert_eq!(store.record(&seen).unwrap(), 15);
    assert_eq!(store.record(&seen).unwrap(), 0);
    assert_eq!(store.snapshot(&seen).unwrap().rounds.len(), 15);
    std::fs::remove_dir_all(dir).unwrap();
}
