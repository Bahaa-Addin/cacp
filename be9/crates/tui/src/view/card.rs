//! The Card: the selected task, always in the same order.

use super::{pane::Pane, tasks_n, weight_name};
use crate::app::View;
use crate::text::{count, cut, wrap, wrap_max};
use be9_core::{Owner, Size, Standing, TaskView, duration};
use ratatui::style::{Color, Modifier, Style};

pub fn ago(secs: i64) -> String {
    match duration(secs).as_str() {
        "now" => "just now".to_string(),
        d => format!("{d} ago"),
    }
}

fn size_name(s: Size) -> &'static str {
    match s {
        Size::S => "small",
        Size::M => "medium",
        Size::L => "large",
    }
}

/// Who is on it and when, in one line.
fn who(p: &Pane, t: &TaskView) -> Option<String> {
    let snap = &p.app.snap;
    if let Some(s) = t.sessions.first().and_then(|s| snap.session(s)) {
        return Some(format!("{}, {}", s.tool, ago(snap.at - s.last)));
    }
    if t.task.owner == Owner::Person && t.standing != Standing::Done {
        return Some("Yours to do.".into());
    }
    match (t.standing, t.last) {
        (Standing::Doing | Standing::Review, _) => Some("Nobody is on it right now.".into()),
        (Standing::Done, Some(l)) => Some(ago(snap.at - l)),
        _ => None,
    }
}

fn phase_name(p: &Pane, t: &TaskView) -> String {
    p.app.snap.phases.iter().find(|x| x.phase.id == t.task.phase).map_or(String::new(), |x| x.phase.name.clone())
}

fn place(p: &Pane, t: &TaskView) -> String {
    let module = p.app.snap.module(&t.task.module).map_or(String::new(), |m| m.module.name.clone());
    let parts: Vec<String> = [phase_name(p, t), module].into_iter().filter(|s| !s.is_empty()).collect();
    parts.join(" · ")
}

/// Two rows for small terminals.
pub fn strip(p: &mut Pane) {
    let t = &p.app.theme;
    p.fill(t.surface);
    let Some(s) = p.app.selected() else { return };
    let x = p.bold(1, 0, &cut(&s.task.title, p.w() - 32), t.ink);
    p.put(x + 2, 0, &cut(&place(p, s), p.w() - x - 3), t.dim);
    let hint = if matches!(p.app.view, View::You | View::Map) { "" } else { "enter opens it" };
    let end = p.right(1, hint, t.dim);
    let mut x = p.put(1, 1, &cut(&s.standing_text, end - 3), t.mist);
    x = rounds(p, x + 2, 1, s, end - 2);
    if let Some(w) = who(p, s) {
        p.put(x, 1, &cut(&w, end - x - 2), t.dim);
    }
}

/// Rounds used of the limit, as small dots.
fn rounds(p: &mut Pane, x: i32, y: i32, s: &TaskView, max: i32) -> i32 {
    let t = &p.app.theme;
    if s.standing != Standing::Doing || s.rounds == 0 || x + s.limit.max(s.rounds) as i32 > max {
        return x;
    }
    let used = "●".repeat(s.rounds as usize);
    let left = "○".repeat(s.limit.saturating_sub(s.rounds) as usize);
    let x = p.put(x, y, &used, t.straw);
    p.put(x, y, &left, t.dim) + 2
}

