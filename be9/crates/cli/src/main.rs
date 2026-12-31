use anyhow::{Context, Result, bail};
use be9_core::{judge::Judged, *};
use std::{
    collections::VecDeque,
    env, fs,
    io::{IsTerminal, Read},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

/// Like the standard one, but quiet when the reader has gone (`be9 rounds | head`).
macro_rules! println {
    ($($t:tt)*) => {{
        use std::io::Write;
        if writeln!(std::io::stdout(), $($t)*).is_err() {
            std::process::exit(0);
        }
    }};
}

const HELP: &str = "\
Be9 keeps your project on the course you set, whichever agents do the work.

Look
  be9                       open the terminal view
  be9 app                   open the desktop app
  be9 status [--json]       where the project stands, in a few lines
  be9 rounds                how each recent round was judged, and why
  be9 brief TASK            what an agent is told when it starts TASK
  Add --sample to be9, app, status or rounds to see a made-up project.

Set up
  be9 init [--from PLAN.md] [--name NAME] [--intent \"one sentence\"]
  be9 format                how to write a plan by hand
  be9 doctor                which agent tools Be9 can see here

Yours alone (these need a terminal, so an agent cannot press them)
  be9 answer DECISION a     choose option a, b, c or d
  be9 ship                  ship the open phase and open the next
  be9 allow TASK N          give TASK N more rounds
  be9 accept                you saw the drift; judge from here on
  be9 start TASK [--with claude|codex|t3|orca]
  be9 tell SESSION \"text\"

For you and your agents
  be9 done TASK             runs the task's checks first, if it has any
  be9 doing|review|todo|drop TASK
  be9 check TASK            run the task's checks and record the result
  be9 gap TASK \"text\"       a known gap: accepted, for later
  be9 blocker TASK \"text\"   the phase cannot ship with this
  be9 ask \"question\" --option A --option B [--why TEXT] [--holds TASK]
  be9 link SESSION TASK
  be9 judge                 exit code 0 on course, 2 drifting, 3 stalled
  be9 hook                  for an agent's prompt hook: says how to get back, only when off course
";

const FORMAT: &str = r#"# Any .toml file in .be9/ is part of the plan. project.toml holds the first block.

[project]
name = "Lantern"
intent = "One or two sentences. Everything is judged against this."
phase = "P1"                  # the open phase

[limits]                      # optional; these are the defaults
rounds_small = 3              # rounds a task may take before Be9 says "enough"
rounds_medium = 5
rounds_large = 8
window = 12                   # recent rounds the course is judged on
drift_share = 0.4             # drifting when more than this share was not on course
quiet_hours = 48              # stalled after this long without a round

[[phase]]
id = "P1"
name = "Shared trips"
promise = "Two people edit one trip and both see the same plan."

[[module]]
id = "sync"
name = "Sync"
job = "Merges edits from two phones without losing either."
needs = ["store"]             # modules it builds on
paths = ["crates/sync"]       # where its files live; this is how Be9 sees a round stray

[[task]]
id = "L-12"
title = "Merge two edits"
phase = "P1"
module = "sync"
size = "M"                    # S, M or L
weight = "core"               # core, support or polish; a phase ships when its core is done
owner = "agent"               # or "person"
needs = ["L-11"]
goal = "Two phones that edited apart end up with the same trip."
done_when = ["A replay gives the same trip every time"]
checks = ["cargo test -p sync"]   # commands that prove it; run by `be9 done` and `be9 check`

[[decision]]
id = "D-1"
question = "When two people move the same stop, whose change wins?"
why = "Merging cannot finish until this rule is fixed."
recommended = 0
holds = ["L-12"]
[[decision.option]]
title = "The latest change wins"
then = "Simple and quick. The other person sees that their change was replaced."
"#;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::FAILURE
        }
    }
}

struct Args(VecDeque<String>);

impl Args {
    fn flag(&mut self, name: &str) -> bool {
        let n = self.0.len();
        self.0.retain(|a| a != name);
        self.0.len() < n
    }
    fn values(&mut self, name: &str) -> Result<Vec<String>> {
        let mut out = vec![];
        while let Some(i) = self.0.iter().position(|a| a == name) {
            self.0.remove(i);
            out.push(self.0.remove(i).with_context(|| format!("{name} needs a value."))?);
        }
        Ok(out)
    }
    fn value(&mut self, name: &str) -> Result<Option<String>> {
        Ok(self.values(name)?.pop())
    }
    fn next(&mut self, what: &str) -> Result<String> {
        self.0.pop_front().with_context(|| format!("Which {what}? See `be9 help`."))
    }
    fn end(&self) -> Result<()> {
        match self.0.front() {
            Some(a) => bail!("Be9 did not understand \"{a}\". See `be9 help`."),
            None => Ok(()),
        }
    }
}

