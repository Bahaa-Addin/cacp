//! Contract tests on made-up transcripts and stand-in command line tools.

use be9_adapters::{Adapter, claude::Claude, codex::Codex, import_markdown, observe_with, orca::Orca, perform_with, t3::T3};
use be9_core::{Act, Event, Owner, SessionState, Size, Snapshot, Status, Store, Weight, sample};
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("be9-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("project/.be9")).unwrap();
        Self(dir.canonicalize().unwrap())
    }
    fn root(&self) -> PathBuf {
        self.0.join("project")
    }
    fn file(&self, path: &str, text: &str) -> PathBuf {
        let p = self.0.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, text).unwrap();
        p
    }
    /// A stand-in tool that records its arguments and input, then runs `body`.
    fn tool(&self, name: &str, body: &str) -> PathBuf {
        let out = self.0.join(format!("{name}.args"));
        let p = self.file(
            &format!("bin/{name}"),
            &format!(
                "#!/bin/sh\nfor a in \"$@\"; do printf '[%s]' \"$a\"; done >> '{0}'\ncat >> '{0}'\necho >> '{0}'\n{body}\n",
                out.display()
            ),
        );
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        p
    }
    fn args(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(format!("{name}.args"))).unwrap_or_default()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn age(path: &Path, secs: u64) {
    fs::File::options()
        .append(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(secs))
        .unwrap();
}