/// The Card beside the canvas.
pub fn side(p: &mut Pane) {
    let app = p.app;
    let t = &app.theme;
    p.fill(t.surface);
    let w = p.w() - 3;
    let no_task = app.view == View::You && app.current_item().is_some_and(|a| a.task.is_none());
    let Some(s) = app.selected().filter(|_| !no_task) else {
        return phase(p, w);
    };
    let mist = Style::new().fg(t.mist);
    let dim = Style::new().fg(t.dim);
    let title = Style::new().fg(t.ink).add_modifier(Modifier::BOLD);
    let mut y = 0;
    let round = app.round().filter(|_| app.view == View::Rounds);
    if let Some(r) = round {
        let (g, c) = p.mark(r.call);
        p.put(1, y, g, c);
        p.bold(3, y, r.call.label(), t.ink);
        p.right(y, &ago(app.snap.at - r.round.ended), t.dim);
        y = p.para(1, y + 1, w, 3, &r.reason, mist);
        if r.round.files.is_empty() {
            p.put(1, y, "Changed no files.", t.dim);
            y += 1;
        }
        for f in r.round.files.iter().take(3) {
            p.put(1, y, &tail(f, w), t.dim);
            y += 1;
        }
        if r.round.files.len() > 3 {
            p.put(1, y, &format!("and {}", count(r.round.files.len() - 3, "more file", "more files")), t.dim);
            y += 1;
        }
        y += 1;
        if r.round.task != app.sel {
            p.para(1, y, w, 2, "This round belongs to no task.", dim);
            return;
        }
    }
    y = p.para(1, y, w, 2, &s.task.title, title);
    y = p.para(1, y, w, 2, &place(p, s), dim);
    p.put(1, y, &format!("{} · {} · {}", s.task.id, weight_name(s.task.weight), size_name(s.task.size)), t.dim);
    y = p.para(1, y + 2, w, 2, &s.standing_text, Style::new().fg(t.ink));
    if s.standing == Standing::Doing && s.rounds > 0 {
        rounds(p, 1, y, s, w + 1);
        y += 1;
    }
    if let Some(who) = who(p, s) {
        p.put(1, y, &cut(&who, w), t.mist);
        y += 1;
    }
    if let Some((passed, total)) = s.check {
        p.put(1, y, &format!("{passed} of {total} checks pass"), t.mist);
        y += 1;
    }
    y += 1;
    if let Some(m) = app.snap.module(&s.task.module).filter(|m| !m.module.job.is_empty()) {
        y = p.para(1, y, w, 3, &format!("{}: {}", m.module.name, m.module.job), mist) + 1;
    }
    for b in s.blockers.iter().take(1) {
        y = p.para(1, y, w, 2, &format!("Must be fixed: {b}"), Style::new().fg(t.ink)) + 1;
    }
    let decisions: Vec<&str> =
        app.snap.decisions.iter().filter(|d| !d.answered && d.decision.holds.contains(&s.task.id)).map(|d| d.decision.question.as_str()).collect();
    let mut needs: Vec<&TaskView> = s.task.needs.iter().filter_map(|n| app.snap.task(n)).collect();
    needs.sort_by_key(|n| n.standing == Standing::Done);
    y = links(p, y, w, "Needs", &decisions, &needs);
    let unlocks: Vec<&TaskView> = s.unlocks.iter().filter_map(|n| app.snap.task(n)).collect();
    y = links(p, y, w, "Unlocks", &[], &unlocks);
    y = gaps(p, y, w, &s.gaps);
    let last = app.snap.rounds.iter().rev().find(|r| r.round.task.as_ref() == Some(&s.task.id));
    if let Some(r) = last.filter(|_| round.is_none()) {
        let (g, c) = p.mark(r.call);
        let x = p.put(1, y, "Last round ", t.dim);
        p.put(x, y, g, c);
        p.put(x + 2, y, r.call.label(), t.mist);
        p.para(1, y + 1, w, 2, &r.reason, dim);
    }
}

/// The end of a path says more than its start.
fn tail(path: &str, w: i32) -> String {
    let n = path.chars().count() as i32;
    if n <= w { path.into() } else { format!("…{}", path.chars().skip((n - w + 1) as usize).collect::<String>()) }
}

