//! A made-up project with some history, for `--sample`, first looks and tests.

use crate::{Entry, Event, FindingLevel, Observation, Plan, Round, Session, SessionState, Snapshot};

pub fn plan() -> Plan {
    Plan::parse(include_str!("sample.toml")).expect("the sample plan is valid")
}

pub fn log(now: i64) -> Vec<Entry> {
    #[allow(clippy::type_complexity)]
    // Minutes ago, session, tool, task, files.
    let rounds: &[(i64, &str, &str, Option<&str>, &[&str])] = &[
        (460, "s1", "Claude Code", Some("L-11"), &["crates/sync/src/log.rs"]),
        (420, "s1", "Claude Code", Some("L-11"), &["crates/sync/src/log.rs", "crates/sync/src/lib.rs"]),
        (380, "s2", "Codex", Some("L-10"), &["crates/auth/src/invite.rs"]),
        (330, "s1", "Claude Code", Some("L-12"), &["crates/sync/src/merge.rs"]),
        (290, "s2", "Codex", Some("L-13"), &["services/api/src/live.rs"]),
        (240, "s3", "T3 Code", Some("L-21"), &["packages/kit/src/button.css"]),
        (200, "s1", "Claude Code", Some("L-12"), &["crates/sync/src/merge.rs", "crates/sync/tests/merge.rs"]),
        (160, "s3", "T3 Code", Some("L-21"), &["packages/kit/src/button.css", "packages/kit/src/tokens.css"]),
        (120, "s3", "T3 Code", Some("L-21"), &["packages/kit/src/button.css"]),
        (95, "s2", "Codex", Some("L-13"), &["services/api/src/live.rs"]),
        (70, "s3", "T3 Code", Some("L-21"), &["packages/kit/src/button.css"]),
        (48, "s1", "Claude Code", Some("L-12"), &["crates/sync/src/merge.rs"]),
        (31, "s2", "Codex", Some("L-13"), &["services/api/src/live.rs", "README.md", "docs/style.md", "docs/index.md", "docs/faq.md"]),
        (12, "s1", "Claude Code", Some("L-12"), &["crates/sync/src/merge.rs"]),
        (4, "s3", "T3 Code", Some("L-21"), &["packages/kit/src/button.css"]),
    ];
    let mut out: Vec<Entry> = rounds
        .iter()
        .enumerate()
        .map(|(i, (ago, session, tool, task, files))| Entry {
            at: now - ago * 60,
            by: tool.to_string(),
            event: Event::Round(Round {
                id: format!("r{i}"),
                tool: tool.to_string(),
                session: session.to_string(),
                task: task.map(String::from),
                started: now - ago * 60 - 600,
                ended: now - ago * 60,
                files: files.iter().map(|f| f.to_string()).collect(),
                commands: 3,
            }),
        })
        .collect();
    out.push(Entry {
        at: now - 300 * 60,
        by: "Codex".into(),
        event: Event::Finding { task: "L-10".into(), text: "An invite link never expires.".into(), level: FindingLevel::Gap },
    });
    out.sort_by_key(|e| e.at);
    out
}

pub fn observation(now: i64) -> Observation {
    let s = |id: &str, tool: &str, title: &str, state, ago: i64, task: &str| Session {
        id: id.into(),
        tool: tool.into(),
        title: title.into(),
        cwd: "/work/lantern".into(),
        state,
        last: now - ago * 60,
        task: Some(task.into()),
        hints: vec![],
        can_tell: true,
    };
    Observation {
        sessions: vec![
            s("s1", "Claude Code", "Merge two edits", SessionState::Working, 0, "L-12"),
            s("s2", "Codex", "Live connection", SessionState::Waiting, 9, "L-13"),
            s("s3", "T3 Code", "Button hover states", SessionState::Working, 1, "L-21"),
        ],
        rounds: vec![],
        problems: vec![],
    }
}

pub fn snapshot(now: i64) -> Snapshot {
    Snapshot::build(&plan(), &log(now), &observation(now), now)
}
