//! 1 Course: how close the phase is to shipping, and whether effort goes to what matters.

use super::pane::Pane;
use crate::app::View;
use crate::text::count;
use be9_core::{Standing, TaskView, Weight};
use ratatui::style::{Modifier, Style};
use std::ops::Range;

/// The open phase never gets narrower than this.
const OPEN: i32 = 48;
const STAGES: [&str; 5] = ["waiting", "ready", "doing", "review", "done"];

struct Rows {
    core: Range<i32>,
    support: Range<i32>,
    polish: Range<i32>,
}

pub fn draw(p: &mut Pane) {
    let app = p.app;
    let t = &app.theme;
    // Rows 0 and 1 are the sentence, 2 the column names, and each lane has a name row.
    let room = p.h() - 6;
    let core = (room * 11 / 20).max(1);
    let polish = (room / 5).max(1);
    let support = (room - core - polish).max(1);
    let rows = Rows { core: 4..4 + core, support: 5 + core..5 + core + support, polish: 6 + core + support..6 + core + support + polish };
    let line = (rows.core.start + rows.core.end - 1) / 2;

    let v = app.shown_phase();
    let n = app.snap.phases.len().max(1);
    let (narrow, near) = [(5, n), (3, n), (3, 3), (3, 2), (3, 1), (3, 0)]
        .into_iter()
        .find(|&(w, near)| open_width(p.w(), v, n, w, near) >= OPEN)
        .unwrap_or((3, 0));

    for (r, name) in [(&rows.core, "core"), (&rows.support, "support"), (&rows.polish, "polish")] {
        let x = p.put(1, r.start - 1, name, t.dim);
        let w = p.w() - x - 2;
        p.put(x + 1, r.start - 1, &"┄".repeat(w.max(0) as usize), t.line);
    }

    let empty = app.snap.tasks.is_empty();
    let before = if empty { vec![] } else { groups(0..v, narrow, near, true) };
    let x: i32 = before.iter().map(|g| g.1).sum();
    let after = if empty { vec![] } else { groups(v + 1..n, narrow, near, false) };
    let open = p.w() - x - 3 - after.iter().map(|g| g.1).sum::<i32>();
    let gate = x + open;
    let shippable = app.snap.phases.get(v).is_some_and(|p| p.core_total > 0 && p.core_done == p.core_total);
    let lit = if shippable { t.straw } else { t.faint };
    p.put(0, line, &"─".repeat(gate.max(0) as usize), lit);
    p.put(gate, line, "▶", lit);
    for y in rows.core.clone() {
        p.put(gate + 1, y, "║", lit);
    }

    let sub = open / 5;
    for (i, name) in STAGES.iter().enumerate() {
        p.put(x + 1 + i as i32 * sub, 2, name, t.dim);
    }
    if empty {
        return first_run(p, line, gate);
    }

    for (weight, r) in [(Weight::Core, &rows.core), (Weight::Support, &rows.support), (Weight::Polish, &rows.polish)] {
        for stage in 0..5 {
            let tasks: Vec<&TaskView> = app
                .snap
                .tasks
                .iter()
                .filter(|t| app.phase_of(t) == v && t.task.weight == weight && stage_of(t.standing) == stage)
                .collect();
            let mid = (weight == Weight::Core).then_some(line);
            cell(p, x + stage as i32 * sub, sub, r, mid, &tasks);
        }
    }
    for (mut sx, side_phases) in [(0, before), (gate + 3, after)] {
        for (range, w) in side_phases {
            side(p, sx, w, range, &rows, line);
            sx += w;
        }
    }

    let Some(ph) = app.snap.phases.get(v) else {
        p.sentence(&format!("{}. The plan has no phases yet.", count(app.snap.tasks.len(), "task", "tasks")));
        return;
    };
    let left = ph.core_total - ph.core_done;
    let note = match () {
        _ if ph.shipped => "shipped".to_string(),
        _ if ph.core_total == 0 => "no core tasks yet".into(),
        _ if left == 0 => "nothing core left".into(),
        _ => format!("{left} core to ship"),
    };
    let at = p.right(0, &note, t.mist);
    let text = if ph.phase.promise.is_empty() { ph.phase.name.clone() } else { format!("{}: {}", ph.phase.name, ph.phase.promise) };
    p.para(1, 0, at - 3, 2, &text, Style::new().fg(t.ink).add_modifier(Modifier::BOLD));
}

fn stage_of(s: Standing) -> usize {
    match s {
        Standing::Later | Standing::Blocked => 0,
        Standing::Ready => 1,
        Standing::Doing => 2,
        Standing::Review => 3,
        Standing::Done => 4,
    }
}

