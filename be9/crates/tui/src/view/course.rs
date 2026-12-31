//! 1 Course: how close the phase is to shipping, and whether effort goes to what matters.

use super::pane::Pane;
use crate::app::{Hit, View};
use crate::text::{count, cut, width};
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
    let v = app.shown_phase();
    let n = app.snap.phases.len().max(1);
    let in_lane = |i: usize, w: Weight| app.snap.tasks.iter().filter(|t| app.phase_of(t) == i && t.task.weight == w).count();
    let others = || (0..n).filter(|i| *i != v);
    // A crowded phase gets a wider column, when the open one can spare it.
    let crowded = others().any(|i| [Weight::Core, Weight::Support, Weight::Polish].iter().any(|w| in_lane(i, *w) > 15));
    let (narrow, near) = [(if crowded { 9 } else { 5 }, n), (5, n), (3, n), (3, 3), (3, 2), (3, 1), (3, 0)]
        .into_iter()
        .find(|&(w, near)| open_width(p.w(), v, n, w, near) >= OPEN)
        .unwrap_or((3, 0));

    // Rows 0 and 1 are the sentence, 2 the column names, and each lane has a name row.
    // Support and polish take what they need, up to a share. The core lane gets the rest.
    let need = |weight| {
        let sub = open_width(p.w(), v, n, narrow, near) / 5;
        let stages = stages(p, v, weight);
        let own = |c: &Vec<&TaskView>| c.iter().filter(|t| rank(p, t).is_some()).count();
        let here = stages.iter().map(|c| own(c) + rows_for(c.len() - own(c), sub)).max().unwrap_or(0);
        let beside = others().map(|i| match in_lane(i, weight) {
            few @ 0..=10 => rows_for(few, narrow),
            many => many.div_ceil((narrow - 2) as usize),
        });
        stages.iter().map(own).sum::<usize>().max(here).max(beside.max().unwrap_or(0)) as i32
    };
    let room = p.h() - 6;
    let air = (room >= 20) as i32;
    let polish = (need(Weight::Polish) + air).clamp(1, (room / 5).max(1));
    let most = (room * 3 / 10).max(room - polish - need(Weight::Core) - 2);
    let support = (need(Weight::Support) + air).clamp(1, most.max(1));
    let core = (room - polish - support).max(1);
    let rows = Rows { core: 4..4 + core, support: 5 + core..5 + core + support, polish: 6 + core + support..6 + core + support + polish };
    let line = (rows.core.start + rows.core.end - 1) / 2;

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
        lane(p, x, sub, gate, &outward(r, (weight == Weight::Core).then_some(line)), stages(p, v, weight));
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
        let mut spots = vec![];
        cell(p, x, w, &outward(r, (weight == Weight::Core).then_some(line)), &tasks, &mut spots);
        for s in &spots {
            p.dot(s.x, s.y, s.task, s.tight);
        }
    }
}

/// One dot with its place.
struct Spot<'a> {
    x: i32,
    y: i32,
    task: &'a TaskView,
    tight: bool,
}

/// The tasks of one lane of a phase, by the column they are in.
fn stages<'a>(p: &Pane<'a>, phase: usize, weight: Weight) -> [Vec<&'a TaskView>; 5] {
    let app = p.app;
    let mut out: [Vec<&TaskView>; 5] = Default::default();
    for t in app.snap.tasks.iter().filter(|t| app.phase_of(t) == phase && t.task.weight == weight) {
        out[stage_of(t.standing)].push(t);
    }
    // The dots that want a title come first, the most important on the course line.
    out.iter_mut().for_each(|c| c.sort_by_key(|t| rank(p, t).unwrap_or(9)));
    out
}

/// Which dots show their title, and which of them give it up last.
fn rank(p: &Pane, t: &TaskView) -> Option<u8> {
    match t.standing {
        _ if p.app.is_selected(&t.task.id) => Some(0),
        _ if p.app.wants_person(t) => Some(1),
        Standing::Doing => Some(2),
        Standing::Review => Some(3),
        // What could start next, where it matters most.
        Standing::Ready if t.task.weight == Weight::Core => Some(4),
        _ => None,
    }
}

/// Rows from the course line outward, or from the top when there is none.
fn outward(rows: &Range<i32>, line: Option<i32>) -> Vec<i32> {
    let mut order: Vec<i32> = rows.clone().collect();
    if let Some(l) = line {
        order.sort_by_key(|y| ((y - l).abs(), *y));
    }
    order
}

