//! Reads a plan written in markdown: task cards, task tables, or a plain checklist.

use anyhow::{Result, bail};
use be9_core::{Module, Owner, Phase, Plan, Size, Status, Task, Weight};
use std::collections::{HashMap, HashSet};

/// A task id at the start of `s`: letters, a dash, digits, maybe one more letter. "T-12", "API-3a".
fn id_at(s: &str) -> Option<&str> {
    let letters = s.find(|c: char| !c.is_ascii_uppercase()).unwrap_or(s.len());
    let rest = s[letters..].strip_prefix('-')?;
    let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    if letters == 0 || digits == 0 {
        return None;
    }
    let mut end = letters + 1 + digits;
    if s[end..].starts_with(|c: char| c.is_ascii_lowercase()) && !s[end + 1..].starts_with(|c: char| c.is_ascii_alphanumeric()) {
        end += 1;
    }
    (!s[end..].starts_with(|c: char| c.is_ascii_alphanumeric())).then(|| &s[..end])
}

/// Every task id in a sentence, with "T-1 to T-4" spelled out.
fn ids(s: &str) -> Vec<String> {
    let mut found: Vec<(usize, &str)> = vec![];
    let mut before = ' ';
    for (i, c) in s.char_indices() {
        if !before.is_ascii_alphanumeric()
            && before != '-'
            && let Some(id) = id_at(&s[i..])
        {
            found.push((i, id));
        }
        before = c;
    }
    let mut out: Vec<String> = vec![];
    for (n, (at, id)) in found.iter().enumerate() {
        if let Some((prev_at, prev)) = n.checked_sub(1).map(|p| found[p])
            && matches!(s[prev_at + prev.len()..*at].trim(), "to" | "–")
            && let (Some((a_name, a)), Some((b_name, b))) = (prev.split_once('-'), id.split_once('-'))
            && a_name == b_name
            && let (Ok(from), Ok(to)) = (a.parse::<u32>(), b.parse::<u32>())
        {
            out.extend(
                (from + 1..to)
                    .take(500)
                    .map(|k| format!("{a_name}-{k:0width$}", width = a.len())),
            );
        }
        out.push(id.to_string());
    }
    out
}

fn clean(s: &str) -> String {
    s.replace("**", "").replace('`', "").trim().to_string()
}

/// "E1 Name (note)" as a module.
fn epic(heading: &str) -> Option<Module> {
    let (id, rest) = heading.split_once(' ')?;
    let number = id.strip_prefix('E')?;
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let name = clean(rest.split(" (").next().unwrap_or(rest).trim_end_matches(", build-ahead"));
    Some(Module {
        id: id.into(),
        name,
        job: String::new(),
        needs: vec![],
        paths: vec![],
    })
}

fn paths(touches: &str) -> Vec<String> {
    let quoted: Vec<&str> = touches.split('`').skip(1).step_by(2).collect();
    let parts = if quoted.is_empty() {
        touches.split(',').collect()
    } else {
        quoted
    };
    parts
        .into_iter()
        .map(|p| {
            p.trim()
                .trim_end_matches('.')
                .trim_end_matches('*')
                .trim_end_matches('/')
                .to_string()
        })
        .filter(|p| !p.is_empty() && !p.contains(' ') && (p.contains('/') || p.contains('.')))
        .collect()
}

fn status(s: &str) -> Status {
    match s.trim().trim_end_matches('.').to_lowercase().as_str() {
        "done" => Status::Done,
        "doing" | "in progress" => Status::Doing,
        "review" | "in review" => Status::Review,
        "dropped" | "cancelled" => Status::Dropped,
        _ => Status::Todo,
    }
}

#[derive(Default)]
struct Reader {
    plan: Plan,
    /// Gate rows: phase and the tasks it names.
    gates: Vec<(Phase, Vec<String>)>,
}

impl Reader {
    fn module(&mut self, m: Module) -> String {
        let id = m.id.clone();
        if !self.plan.modules.iter().any(|x| x.id == id) {
            self.plan.modules.push(m);
        }
        id
    }