/// The other phases as narrow columns. Those further than `near` from the open one share one.
fn groups(r: Range<usize>, w: i32, near: usize, before: bool) -> Vec<(Range<usize>, i32)> {
    let far = r.len().saturating_sub(near);
    let one = |i: usize| (i..i + 1, w);
    let (merged, single) = if before { (r.start..r.start + far, r.start + far..r.end) } else { (r.end - far..r.end, r.start..r.end - far) };
    let mut out: Vec<_> = single.map(one).collect();
    if !merged.is_empty() {
        let g = (merged, 9);
        if before { out.insert(0, g) } else { out.push(g) }
    }
    out
}

fn open_width(total: i32, v: usize, n: usize, w: i32, near: usize) -> i32 {
    let used: i32 = groups(0..v, w, near, true).iter().chain(&groups(v + 1..n, w, near, false)).map(|g| g.1).sum();
    total - 3 - used
}

fn side(p: &mut Pane, x: i32, w: i32, phases: Range<usize>, rows: &Rows, line: i32) {
    let app = p.app;
    let t = &app.theme;
    let label = match phases.len() {
        1 => format!("P{}", phases.start + 1),
        _ => format!("P{} to P{}", phases.start + 1, phases.end),
    };
    // Two digits do not fit a narrow column together with the letter.
    let label = if crate::text::width(&label) >= w { label.replace(" to P", "-").replace('P', "") } else { label };
    let open = app.snap.phases[phases.clone()].iter().any(|p| p.open);
    p.put(x + 1, 2, &label, if open { t.straw } else { t.dim });
    for (weight, r) in [(Weight::Core, &rows.core), (Weight::Support, &rows.support), (Weight::Polish, &rows.polish)] {
        let mut tasks: Vec<&TaskView> =
            app.rest().into_iter().filter(|t| phases.contains(&app.phase_of(t)) && t.task.weight == weight).collect();
        tasks.sort_by_key(|t| app.phase_of(t));
        cell(p, x, w, r, (weight == Weight::Core).then_some(line), &tasks);
    }
}

/// Packs dots into one cell: outward from the course line when there is one, else from the top.
fn cell(p: &mut Pane, x: i32, w: i32, rows: &Range<i32>, line: Option<i32>, tasks: &[&TaskView]) {
    let mut order: Vec<i32> = rows.clone().collect();
    if let Some(l) = line {
        order.sort_by_key(|y| ((y - l).abs(), *y));
    }
    let n = tasks.len();
    let fits = |per: usize| n <= per * order.len();
    let roomy = ((w - 1) / 2).max(1) as usize;
    let packed = (w - 2).max(1) as usize;
    let (per, tight) = [(roomy.min(2), false), (roomy.min(4), false), (roomy, false), (packed, true)]
        .into_iter()
        .find(|c| fits(c.0) && (c.0 != 2 || n <= 10)).unwrap_or((packed, true));
    let mut shown: Vec<&TaskView> = tasks.to_vec();
    if !fits(per) {
        let cap = per * (order.len() - 1);
        shown.truncate(cap);
        // The selected dot is always in sight.
        if let Some(s) = tasks[cap..].iter().find(|t| p.app.is_selected(&t.task.id))
            && let Some(last) = shown.last_mut()
        {
            *last = s;
        }
        let y = order[order.len() - 1];
        p.put(x + 1, y, &format!("+{}", n - cap), p.app.theme.dim);
    }
    for (i, t) in shown.iter().enumerate() {
        let col = (i % per) as i32;
        p.dot(x + 1 + if tight { col } else { col * 2 }, order[i / per], t, tight);
    }
}

/// The whole tutorial: three dots that say what a dot is.
fn first_run(p: &mut Pane, line: i32, gate: i32) {
    let app = p.app;
    let t = &app.theme;
    debug_assert!(app.view == View::Course);
    let text = if app.problem.is_some() {
        "The plan cannot be read yet. The reason is at the bottom."
    } else if app.snap.phases.is_empty() {
        "No plan yet. Press t and say what you want built."
    } else {
        "The plan has no tasks yet. Press t and ask for them."
    };
    p.sentence(text);
    let (a, b, c) = (2, gate * 2 / 5, gate * 3 / 5);
    p.bold(a, line, "○", t.straw);
    p.put(a, line + 1, "A dot is a task.", t.mist);
    p.bold(b, line, "◉", t.straw);
    p.put(b - 14, line - 1, "It moves right as it gets done.", t.mist);
    p.bold(c, line, "●", t.person);
    p.put(c, line + 1, "Orange means it needs you.", t.mist);
}