/// Rows that `n` dots without titles take in a cell this wide.
fn rows_for(n: usize, w: i32) -> usize {
    let roomy = ((w - 1) / 2).max(1) as usize;
    n.div_ceil(roomy.min(if n <= 10 { 2 } else { 4 }))
}

/// One lane of the open phase. A dot with a title gets a row that no other title uses.
fn lane(p: &mut Pane, x: i32, sub: i32, gate: i32, order: &[i32], stages: [Vec<&TaskView>; 5]) {
    let t = &p.app.theme;
    let titled: usize = stages.iter().flatten().filter(|t| rank(p, t).is_some()).count();
    let mut free = order.to_vec();
    if titled * 2 <= order.len() {
        // Every other row while there is space, so that titles do not crowd.
        free.sort_by_key(|y| (y - order[0]) % 2 != 0);
    }
    let mut spots: Vec<Spot> = vec![];
    let packed = ((sub - 1) / 2).max(1) as usize;
    // Rows go out by importance, as long as the rest of the column still fits.
    let mut own: [Vec<i32>; 5] = Default::default();
    let mut wants: Vec<(u8, usize)> =
        stages.iter().enumerate().flat_map(|(i, c)| c.iter().map(move |t| (i, t))).filter_map(|(i, t)| Some((rank(p, t)?, i))).collect();
    wants.sort();
    let mut rows = free.into_iter();
    for (_, i) in wants {
        let n = own[i].len() + 1;
        if n + (stages[i].len() - n).div_ceil(packed) <= order.len()
            && let Some(y) = rows.next()
        {
            own[i].push(y);
        }
    }
    for (i, tasks) in stages.iter().enumerate() {
        let x = x + i as i32 * sub;
        let taken = &own[i];
        spots.extend(tasks.iter().zip(taken).map(|(task, y)| Spot { x: x + 1, y: *y, task, tight: false }));
        let left: Vec<i32> = order.iter().copied().filter(|y| !taken.contains(y)).collect();
        cell(p, x, sub, &left, &tasks[taken.len()..], &mut spots);
    }
    for s in &spots {
        p.dot(s.x, s.y, s.task, s.tight);
    }
    for s in &spots {
        let Some(rank) = rank(p, s.task) else { continue };
        let selected = rank == 0;
        let from = s.x + if selected && !s.tight { 3 } else { 2 };
        // Up to the next dot on the row, which may wear a bracket, or to the gate.
        let next = spots.iter().filter(|o| o.y == s.y && o.x > s.x).map(|o| o.x - 2).min().unwrap_or(gate - 1);
        let room = (next - from).min(40);
        if room < 8 && room < width(&s.task.task.title) {
            continue;
        }
        let title = cut(&s.task.task.title, room);
        let end = if selected { p.bold(from, s.y, &title, t.ink) } else { p.put(from, s.y, &title, t.dim) };
        p.put(from - 1, s.y, " ", t.dim);
        if end < gate {
            p.put(end, s.y, " ", t.dim);
        }
        p.hit(from, s.y, end - from, Hit::Task(s.task.task.id.clone()));
    }
}

/// Packs dots without titles into one cell.
fn cell<'a>(p: &mut Pane, x: i32, w: i32, order: &[i32], tasks: &[&'a TaskView], spots: &mut Vec<Spot<'a>>) {
    let n = tasks.len();
    if n == 0 || order.is_empty() {
        return;
    }
    let fits = |per: usize| n <= per * order.len();
    let roomy = ((w - 1) / 2).max(1) as usize;
    let packed = (w - 2).max(1) as usize;
    let (per, tight) = [(roomy.min(2), false), (roomy.min(4), false), (roomy, false), (packed, true)]
        .into_iter()
        .find(|c| fits(c.0) && (c.0 != 2 || n <= 10))
        .unwrap_or((packed, true));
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
        p.put(x + 1, order[order.len() - 1], &format!("+{}", n - cap), p.app.theme.dim);
    }
    for (i, task) in shown.into_iter().enumerate() {
        let col = (i % per) as i32;
        spots.push(Spot { x: x + 1 + if tight { col } else { col * 2 }, y: order[i / per], task, tight });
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