/// Agents run commands without a terminal. What only the person may do asks for one.
fn person_only() -> Result<()> {
    if !std::io::stdin().is_terminal() || env::var_os("CLAUDECODE").is_some() {
        bail!("Only the person can do this. Run it yourself in a terminal.");
    }
    Ok(())
}

fn who() -> &'static str {
    if env::var_os("CLAUDECODE").is_some() {
        "Claude Code"
    } else if std::io::stdin().is_terminal() {
        "you"
    } else {
        "an agent"
    }
}

fn run() -> Result<ExitCode> {
    let mut args = Args(env::args().skip(1).collect());
    let ok = Ok(ExitCode::SUCCESS);
    if args.flag("--help") || args.flag("-h") {
        print!("{HELP}");
        return ok;
    }
    let sample = args.flag("--sample");
    let still = args.flag("--still");
    let command = args.0.pop_front().unwrap_or_else(|| if std::io::stdout().is_terminal() { "tui" } else { "status" }.into());
    let here = env::current_dir()?;
    // Reading the project also saves the rounds that ended since the last look.
    let look = |store: &Store| -> Result<Snapshot> {
        let mut seen = be9_adapters::observe(&store.root);
        if let Err(e) = store.record(&seen) {
            seen.problems.push(format!("New rounds could not be saved: {e:#}"));
        }
        store.snapshot(&seen)
    };
    let load = || -> Result<Snapshot> { if sample { Ok(sample::snapshot(now())) } else { look(&Store::find(&here)?) } };
    let store = || Store::find(&here);
    let task = |args: &mut Args| -> Result<(Store, Task)> {
        let id = args.next("task")?;
        let store = store()?;
        let task = store.plan()?.tasks.into_iter().find(|t| t.id.eq_ignore_ascii_case(&id)).with_context(|| format!("There is no task {id}."))?;
        Ok((store, task))
    };

    match command.as_str() {
        "help" => print!("{HELP}"),
        "format" => print!("{FORMAT}"),
        "version" | "--version" | "-V" => println!("be9 {}", env!("CARGO_PKG_VERSION")),
        "tui" => {
            args.end()?;
            be9_tui::run(if sample { None } else { Some(store()?) }, be9_tui::Options { sample, still })?;
        }
        "app" => {
            args.end()?;
            open_app(&here, sample, still)?;
        }
        "status" => {
            let json = args.flag("--json");
            args.end()?;
            let s = load()?;
            if json { println!("{}", serde_json::to_string_pretty(&s)?) } else { status(&s) }
        }
        "rounds" => {
            args.end()?;
            rounds(&load()?);
        }
        "brief" => {
            let (store, t) = task(&mut args)?;
            args.end()?;
            print!("{}", store.snapshot(&Observation::default())?.brief(&t.id).unwrap_or_default());
        }
        "judge" => {
            args.end()?;
            let s = load()?;
            println!("{}", s.course.verdict);
            if let Some(r) = s.course.main_reason.as_ref().filter(|_| s.course.heading == Heading::Drifting) {
                println!("Mostly: {r}");
            }
            return Ok(ExitCode::from(match s.course.heading {
                Heading::Drifting => 2,
                Heading::Stalled => 3,
                _ => 0,
            }));
        }
        "hook" => {
            // An agent sends its hook input here. Be9 needs none of it, but the pipe has to be read.
            if !std::io::stdin().is_terminal() {
                std::io::stdin().read_to_string(&mut String::new())?;
            }
            // A hook must never stand in the agent's way, so without a readable project it stays quiet.
            if let Ok(s) = load() {
                print!("{}", hook(&s));
            }
        }
        "init" => init(&here, args.value("--from")?, args.value("--name")?, args.value("--intent")?).and_then(|()| args.end())?,
        "doctor" => {
            args.end()?;
            for a in be9_adapters::adapters() {
                let state = match (a.present(), a.installed()) {
                    (_, true) => "ready",
                    (true, false) => "can be watched, but its command was not found",
                    _ => "not here",
                };
                println!("{:<12} {state}", a.name());
            }
            // Reads only, so it also works in a folder Be9 has not been set up in.
            let root = store().map(|s| s.root).unwrap_or(here.clone());
            let seen = be9_adapters::observe(&root);
            println!("\n{} sessions and {} rounds in {}", seen.sessions.len(), seen.rounds.len(), root.display());
            let mut tools: Vec<&str> = seen.sessions.iter().map(|s| s.tool.as_str()).collect();
            tools.sort();
            tools.dedup();
            for t in tools {
                let sessions = seen.sessions.iter().filter(|s| s.tool == t).count();
                let files: usize = seen.rounds.iter().filter(|r| r.tool == t).map(|r| r.files.len()).sum();
                println!("{t:<12} {sessions} sessions, {} rounds, {files} file changes", seen.rounds.iter().filter(|r| r.tool == t).count());
            }
            for p in seen.problems {
                println!("{p}");
            }
        }
        "todo" | "doing" | "review" | "drop" => {
            let (store, t) = task(&mut args)?;
            args.end()?;
            let status = match command.as_str() {
                "todo" => Status::Todo,
                "doing" => Status::Doing,
                "review" => Status::Review,
                _ => Status::Dropped,
            };
            store.append(who(), Event::Status { task: t.id.clone(), status })?;
            println!("{} saved.", t.id);
        }
        "check" | "done" => {
            let (store, t) = task(&mut args)?;
            args.end()?;
            if t.checks.is_empty() && command == "check" {
                bail!("{} has no checks. Add them to the plan as checks = [\"command\"].", t.id);
            }
            if !t.checks.is_empty() {
                let passed = run_checks(&store, &t)?;
                if passed < t.checks.len() {
                    bail!("{} is not done: {passed} of {} checks passed.", t.id, t.checks.len());
                }
            }
            if command == "done" {
                store.append(who(), Event::Status { task: t.id.clone(), status: Status::Done })?;
                let s = store.snapshot(&Observation::default())?;
                println!("{} is done.", t.title);
                match s.open() {
                    Some(p) if p.core_total == p.core_done && p.core_total > 0 => println!("Every core task of {} is done. Stop here: it is ready to ship.", p.phase.name),
                    Some(p) => println!("{} core to ship {}.", p.core_total - p.core_done, p.phase.name),
                    None => {}
                }
            }
        }
        "gap" | "blocker" => {
            let (store, t) = task(&mut args)?;
            let text = args.next("text")?;
            args.end()?;
            let level = if command == "gap" { FindingLevel::Gap } else { FindingLevel::Blocks };
            store.append(who(), Event::Finding { task: t.id, text, level })?;
            println!("Saved.");
        }
        "ask" => {
            let options = args.values("--option")?;
            let holds = args.values("--holds")?;
            let why = args.value("--why")?.unwrap_or_default();
            let question = args.next("question")?;
            args.end()?;
            let store = store()?;
            let plan = store.plan()?;
            let used = plan.decisions.len() + store.log()?.iter().filter(|e| matches!(e.event, Event::Ask { .. })).count();
            let mut n = used + 1;
            while plan.decisions.iter().any(|d| d.id == format!("D-{n}")) {
                n += 1;
            }
            let decision = Decision {
                id: format!("D-{n}"),
                question,
                why,
                options: options.into_iter().map(|title| plan::Choice { title, then: String::new() }).collect(),
                recommended: 0,
                holds: holds.iter().map(|h| plan.tasks.iter().find(|t| t.id.eq_ignore_ascii_case(h)).map_or(h.clone(), |t| t.id.clone())).collect(),
            };
            plan::validate_decision(&decision, |id| plan.tasks.iter().any(|t| t.id == id))?;
            println!("{} is waiting for the person.", decision.id);
            store.append(who(), Event::Ask { decision })?;
        }
        "answer" => {
            person_only()?;
            let id = args.next("decision")?;
            let pick = args.next("option")?;
            args.end()?;
            let store = store()?;
            let s = store.snapshot(&Observation::default())?;
            let d = s.decisions.iter().find(|d| d.decision.id.eq_ignore_ascii_case(&id)).with_context(|| format!("There is no decision {id}."))?;
            let letter = pick.to_ascii_lowercase();
            let choice = match letter.as_bytes() {
                [c @ b'a'..=b'd'] => Some((c - b'a') as usize).filter(|i| *i < d.decision.options.len()),
                _ => None,
            };
            if choice.is_none() && !d.decision.options.is_empty() {
                bail!("Choose one letter: {}", d.decision.options.iter().zip('a'..).map(|(o, c)| format!("{c} {}", o.title)).collect::<Vec<_>>().join(", "));
            }
            let note = if choice.is_none() { pick } else { String::new() };
            store.append("you", Event::Answer { decision: d.decision.id.clone(), choice, note })?;
            println!("Answered. It unlocks {}.", if d.unlocks_all == 1 { "1 task".into() } else { format!("{} tasks", d.unlocks_all) });
        }
        "ship" => {
            person_only()?;
            args.end()?;
            let store = store()?;
            let s = store.snapshot(&Observation::default())?;
            let p = s.open().context("The plan has no phases yet.")?;
            if s.course.heading != Heading::ReadyToShip {
                bail!("{} is not ready: {} core to ship.", p.phase.name, p.core_total - p.core_done);
            }
            store.append("you", Event::Ship { phase: p.phase.id.clone() })?;
            println!("Shipped {} with {} known gaps.", p.phase.name, p.gaps);
        }
        "allow" => {
            person_only()?;
            let (store, t) = task(&mut args)?;
            let rounds = args.next("number of rounds")?.parse().context("How many rounds? Give a number.")?;
            args.end()?;
            store.append("you", Event::Allow { task: t.id, rounds })?;
            println!("Saved.");
        }
        "accept" => {
            person_only()?;
            args.end()?;
            store()?.append("you", Event::Accept)?;
            println!("The course is judged from here on.");
        }
        "link" => {
            let session = args.next("session")?;
            let (store, t) = task(&mut args)?;
            args.end()?;
            store.append(who(), Event::Link { session, task: t.id })?;
            println!("Saved.");
        }
        "start" => {
            person_only()?;
            let tool = args.value("--with")?;
            let (store, t) = task(&mut args)?;
            args.end()?;
            println!("{}", be9_adapters::perform(&store, &look(&store)?, &[Act::Start { task: t.id }], tool.as_deref())?);
        }
        "tell" => {
            person_only()?;
            let session = args.next("session")?;
            let text = args.next("text")?;
            args.end()?;
            let store = store()?;
            let s = look(&store)?;
            // A task id or the start of a session id is enough.
            let hits: Vec<&Session> = s.sessions.iter().filter(|x| x.id.starts_with(&session) || x.task.as_deref().is_some_and(|t| t.eq_ignore_ascii_case(&session))).collect();
            let id = match hits.as_slice() {
                [] => bail!("No session matches {session}. `be9 status` lists them."),
                [one] => one.id.clone(),
                many => bail!("{} sessions match {session}. Give more of the id.", many.len()),
            };
            println!("{}", be9_adapters::perform(&store, &s, &[Act::Tell { session: id, text }], None)?);
        }
        other => bail!("Be9 has no command \"{other}\". See `be9 help`."),
    }
    ok
}