fn links(p: &mut Pane, y: i32, w: i32, name: &str, decisions: &[&str], tasks: &[&TaskView]) -> i32 {
    let t = &p.app.theme;
    let total = decisions.len() + tasks.len();
    if total == 0 {
        return y;
    }
    p.put(1, y, name, t.dim);
    let mut y = y + 1;
    for d in decisions.iter().take(3) {
        p.bold(1, y, "●", t.person);
        y = p.para(3, y, w - 2, 2, d, Style::new().fg(t.ink));
    }
    let room = 3 - decisions.len().min(3);
    for u in tasks.iter().take(room) {
        p.dot(1, y, u, true);
        p.put(3, y, &cut(&u.task.title, w - 2), t.mist);
        y += 1;
    }
    let more = total - decisions.len().min(3) - tasks.len().min(room);
    if more > 0 {
        p.put(3, y, &format!("and {more} more"), t.dim);
        y += 1;
    }
    y + 1
}

fn gaps(p: &mut Pane, y: i32, w: i32, gaps: &[String]) -> i32 {
    let t = &p.app.theme;
    if gaps.is_empty() {
        p.put(1, y, "Known gaps: none yet", t.dim);
        return y + 2;
    }
    p.put(1, y, "Known gaps", t.dim);
    let mut y = y + 1;
    for g in gaps.iter().take(3) {
        y = p.para(1, y, w, 2, g, Style::new().fg(t.mist));
    }
    if gaps.len() > 3 {
        p.put(1, y, &format!("and {} more", gaps.len() - 3), t.dim);
        y += 1;
    }
    y + 1
}

/// With no task to show, the Card shows the open phase.
fn phase(p: &mut Pane, w: i32) {
    let app = p.app;
    let t = &app.theme;
    let Some(ph) = app.snap.open() else {
        p.para(1, 0, w, 6, "This side tells you about the dot you are on.", Style::new().fg(t.dim));
        return;
    };
    let mut y = p.para(1, 0, w, 2, &ph.phase.name, Style::new().fg(t.ink).add_modifier(Modifier::BOLD));
    y = p.para(1, y, w, 4, &ph.phase.promise, Style::new().fg(t.mist)) + 1;
    p.put(1, y, &format!("{} of {} done", ph.core_done, count(ph.core_total, "core task", "core tasks")), t.ink);
    if (ph.core_total as i32) < w {
        let x = p.put(1, y + 1, &"●".repeat(ph.core_done), t.settled);
        p.put(x, y + 1, &"○".repeat(ph.core_total - ph.core_done), t.straw);
    }
    p.put(1, y + 2, &format!("{} of {} done in all", ph.done, tasks_n(ph.total)), t.dim);
    let all: Vec<String> = app.snap.tasks.iter().filter(|t| t.task.phase == ph.phase.id).flat_map(|t| t.gaps.clone()).collect();
    gaps(p, y + 4, w, &all);
}