    fn task(&mut self, t: Task) {
        if !self.plan.tasks.iter().any(|x| x.id == t.id) {
            self.plan.tasks.push(t);
        }
    }

    fn phase_named(&mut self, name: &str) -> String {
        if let Some(p) = self.plan.phases.iter().find(|p| p.name == name) {
            return p.id.clone();
        }
        let id = format!("P{}", self.plan.phases.len() + 1);
        self.plan.phases.push(Phase {
            id: id.clone(),
            name: name.into(),
            promise: String::new(),
        });
        id
    }

    /// Cards like `**T-1 Title.** P0, gov, M.` and tables with Id and Task columns.
    fn cards(&mut self, text: &str) {
        let mut module = String::new();
        let mut card: Option<Task> = None;
        // Which list the indented lines belong to.
        let mut done_when = false;
        let mut columns: Vec<String> = vec![];
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') {
                card.take().into_iter().for_each(|t| self.task(t));
                let name = trimmed.trim_start_matches('#').trim();
                module = epic(name).map(|m| self.module(m)).unwrap_or_default();
                continue;
            }
            if trimmed.starts_with('|') {
                card.take().into_iter().for_each(|t| self.task(t));
                let cells: Vec<&str> = trimmed.trim_matches('|').split('|').map(str::trim).collect();
                let lower: Vec<String> = cells.iter().map(|c| clean(c).to_lowercase()).collect();
                if lower.iter().any(|c| c == "gate") || (lower.iter().any(|c| c == "id") && lower.iter().any(|c| c == "task")) {
                    columns = lower;
                } else {
                    self.row(&columns, &cells, &module);
                }
                continue;
            }
            columns.clear();
            if let Some((head, meta)) = trimmed.strip_prefix("**").and_then(|r| r.split_once("**")) {
                card.take().into_iter().for_each(|t| self.task(t));
                let Some(id) = id_at(head) else { continue };
                let mut rest = head[id.len()..].trim();
                let mut meta = meta;
                // "**T-1** Title. P2." keeps its title outside the bold part.
                if rest.is_empty()
                    && head.trim() == id
                    && let Some((t, m)) = meta.trim_start().split_once(". ").or(Some((meta.trim(), "")))
                    && t.starts_with(char::is_uppercase)
                {
                    (rest, meta) = (t, m);
                }
                // "**T-1 to T-4** are elsewhere" is a note, not a card.
                if rest.is_empty() || rest.starts_with("to ") {
                    continue;
                }
                let title = clean(rest.trim_start_matches("(new)").trim().trim_end_matches('.'));
                let mut t = Task {
                    id: id.into(),
                    title,
                    module: module.clone(),
                    ..Default::default()
                };
                for part in meta.split([',', '.']).map(str::trim) {
                    match part {
                        "S" => t.size = Size::S,
                        "M" => t.size = Size::M,
                        "L" => t.size = Size::L,
                        p if p.split([' ', '+', '/']).any(|w| w == "gov" || w == "ops") => t.owner = Owner::Person,
                        p => {
                            if status(p) != Status::Todo {
                                t.status = status(p);
                            }
                        }
                    }
                }
                card = Some(t);
                done_when = false;
                continue;
            }
            let Some(t) = card.as_mut() else { continue };
            if let Some(item) = line.strip_prefix("- ") {
                done_when = false;
                let (label, value) = item.split_once(':').unwrap_or((item, ""));
                let value = value.trim();
                match label.trim() {
                    "Goal" => t.goal = clean(value),
                    "Needs" => t.needs = ids(value),
                    "Touches" => t.touches = paths(value),
                    "Status" => t.status = status(value),
                    l if l.starts_with("Done when") => {
                        done_when = true;
                        let inline = clean(l.trim_start_matches("Done when").trim());
                        let inline = if value.is_empty() { inline } else { clean(value) };
                        if !inline.is_empty() && !inline.starts_with("every ") {
                            t.done_when.push(inline);
                        }
                    }
                    _ => {}
                }
            } else if done_when && let Some(item) = trimmed.strip_prefix("- ") {
                t.done_when.push(clean(item.trim_end_matches([';', ','])));
            }
        }
        card.take().into_iter().for_each(|t| self.task(t));
    }

    fn row(&mut self, columns: &[String], cells: &[&str], module: &str) {
        let col = |name: &str| {
            columns
                .iter()
                .position(|c| c == name)
                .and_then(|i| cells.get(i))
                .map(|c| c.trim())
                .unwrap_or("")
        };
        if columns.iter().any(|c| c == "gate") {
            let gate = clean(col("gate"));
            let (id, name) = gate.split_once(' ').unwrap_or((&gate, ""));
            // Rows that are not numbered gates, such as side work, do not open a phase.
            if id.len() > 1 && id.starts_with('G') && id[1..].chars().all(|c| c.is_ascii_digit()) {
                let name = name.split(" (").next().unwrap_or_default();
                let phase = Phase {
                    id: id.into(),
                    name: if name.is_empty() { id.into() } else { name.into() },
                    promise: clean(col("means")),
                };
                self.gates.push((phase, ids(col("needs"))));
            }
            return;
        }
        let Some(id) = id_at(col("id").trim_start_matches("**")) else {
            return;
        };
        let title = clean(col("task"));
        let title = title.trim_start_matches("(new)").trim().to_string();
        let owner = col("owner").to_lowercase();
        let phase = clean(col("phase"));
        let t = Task {
            id: id.into(),
            title,
            module: module.into(),
            // Held here until the phases are sorted.
            phase,
            owner: if owner.contains("gov") || owner.contains("ops") {
                Owner::Person
            } else {
                Owner::Agent
            },
            status: status(col("status")),
            needs: ids(col("needs")),
            ..Default::default()
        };
        self.task(t);
    }

    fn checklist(&mut self, text: &str) {
        let mut heading = String::new();
        let mut n = 0;
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(h) = trimmed.strip_prefix("## ") {
                heading = clean(h);
                continue;
            }
            let Some(item) = trimmed.strip_prefix("- [").or_else(|| trimmed.strip_prefix("* [")) else {
                continue;
            };
            let Some((mark, title)) = item.split_once("] ") else {
                continue;
            };
            if !matches!(mark, " " | "x" | "X") || title.trim().is_empty() {
                continue;
            }
            n += 1;
            let phase = self.phase_named(if heading.is_empty() { "Plan" } else { &heading });
            let status = if mark == " " { Status::Todo } else { Status::Done };
            self.task(Task {
                id: format!("T-{n}"),
                title: clean(title),
                phase,
                status,
                ..Default::default()
            });
        }
    }

    /// Puts each task in the earliest gate that needs it, directly or through other tasks.
    fn place(&mut self) {
        if self.gates.is_empty() {
            // Phases from a table column, in name order; cards with none go to one phase.
            let mut names: Vec<String> = self.plan.tasks.iter().map(|t| t.phase.clone()).collect();
            names.sort();
            names.dedup();
            names.sort_by_key(|n| (n.is_empty(), n.len(), n.clone()));
            let ids: HashMap<String, String> = names
                .iter()
                .map(|n| (n.clone(), self.phase_named(if n.is_empty() { "Plan" } else { n })))
                .collect();
            for t in &mut self.plan.tasks {
                t.phase = ids[&t.phase].clone();
            }
            return;
        }
        let at: HashMap<String, usize> = self.plan.tasks.iter().enumerate().map(|(i, t)| (t.id.clone(), i)).collect();
        let mut gate_of: HashMap<usize, String> = HashMap::new();
        for (phase, named) in &self.gates {
            let mut todo: Vec<usize> = named.iter().filter_map(|id| at.get(id).copied()).collect();
            while let Some(i) = todo.pop() {
                if gate_of.contains_key(&i) {
                    continue;
                }
                gate_of.insert(i, phase.id.clone());
                todo.extend(self.plan.tasks[i].needs.iter().filter_map(|n| at.get(n).copied()));
            }
        }
        let last = self.gates.last().map(|g| g.0.id.clone()).unwrap_or_default();
        for (i, t) in self.plan.tasks.iter_mut().enumerate() {
            t.weight = if gate_of.contains_key(&i) {
                Weight::Core
            } else {
                Weight::Support
            };
            t.phase = gate_of.get(&i).cloned().unwrap_or_else(|| last.clone());
        }
        let used: HashSet<&str> = self.plan.tasks.iter().map(|t| t.phase.as_str()).collect();
        self.plan.phases = self
            .gates
            .iter()
            .map(|g| g.0.clone())
            .filter(|p| used.contains(p.id.as_str()))
            .collect();
    }
}