fn run_checks(store: &Store, t: &Task) -> Result<usize> {
    let mut passed = 0;
    for c in &t.checks {
        // The same trust as a Makefile: the project's own commands, run when someone asks.
        let (shell, flag) = if cfg!(windows) { ("cmd", "/C") } else { ("sh", "-c") };
        let good = Command::new(shell).args([flag, c]).current_dir(&store.root).status()?.success();
        println!("{} {c}", if good { "passed" } else { "failed" });
        passed += good as usize;
    }
    store.append(who(), Event::Check { task: t.id.clone(), passed: passed as u32, total: t.checks.len() as u32 })?;
    Ok(passed)
}

fn init(here: &Path, from: Option<String>, name: Option<String>, intent: Option<String>) -> Result<()> {
    let dir = here.join(".be9");
    if dir.join("project.toml").exists() {
        bail!("There is already a Be9 project here.");
    }
    let mut plan = match &from {
        Some(f) => be9_adapters::import_markdown(&fs::read_to_string(f).with_context(|| format!("{f} could not be read"))?)?,
        None => Plan::default(),
    };
    if let Some(n) = name {
        plan.project.name = n;
    }
    if plan.project.name.is_empty() {
        plan.project.name = here.canonicalize()?.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    }
    if let Some(i) = intent {
        plan.project.intent = i;
    }
    if plan.project.phase.is_empty() {
        // Open on the first phase that still has work.
        plan.project.phase = plan
            .phases
            .iter()
            .find(|p| plan.tasks.iter().any(|t| t.phase == p.id && t.status != Status::Done))
            .or(plan.phases.first())
            .map(|p| p.id.clone())
            .unwrap_or_default();
    }
    plan.validate()?;
    fs::create_dir_all(&dir)?;
    let mut text = String::from("# The plan is yours to edit. `be9 format` explains every field.\n\n");
    text += &toml::to_string(&plan)?;
    fs::write(dir.join("project.toml"), text)?;
    // What agents did before today was not done against this plan.
    Store { root: here.into() }.append("you", Event::Accept)?;
    println!("Be9 is set up in {}.", dir.display());
    if plan.tasks.is_empty() {
        println!("Next: open `be9`, press t and say what you want built. Or write the plan yourself: `be9 format`.");
    } else {
        println!("Read {} tasks in {} phases and {} modules. Run `be9` to look.", plan.tasks.len(), plan.phases.len(), plan.modules.len());
    }
    if plan.project.intent.is_empty() {
        println!("Add one sentence of intent to .be9/project.toml. Agents are told it with every task.");
    }
    Ok(())
}