fn transcript(t: &Temp) -> PathBuf {
    let root = t.root();
    let r = root.display();
    let slug = be9_adapters::claude::slug(&root);
    let u = |uuid: &str, extra: &str, content: &str| {
        format!(
            r#"{{"type":"user","uuid":"{uuid}","cwd":"{r}","gitBranch":"t-1-login","timestamp":"2026-01-02T03:00:00Z"{extra},"message":{{"role":"user","content":{content}}}}}"#
        )
    };
    let a = |stop: &str, content: &str| {
        format!(
            r#"{{"type":"assistant","cwd":"{r}","timestamp":"2026-01-02T03:01:00Z","message":{{"stop_reason":{stop},"content":[{content}]}}}}"#
        )
    };
    let tool =
        |id: &str, name: &str, input: &str| format!(r#"{{"type":"tool_use","id":"{id}","name":"{name}","input":{input}}}"#);
    let edit = tool("1", "Edit", &format!(r#"{{"file_path":"{r}/src/login.rs"}}"#));
    let lines = [
        u("p1", "", r#""Build the login page""#),
        a(
            "\"tool_use\"",
            &format!("{edit},{}", tool("2", "Bash", r#"{"command":"ls"}"#)),
        ),
        u(
            "x",
            "",
            r#"[{"type":"tool_result","tool_use_id":"1"},{"type":"tool_result","tool_use_id":"2"}]"#,
        ),
        u("m", r#","isMeta":true"#, r#""injected""#),
        a("\"end_turn\"", r#"{"type":"text","text":"done"}"#),
        u("p2", "", r#""Now the tests""#).replace("03:00:00", "03:02:00"),
        a("\"tool_use\"", &tool("3", "Write", r#"{"file_path":"tests/a.rs"}"#)),
    ];
    let dir = format!("claude/projects/{slug}");
    let sub = format!(
        r#"{{"type":"assistant","isSidechain":true,"cwd":"{r}","timestamp":"2026-01-02T03:00:30Z","message":{{"content":[{}]}}}}"#,
        tool("9", "Edit", r#"{"file_path":"src/helper.rs"}"#)
    );
    t.file(&format!("{dir}/s1/subagents/agent-a.jsonl"), &(sub + "\n"));
    let path = t.file(&format!("{dir}/s1.jsonl"), &(lines.join("\n") + "\n"));
    age(&t.0.join(format!("{dir}/s1/subagents/agent-a.jsonl")), 500);
    path
}

#[test]
fn claude_rounds_states_and_tell() {
    let t = Temp::new("claude");
    let path = transcript(&t);
    let claude = Claude {
        config: t.0.join("claude"),
        bin: Some(t.tool("claude", "")),
    };
    let seen = claude.observe(&t.root()).unwrap();
    let s = &seen.sessions[0];
    assert_eq!((s.id.as_str(), s.state, s.can_tell), ("s1", SessionState::Working, false));
    assert_eq!(s.hints, ["t-1-login", "Build the login page"]);
    let r = &seen.rounds[0];
    assert_eq!((r.id.as_str(), r.commands), ("claude:s1:p1", 1));
    assert_eq!(r.files, ["src/login.rs", "src/helper.rs"]);
    assert!(r.ended > r.started - 1 && r.ended > 0);
    assert_eq!(seen.rounds[1].ended, 0);
    assert!(
        claude
            .tell(&t.root(), s, "hi")
            .unwrap_err()
            .to_string()
            .contains("middle of a round")
    );

    // New lines are picked up, and a finished turn can be resumed.
    let end = r#"{"type":"system","subtype":"turn_duration","timestamp":"2026-01-02T03:05:00Z"}"#;
    writeln!(fs::File::options().append(true).open(&path).unwrap(), "{end}").unwrap();
    let seen = claude.observe(&t.root()).unwrap();
    let s = &seen.sessions[0];
    assert_eq!((s.state, s.can_tell), (SessionState::Idle, true));
    assert!(seen.rounds[1].ended > 0);
    claude.tell(&t.root(), s, "--dangerously-skip-permissions").unwrap();
    assert!(
        t.args("claude")
            .contains("[-p][--resume][s1][--][--dangerously-skip-permissions]")
    );
    assert!(t.root().join(".be9/run/.gitignore").exists());
}

#[test]
fn a_question_means_waiting() {
    let t = Temp::new("ask");
    let path = transcript(&t);
    let ask = r#"{"type":"assistant","timestamp":"2026-01-02T03:05:00Z","message":{"content":[{"type":"tool_use","id":"q","name":"AskUserQuestion","input":{}}]}}"#;
    writeln!(fs::File::options().append(true).open(&path).unwrap(), "{ask}").unwrap();
    let claude = Claude {
        config: t.0.join("claude"),
        bin: None,
    };
    assert_eq!(claude.observe(&t.root()).unwrap().sessions[0].state, SessionState::Waiting);
}

#[test]
fn codex_rounds_tell_and_a_failed_start() {
    let t = Temp::new("codex");
    let r = t.root().display().to_string();
    let lines = [
        format!(r#"{{"timestamp":"2026-01-02T03:00:00Z","type":"session_meta","payload":{{"id":"c1","cwd":"{r}","git":{{"branch":"main"}}}}}}"#),
        r#"{"timestamp":"2026-01-02T03:00:01Z","type":"event_msg","payload":{"type":"task_started","turn_id":"u1"}}"#.into(),
        r#"{"timestamp":"2026-01-02T03:00:02Z","type":"event_msg","payload":{"type":"user_message","message":"Fix the parser"}}"#.into(),
        r#"{"timestamp":"2026-01-02T03:00:03Z","type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","call_id":"a","input":"*** Begin Patch\n*** Update File: src/parse.rs\n*** End Patch"}}"#.into(),
        r#"{"timestamp":"2026-01-02T03:00:04Z","type":"response_item","payload":{"type":"function_call","name":"exec_command","call_id":"b","arguments":"{}"}}"#.into(),
        r#"{"timestamp":"2026-01-02T03:00:09Z","type":"event_msg","payload":{"type":"task_complete","turn_id":"u1"}}"#.into(),
    ];
    t.file("codex/sessions/2026/01/02/rollout-x-c1.jsonl", &(lines.join("\n") + "\n"));
    let codex = Codex {
        home: t.0.join("codex"),
        bin: Some(t.tool("codex", "")),
    };
    let seen = codex.observe(&t.root()).unwrap();
    let round = &seen.rounds[0];
    assert_eq!(
        (round.id.as_str(), round.commands, round.ended - round.started),
        ("codex:c1:u1", 1, 8)
    );
    assert_eq!(round.files, ["src/parse.rs"]);
    codex.tell(&t.root(), &seen.sessions[0], "go on").unwrap();
    assert!(t.args("codex").contains("[exec][resume][c1][--][go on]"));

    let broken = Codex {
        home: t.0.join("codex"),
        bin: Some(t.tool("broken", "echo 'not signed in' >&2; exit 1")),
    };
    let e = broken.start(&t.root(), "T-1", "brief").unwrap_err();
    assert_eq!(e.to_string(), "It stopped right away: not signed in.");
}

#[test]
fn codex_reads_compressed_sessions() {
    let t = Temp::new("codex-zst");
    let r = t.root().display().to_string();
    let rollout = |id: &str, cwd: &str, year: &str| {
        format!(
            r#"{{"timestamp":"{year}-01-02T03:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"{cwd}"}}}}
{{"timestamp":"{year}-01-02T03:00:01Z","type":"event_msg","payload":{{"type":"task_started","turn_id":"u1"}}}}
{{"timestamp":"{year}-01-02T03:00:09Z","type":"event_msg","payload":{{"type":"task_complete","turn_id":"u1"}}}}
"#
        )
    };
    let put = |name: &str, bytes: &[u8]| {
        let p = t.file(&format!("codex/sessions/2026/{name}"), "");
        fs::write(p, bytes).unwrap();
    };
    let pack = |text: String| zstd::encode_all(text.as_bytes(), 3).unwrap();
    put("a.jsonl.zst", &pack(rollout("ours", &r, "2099")));
    put("b.jsonl.zst", &pack(rollout("elsewhere", "/somewhere/else", "2099")));
    // Compressed today, but quiet for years.
    put("c.jsonl.zst", &pack(rollout("old", &r, "2020")));
    // Codex is compressing this one right now.
    put("d.jsonl", rollout("both", &r, "2099").as_bytes());
    put("d.jsonl.zst", &pack(rollout("both", &r, "2099")));
    put("e.jsonl.zst", b"not zstd at all");
    let codex = Codex { home: t.0.join("codex"), bin: None };
    for _ in 0..2 {
        let seen = codex.observe(&t.root()).unwrap();
        let mut ids: Vec<&str> = seen.sessions.iter().map(|s| s.id.as_str()).collect();
        ids.sort();
        assert_eq!(ids, ["both", "ours"]);
        assert_eq!(seen.rounds.len(), 2);
        assert_eq!(seen.problems, ["Codex has 1 session that Be9 could not read."]);
    }
}

#[test]
fn t3_and_orca_through_their_tools() {
    let t = Temp::new("orch");
    let root = t.root().display().to_string();
    let now = be9_core::now();
    let t3 = T3 {
        bin: Some(t.tool(
            "t3",
            r#"case "$2" in
list) echo '[{"threadId":"th1","title":"Tidy the menu","status":"running","updatedAt":"2099-01-01T00:00:00Z","providerInstanceId":"codex"}]';;
show) echo '{"thread":{"branch":"menu","worktreePath":null},"messages":[]}';;
*) echo '{}';;
esac"#,
        )),
    };
    let ps = format!(
        r#"echo '{{"ok":true,"result":{{"worktrees":[{{"path":"{root}","branch":"refs/heads/main","agents":[{{"address":"term_9","agentType":"claude","state":"working","prompt":"Add search","updatedAt":{}}}]}}]}}}}'"#,
        now * 1000
    );
    let orca = Orca {
        bin: Some(t.tool("orca", &ps)),
    };
    let seen = t3.observe(&t.root()).unwrap();
    assert_eq!(
        (seen.sessions[0].id.as_str(), seen.sessions[0].state),
        ("th1", SessionState::Working)
    );
    t3.tell(&t.root(), &seen.sessions[0], "-x stop").unwrap();
    assert!(t.args("t3").contains("[thread][send][th1][-][--json]-x stop"));

    // Orca's agent and the transcript of the Claude Code inside it are one session.
    let slug = be9_adapters::claude::slug(&t.root());
    let line = format!(
        r#"{{"type":"user","uuid":"p","cwd":"{root}","timestamp":"2026-01-02T03:00:00Z","message":{{"content":"Add search"}}}}"#
    );
    t.file(&format!("claude/projects/{slug}/inner.jsonl"), &(line + "\n"));
    let claude = Claude {
        config: t.0.join("claude"),
        bin: None,
    };
    let all: Vec<Box<dyn Adapter>> = vec![Box::new(claude), Box::new(orca)];
    let seen = observe_with(&all, &t.root());
    assert_eq!(seen.sessions.len(), 1, "{:?}", seen.problems);
    let s = &seen.sessions[0];
    assert_eq!((s.id.as_str(), s.tool.as_str(), s.can_tell), ("inner", "Orca", true));
    assert!(s.hints.iter().all(|h| !h.starts_with('\u{1}')));
    all[1].tell(&t.root(), s, "--help").unwrap();
    assert!(
        t.args("orca")
            .contains("[terminal][send][--terminal=term_9][--text=--help][--enter][--json]")
    );

    let down = Orca {
        bin: Some(t.tool(
            "orca-down",
            r#"echo '{"ok":false,"error":{"message":"Orca is not running."}}'"#,
        )),
    };
    let seen = observe_with(&[Box::new(down) as Box<dyn Adapter>], &t.0);
    assert_eq!(seen.problems, ["Orca could not be read: Orca is not running."]);

    // The reason is found in an answer spread over lines too, when the tool also fails.
    let failed = Orca {
        bin: Some(t.tool(
            "orca-failed",
            r#"printf '{\n "ok": false,\n "error": {\n  "message": "The app is closed."\n }\n}\n'; exit 1"#,
        )),
    };
    let seen = observe_with(&[Box::new(failed) as Box<dyn Adapter>], &t.0);
    assert_eq!(seen.problems, ["Orca could not be read: The app is closed."]);
}

#[test]
fn perform_logs_and_refuses_politely() {
    let t = Temp::new("perform");
    let store = Store { root: t.root() };
    let snap: Snapshot = sample::snapshot(be9_core::now());
    let none: Vec<Box<dyn Adapter>> = vec![Box::new(Codex {
        home: t.0.join("none"),
        bin: None,
    })];
    let said = perform_with(&none, &store, &snap, &[Act::Log { event: Event::Accept }], None).unwrap();
    assert_eq!(said, "Saved.");
    let log = store.log().unwrap();
    assert_eq!((log[0].by.as_str(), &log[0].event), ("you", &Event::Accept));
    let start = [Act::Start {
        task: snap.tasks[0].task.id.clone(),
    }];
    let e = perform_with(&none, &store, &snap, &start, None).unwrap_err();
    assert_eq!(e.to_string(), "No agent tool is installed here.");
    let tell = [Act::Tell {
        session: "s2".into(),
        text: "hi".into(),
    }];
    assert_eq!(
        perform_with(&none, &store, &snap, &tell, None).unwrap_err().to_string(),
        "Codex is not available here."
    );

    let some: Vec<Box<dyn Adapter>> = vec![Box::new(Codex {
        home: t.0.join("none"),
        bin: Some(t.tool("codex", "")),
    })];
    let said = perform_with(&some, &store, &snap, &start, Some("codex")).unwrap();
    assert!(said.starts_with("Started Codex on "));
    assert!(matches!(
        store.log().unwrap()[1].event,
        Event::Status {
            status: Status::Doing,
            ..
        }
    ));
}

#[test]
fn imports_cards_with_gates() {
    let plan = import_markdown(
        "# Garden\n\n| Gate | Means | Needs |\n|---|---|---|\n| **G1 Sprout** | Seeds come up | T-002 |\n| **G2 Bloom** (goal) | Flowers | G1, T-003 to T-004 |\n\n\
         ### E1 Soil (NOTE-1)\n\n**T-001 Buy soil.** P0, ops, S.\n- Done when:\n  - the bag is home;\n  - it is dry.\n\n\
         **T-002 (new) Sow seeds.** P0, M.\n- Goal: seeds in the bed.\n- Needs: T-001, T-002, T-099.\n- Touches: `beds/a/**`.\n\n\
         **T-003 Water.** P1, L.\n- Needs: T-004.\n\n**T-004 Weed.** P1, S.\n- Needs: T-003.\n\n**T-005** Paint the shed. P2, unchanged.\n",
    )
    .unwrap();
    let t = |id: &str| plan.tasks.iter().find(|t| t.id == id).unwrap();
    assert_eq!(
        plan.phases.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["Sprout", "Bloom"]
    );
    assert_eq!(
        (t("T-001").owner, t("T-001").size, t("T-001").phase.as_str()),
        (Owner::Person, Size::S, "G1")
    );
    assert_eq!(t("T-001").done_when, ["the bag is home", "it is dry."]);
    assert_eq!(
        (t("T-002").needs.clone(), t("T-002").touches.clone()),
        (vec!["T-001".to_string()], vec!["beds/a".to_string()])
    );
    assert_eq!((t("T-003").needs.len(), t("T-004").needs.len()), (1, 0));
    assert_eq!(
        (t("T-005").phase.as_str(), t("T-005").weight, t("T-002").weight),
        ("G2", Weight::Support, Weight::Core)
    );
    assert_eq!(t("T-005").title, "Paint the shed");
    assert_eq!(plan.modules[0].name, "Soil");
}

#[test]
fn imports_tables_and_plain_lists() {
    let plan =
        import_markdown("## E1 Kitchen\n\n| Id | Task | Phase |\n|---|---|---|\n| T-1 | Sink | P2 |\n| T-2 | Tap | P1 |\n")
            .unwrap();
    assert_eq!(plan.phases.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["P1", "P2"]);
    assert_eq!((plan.tasks[0].phase.as_str(), plan.tasks[0].module.as_str()), ("P2", "E1"));

    let plan = import_markdown("# Move\n\n## Pack\n- [x] Boxes\n- [ ] Tape\n## Go\n- [ ] Drive\n").unwrap();
    let got: Vec<_> = plan
        .tasks
        .iter()
        .map(|t| (t.id.as_str(), t.phase.as_str(), t.status))
        .collect();
    assert_eq!(
        got,
        [
            ("T-1", "P1", Status::Done),
            ("T-2", "P1", Status::Todo),
            ("T-3", "P2", Status::Todo)
        ]
    );
    assert!(import_markdown("just words").is_err());
}