/// `enter`: everything known about the task, over the whole canvas.
pub fn full(p: &mut Pane, scroll: u16) {
    let app = p.app;
    let t = &app.theme;
    p.fill(t.surface);
    let Some(s) = app.selected() else { return };
    let w = (p.w() - 4).min(90);
    let mut rows: Vec<Row> = vec![];
    let text = |rows: &mut Vec<Row>, s: &str, c: Color, w: i32| {
        rows.extend(wrap(s, w).into_iter().map(|l| Row { mark: None, text: l, color: c, bold: false }));
    };
    let head = |rows: &mut Vec<Row>, s: &str| {
        rows.push(Row::gap());
        rows.push(Row { mark: None, text: s.into(), color: t.dim, bold: false });
    };
    for l in wrap(&s.task.title, w) {
        rows.push(Row { mark: None, text: l, color: t.ink, bold: true });
    }
    let about = [place(p, s), s.task.id.clone(), weight_name(s.task.weight).into(), size_name(s.task.size).into()];
    text(&mut rows, &about.iter().filter(|a| !a.is_empty()).cloned().collect::<Vec<_>>().join(" · "), t.dim, w);
    let mut stands = s.standing_text.clone();
    if let Some(who) = who(p, s) {
        stands += &format!(". {who}");
    }
    text(&mut rows, &stands, t.ink, w);
    if !s.task.goal.is_empty() {
        rows.push(Row::gap());
        text(&mut rows, &s.task.goal, t.mist, w);
    }
    if !s.task.done_when.is_empty() {
        head(&mut rows, "Done when");
        for d in &s.task.done_when {
            text(&mut rows, d, t.mist, w);
        }
    }
    if let Some((passed, total)) = s.check {
        head(&mut rows, "Checks");
        text(&mut rows, &format!("{passed} of {total} pass"), t.mist, w);
    }
    if !s.blockers.is_empty() {
        head(&mut rows, "Must be fixed");
        s.blockers.iter().for_each(|b| text(&mut rows, b, t.ink, w));
    }
    let decisions: Vec<&be9_core::DecisionView> = app.snap.decisions.iter().filter(|d| d.decision.holds.contains(&s.task.id)).collect();
    if !decisions.is_empty() {
        head(&mut rows, "Decisions");
        for d in decisions {
            let answer = match (d.answered, d.choice.and_then(|c| d.decision.options.get(c))) {
                (false, _) => "Waiting for you, press f.".to_string(),
                (true, Some(c)) => format!("{}.", c.title),
                (true, None) => d.note.clone(),
            };
            let mark = if d.answered { ("●", t.settled) } else { ("●", t.person) };
            rows.extend(marked(mark, &format!("{} {answer}", d.decision.question), t.mist, w));
        }
    }
    for (name, ids) in [("Needs", &s.task.needs), ("Unlocks", &s.unlocks)] {
        let list: Vec<&TaskView> = ids.iter().filter_map(|i| app.snap.task(i)).collect();
        if !list.is_empty() {
            head(&mut rows, name);
        }
        for u in list {
            let color = if u.standing == Standing::Done { t.settled } else { t.straw };
            rows.extend(marked((p.glyph(u), color), &format!("{}. {}", u.task.title, u.standing_text), t.mist, w));
        }
    }
    head(&mut rows, "Known gaps");
    if s.gaps.is_empty() {
        text(&mut rows, "None yet.", t.mist, w);
    }
    s.gaps.iter().for_each(|g| text(&mut rows, g, t.mist, w));
    let mine: Vec<_> = app.snap.rounds.iter().rev().filter(|r| r.round.task.as_ref() == Some(&s.task.id)).collect();
    if !mine.is_empty() {
        head(&mut rows, "Rounds, newest first");
    }
    for r in mine {
        let files = count(r.round.files.len(), "file", "files");
        let line = format!("{}, {}, {files}. {}", ago(app.snap.at - r.round.ended), r.round.tool, r.reason);
        rows.extend(marked(p.mark(r.call), &line, t.mist, w));
    }

    let room = p.h() - 2;
    let last = (rows.len() as i32 - room).max(0);
    let from = (scroll as i32).min(last);
    for (i, r) in rows.iter().skip(from as usize).take(room.max(0) as usize).enumerate() {
        let y = 1 + i as i32;
        let mut x = 2;
        if let Some((g, c)) = r.mark {
            p.put(2, y, g, c);
        }
        if r.mark.is_some() || r.text.starts_with("  ") {
            x = 4;
        }
        if r.bold { p.bold(x, y, r.text.trim_start(), r.color) } else { p.put(x, y, r.text.trim_start(), r.color) };
    }
    let hint = if last > 0 { "down for more   esc back" } else { "esc back" };
    p.right(p.h() - 1, hint, t.dim);
}

struct Row {
    mark: Option<(&'static str, Color)>,
    text: String,
    color: Color,
    bold: bool,
}

impl Row {
    fn gap() -> Self {
        Row { mark: None, text: String::new(), color: Color::Reset, bold: false }
    }
}

/// Text behind a mark, with the following lines indented under the first.
fn marked(mark: (&'static str, Color), s: &str, color: Color, w: i32) -> Vec<Row> {
    wrap_max(s, w - 2, 4)
        .into_iter()
        .enumerate()
        .map(|(i, l)| Row { mark: (i == 0).then_some(mark), text: if i == 0 { l } else { format!("  {l}") }, color, bold: false })
        .collect()
}