fn open_app(here: &Path, sample: bool, still: bool) -> Result<()> {
    let file = if cfg!(windows) { "be9-desktop.exe" } else { "be9-desktop" };
    let beside = env::current_exe().ok().and_then(|p| p.canonicalize().ok()).map(|p| p.with_file_name(file)).filter(|p| p.exists());
    let mut c = Command::new(beside.unwrap_or(PathBuf::from(file)));
    c.arg(here);
    if sample {
        c.arg("--sample");
    }
    if still {
        c.arg("--still");
    }
    c.spawn().context("The desktop app is not installed. Build it with `cargo install --path crates/desktop`.")?;
    Ok(())
}

/// What an agent hears before its next round. Nothing at all while the course is good.
fn hook(s: &Snapshot) -> String {
    let phase = s.open().map(|p| p.phase.name.clone()).unwrap_or_default();
    match s.course.heading {
        Heading::Drifting => {
            let mut t = format!("Be9: {}", s.course.verdict);
            if let Some(r) = &s.course.main_reason {
                t += &format!(" Mostly: {r}");
            }
            if let Some(n) = s.critical.first().and_then(|t| s.task(t)) {
                t += &format!(" What {phase} needs next is {} ({}).", n.task.title, n.task.id);
            }
            t + " If this request leads away from that, say so before you start.\n"
        }
        Heading::ReadyToShip => format!("Be9: {} Do not add to it unless you are asked. Record what is left with `be9 gap`.\n", s.course.verdict),
        _ => String::new(),
    }
}

