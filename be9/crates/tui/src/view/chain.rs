//! 2 Chain: what holds up what, around the selected task.

use super::{pane::Pane, rest_strip, tasks_n, unfinished};
use crate::app::Hit;
use crate::text::{count, cut, width, wrap_max};
use be9_core::{Decision, Standing, TaskView};
use ratatui::style::Color;

enum End<'a> {
    Task(&'a TaskView),
    Decision(&'a Decision),
}

/// The box holding the selected dot and its title, between the two trunks.
const MIDDLE: i32 = 20;

pub fn draw(p: &mut Pane) {
    let app = p.app;
    let t = &app.theme;
    let strip = rest_strip(p, if p.h() > 24 { 3 } else { 2 }, &[]);
    let Some(sel) = app.selected() else {
        return p.sentence("Nothing depends on anything yet.");
    };
    if app.snap.tasks.iter().all(|t| t.task.needs.is_empty()) && app.snap.decisions.iter().all(|d| d.decision.holds.is_empty()) {
        return p.sentence("Nothing depends on anything yet.");
    }
    p.sentence(&sentence(p, sel));

    let decisions = app.snap.decisions.iter().filter(|d| !d.answered && d.decision.holds.contains(&sel.task.id));
    let needs = sel.task.needs.iter().filter_map(|n| app.snap.task(n)).map(End::Task);
    let needs: Vec<End> = decisions.map(|d| End::Decision(&d.decision)).chain(needs).collect();
    let unlocks: Vec<End> = sel.unlocks.iter().filter_map(|n| app.snap.task(n)).map(End::Task).collect();

    let label = ((p.w() - MIDDLE - 17) / 2).min(40);
    let left = 8 + label; // where the left trunk stands
    let right = left + MIDDLE + 1;
    let top = 4;
    let bottom = p.h() - strip - 3;
    let mid = (top + bottom) / 2;
    p.put(1, 3, "needs", t.dim);
    p.put(left + 7, 3, "selected", t.dim);
    p.put(right + 4, 3, "unlocks", t.dim);

    let max = ((bottom - top).max(1) as usize).min(12);
    column(p, &needs, 1, label, left, mid, max, true);
    column(p, &unlocks, right + 4, label, right, mid, max, false);
    if needs.is_empty() {
        p.put(1, mid, "Needs nothing.", t.dim);
    } else {
        p.put(left + 1, mid, "────────", t.dim);
    }
    if unlocks.is_empty() {
        p.put(right + 4, mid, "Nothing waits for it.", t.dim);
    } else {
        p.put(left + 12, mid, "─────────", t.dim);
    }
    p.dot(left + 10, mid, sel, false);
    for (i, l) in wrap_max(&sel.task.title, MIDDLE - 2, 3).iter().enumerate() {
        p.bold(left + 1 + (MIDDLE - width(l)) / 2, mid + 1 + i as i32, l, t.ink);
    }

    // What lies beyond the drawing, as two counts.
    let back = upstream(p, sel) - needs.iter().filter(|e| matches!(e, End::Task(t) if t.standing != Standing::Done)).count();
    let on = sel.unlocks_all.saturating_sub(unfinished(app, &sel.unlocks).count());
    let y = p.h() - strip - 2;
    if back > 0 {
        p.put(1, y, &format!("◂ {back} further back"), t.dim);
    }
    if on > 0 {
        p.right(y, &format!("{on} further on ▸"), t.dim);
    }
}

/// Unfinished tasks this one waits on, however far.
fn upstream(p: &Pane, sel: &TaskView) -> usize {
    let mut seen: Vec<&str> = vec![];
    let mut todo: Vec<&str> = sel.task.needs.iter().map(|s| s.as_str()).collect();
    while let Some(id) = todo.pop() {
        if let Some(t) = p.app.snap.task(id)
            && t.standing != Standing::Done
            && !seen.contains(&id)
        {
            seen.push(id);
            todo.extend(t.task.needs.iter().map(|s| s.as_str()));
        }
    }
    seen.len()
}

fn sentence(p: &Pane, t: &TaskView) -> String {
    let app = p.app;
    let title = &t.task.title;
    let tasks = unfinished(app, &t.blocked_by).count();
    let decisions = t.blocked_by.iter().filter(|b| app.snap.decision(b).is_some()).count();
    let waits: Vec<String> = [(tasks, "task", "tasks"), (decisions, "decision", "decisions")]
        .iter()
        .filter(|w| w.0 > 0)
        .map(|w| count(w.0, w.1, w.2))
        .collect();
    let first = match t.standing {
        Standing::Done => format!("{title} is done."),
        _ if waits.is_empty() => format!("{title} waits on nothing."),
        _ => format!("{title} waits on {}.", waits.join(" and ")),
    };
    let next = unfinished(app, &t.unlocks).count();
    let then = t.unlocks_all.saturating_sub(next);
    let verb = if t.standing == Standing::Done { "unlocked" } else { "unlocks" };
    match (next, then) {
        (0, 0) => format!("{first} Nothing waits for it."),
        (n, 0) => format!("{first} It {verb} {}.", tasks_n(n)),
        (n, m) => format!("{first} It {verb} {}, then {m} more.", tasks_n(n)),
    }
}

#[allow(clippy::too_many_arguments)]
fn column(p: &mut Pane, ends: &[End], x: i32, label: i32, trunk: i32, mid: i32, max: usize, needs: bool) {
    let app = p.app;
    let t = &app.theme;
    if ends.is_empty() {
        return;
    }
    let more = ends.len().saturating_sub(max);
    let shown = &ends[..ends.len().min(if more > 0 { max - 1 } else { max })];
    let n = shown.len() as i32;
    // An empty row between them when there is room, and always one end or a gap on the middle row.
    let pitch = if n <= 5 && (n * 2) as usize <= max + 1 { 2 } else { 1 };
    let y0 = mid - (n - 1) * pitch / 2;
    let sel = app.sel.as_deref().unwrap_or_default();
    let mut colors: Vec<(i32, Color)> = vec![];
    for (i, e) in shown.iter().enumerate() {
        let y = y0 + i as i32 * pitch;
        let (title, color, solid) = match e {
            End::Task(u) => {
                let chain = &app.snap.critical;
                let critical = chain.windows(2).any(|w| if needs { w[0] == u.task.id && w[1] == sel } else { w[0] == sel && w[1] == u.task.id });
                let met = if needs { u.standing == Standing::Done } else { app.snap.task(sel).is_some_and(|s| s.standing == Standing::Done) };
                let color = if critical { t.straw } else if met { t.settled } else { t.mist };
                p.dot(x + 1, y, u, false);
                (u.task.title.clone(), color, critical || met)
            }
            End::Decision(d) => {
                p.bold(x + 1, y, "●", t.person);
                p.hit(x, y, label + 2, Hit::Decision(d.id.clone()));
                (d.question.clone(), t.person, false)
            }
        };
        colors.push((y, color));
        let far = match e {
            End::Task(u) if !needs => u.unlocks.iter().filter(|i| app.snap.task(i).is_some_and(|t| t.standing != Standing::Done)).count(),
            _ => 0,
        };
        let note = if far > 0 { format!(" +{far}") } else { String::new() };
        let ink = if matches!(e, End::Task(u) if u.standing == Standing::Done) { t.dim } else { t.ink };
        let end = p.put(x + 3, y, &cut(&title, label - width(&note)), ink);
        p.put(end, y, &note, t.dim);
        if let End::Task(u) = e {
            p.hit(x + 3, y, label, Hit::Task(u.task.id.clone()));
        }
        let dash = if solid { "─" } else { "╌" };
        if needs {
            let from = end + 1;
            p.put(from, y, &dash.repeat((trunk - from).max(0) as usize), color);
        } else {
            p.put(trunk + 1, y, &dash.repeat(2), color);
        }
    }
    let (first, last) = (y0.min(mid), (y0 + (n - 1) * pitch).max(mid));
    for y in first..=last {
        let end = colors.iter().find(|c| c.0 == y);
        // Up, down, a branch to the list, and the arm to the selected dot.
        let (up, down, arm) = (y > first, y < last, y == mid);
        let glyph = match (up, down, end.is_some(), arm) {
            (false, false, ..) => "─",
            (true, true, true, true) => "┼",
            (false, true, true, true) => "┬",
            (true, false, true, true) => "┴",
            (true, true, true, false) => if needs { "┤" } else { "├" },
            (true, true, false, true) => if needs { "├" } else { "┤" },
            (false, true, ..) => if needs == !arm { "╮" } else { "╭" },
            (true, false, ..) => if needs == !arm { "╯" } else { "╰" },
            _ => "│",
        };
        p.put(trunk, y, glyph, end.map_or(t.dim, |c| c.1));
    }
    if more > 0 {
        p.put(x + 3, y0 + n * pitch, &format!("+{} more", ends.len() - shown.len()), t.dim);
    }
}