/// Drops needs that point nowhere, then the need that closes each loop, in file order.
fn tidy(tasks: &mut [Task]) {
    let at: HashMap<String, usize> = tasks.iter().enumerate().map(|(i, t)| (t.id.clone(), i)).collect();
    for t in tasks.iter_mut() {
        let me = t.id.clone();
        let mut seen = HashSet::new();
        t.needs.retain(|n| *n != me && at.contains_key(n) && seen.insert(n.clone()));
    }
    fn visit(i: usize, tasks: &mut [Task], at: &HashMap<String, usize>, state: &mut [u8]) {
        state[i] = 1;
        let mut keep = vec![];
        for n in std::mem::take(&mut tasks[i].needs) {
            let j = at[&n];
            if state[j] == 0 {
                visit(j, tasks, at, state);
            }
            if state[j] != 1 {
                keep.push(n);
            }
        }
        tasks[i].needs = keep;
        state[i] = 2;
    }
    let mut state = vec![0; tasks.len()];
    for i in 0..tasks.len() {
        if state[i] == 0 {
            visit(i, tasks, &at, &mut state);
        }
    }
}

/// A written plan rarely says how the parts depend on each other, but its tasks do. A part builds on another when
/// more of its tasks wait on the other's than the reverse. Links already implied by a longer path are left out.
fn link_modules(plan: &mut Plan) {
    let module: HashMap<&str, usize> =
        plan.tasks.iter().filter_map(|t| Some((t.id.as_str(), plan.modules.iter().position(|m| m.id == t.module)?))).collect();
    let n = plan.modules.len();
    let mut waits = vec![vec![0i32; n]; n];
    for t in &plan.tasks {
        for need in &t.needs {
            if let (Some(&a), Some(&b)) = (module.get(t.id.as_str()), module.get(need.as_str()))
                && a != b
            {
                waits[a][b] += 1;
            }
        }
    }
    let mut links: Vec<(i32, usize, usize)> =
        (0..n).flat_map(|a| (0..n).map(move |b| (a, b))).map(|(a, b)| (waits[a][b] - waits[b][a], a, b)).filter(|l| l.0 > 0).collect();
    links.sort_by_key(|l| (-l.0, l.1, l.2));
    fn reaches(from: usize, to: usize, needs: &[Vec<usize>]) -> bool {
        from == to || needs[from].iter().any(|&x| reaches(x, to, needs))
    }
    let mut needs = vec![vec![]; n];
    for (_, a, b) in links {
        if !reaches(b, a, &needs) {
            needs[a].push(b);
        }
    }
    let names: Vec<String> = plan.modules.iter().map(|m| m.id.clone()).collect();
    for a in 0..n {
        let direct = needs[a].iter().filter(|&&b| !needs[a].iter().any(|&c| c != b && reaches(c, b, &needs)));
        plan.modules[a].needs = direct.map(|&b| names[b].clone()).collect();
    }
}

pub fn markdown(text: &str) -> Result<Plan> {
    let mut r = Reader::default();
    r.cards(text);
    if r.plan.tasks.is_empty() {
        r.checklist(text);
    } else {
        tidy(&mut r.plan.tasks);
        r.place();
    }
    if r.plan.tasks.is_empty() {
        bail!("No tasks found. Write lines like \"- [ ] Do this\" under \"## Phase\" headings.");
    }
    r.plan.project.name = text.lines().find_map(|l| l.strip_prefix("# ")).map(clean).unwrap_or_default();
    r.plan.project.phase = r.plan.phases[0].id.clone();
    link_modules(&mut r.plan);
    r.plan.validate()?;
    Ok(r.plan)
}