fn dots(n: usize, total: usize) -> String {
    if total > 40 { format!("{n} of {total}") } else { "●".repeat(n) + &"○".repeat(total - n) }
}

fn status(s: &Snapshot) {
    println!("{}  {}", s.project.name, s.project.intent);
    println!("{}  {}", wake(s), s.course.verdict);
    if let Some(p) = s.open() {
        println!("\n{}  {}  {} core to ship", p.phase.name, dots(p.core_done, p.core_total), p.core_total - p.core_done);
        if !p.phase.promise.is_empty() {
            println!("{}", p.phase.promise);
        }
    }
    if s.attention.is_empty() {
        println!("\nNothing needs you.");
    } else {
        println!("\n{} need you", s.attention.len());
        for a in s.attention.iter().take(3) {
            let unlocks = if a.unlocks.is_empty() { String::new() } else { format!("  unlocks {}", a.unlocks.len()) };
            println!("  {:<9} {}{unlocks}", a.kind.label(), a.title);
            if let Some(d) = a.decision.as_deref().and_then(|d| s.decision(d)) {
                for (o, c) in d.decision.options.iter().zip('a'..) {
                    println!("            {c} {}", o.title);
                }
                println!("            be9 answer {} a", d.decision.id);
            }
        }
        if s.attention.len() > 3 {
            println!("  and {} more in `be9`", s.attention.len() - 3);
        }
    }
    let live: Vec<_> = s.sessions.iter().filter(|x| x.state != SessionState::Idle).collect();
    if !live.is_empty() {
        println!();
        for x in live {
            let what = x.task.as_deref().and_then(|t| s.task(t)).map_or(x.title.as_str(), |t| &t.task.title);
            let state = if x.state == SessionState::Working { "working" } else { "waiting" };
            println!("  {:<12} {what}  {state}  {}", x.tool, x.id.chars().take(8).collect::<String>());
        }
    }
    for p in &s.problems {
        println!("\n{p}");
    }
}

fn mark(j: &Judged) -> char {
    match j.call {
        Call::OnCourse => '●',
        Call::Side => '•',
        Call::Off => '○',
    }
}

fn wake(s: &Snapshot) -> String {
    s.rounds[s.rounds.len().saturating_sub(12)..].iter().map(mark).collect()
}

fn rounds(s: &Snapshot) {
    println!("{}\n", s.course.verdict);
    for j in s.rounds[s.rounds.len().saturating_sub(20)..].iter() {
        let task = j.round.task.as_deref().and_then(|t| s.task(t)).map_or("no task", |t| &t.task.title);
        let ago = match duration(s.at - j.round.ended).as_str() {
            "now" => "now".to_string(),
            d => format!("{d} ago"),
        };
        println!("{} {:<10} {ago:<13} {task}\n  {:<10} {:<13} {}", mark(j), j.call.label(), "", j.round.tool, j.reason);
    }
}
