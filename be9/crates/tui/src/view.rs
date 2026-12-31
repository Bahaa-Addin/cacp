//! Drawing. Reads [`App`], decides nothing.

mod card;
mod chain;
mod course;
mod focus;
mod map;
mod pane;
mod rounds;
mod you;

use crate::app::{App, Hit, Mode, Target, View};
use crate::text::{count, cut, width, wrap, wrap_max};
use be9_core::{Call, Heading, Standing, TaskView, Weight};
use pane::Pane;
use ratatui::{Frame, layout::Rect, style::Modifier};

pub fn draw(frame: &mut Frame, app: &App) {
    app.hits.borrow_mut().clear();
    let all = frame.area();
    let t = &app.theme;
    let mut p = Pane::new(frame.buffer_mut(), all, app);
    p.fill(t.ground);
    if all.width < 80 || all.height < 24 {
        wake(&mut p, 0, true);
        for (i, line) in wrap("Be9 needs 80 by 24.", p.w() - 2).iter().enumerate() {
            p.put(1, 2 + i as i32, line, t.ink);
        }
        return;
    }
    let (w, h) = (all.width, all.height);
    let wide = w >= 104 && h >= 28;
    let focus = matches!(app.mode, Mode::Focus(_));
    top_bar(&mut p.sub(Rect::new(0, 0, w, 1)), wide);

    let bottom = bottom_height(app, w as i32) as u16;
    let mut body = Rect::new(0, 1, w, h - 2);
    if let Some(problem) = &app.problem {
        let lines = wrap_max(&format!("Showing the last good picture. {problem}"), w as i32 - 2, 2);
        body.height -= lines.len() as u16;
        for (i, l) in lines.iter().enumerate() {
            p.put(1, body.bottom() as i32 + i as i32, l, t.mist);
        }
    }
    match &app.mode {
        Mode::Focus(f) => focus::draw(&mut p.sub(body), f),
        Mode::Help => help(&mut p.sub(body)),
        Mode::Card { scroll } => card::full(&mut p.sub(body), *scroll),
        _ => {
            let canvas = if wide {
                let cw = (w * 28 / 100).clamp(31, 44);
                let side = Rect::new(w - cw, body.y, cw, body.height);
                card::side(&mut p.sub(side));
                for y in 0..body.height {
                    p.put((w - cw - 1) as i32, (body.y + y) as i32, "│", t.line);
                }
                Rect::new(0, body.y, w - cw - 1, body.height)
            } else {
                card::strip(&mut p.sub(Rect::new(0, body.bottom() - 2, w, 2)));
                Rect::new(0, body.y, w, body.height - 2)
            };
            let mut c = p.sub(canvas);
            match app.view {
                View::Course => course::draw(&mut c),
                View::Chain => chain::draw(&mut c),
                View::Map => map::draw(&mut c),
                View::Rounds => rounds::draw(&mut c),
                View::You => you::draw(&mut c),
            }
        }
    }
    bottom_bar(&mut p.sub(Rect::new(0, h - bottom, w, bottom)), wide, focus);
}

fn top_bar(p: &mut Pane, wide: bool) {
    let t = &p.app.theme;
    p.fill(t.surface);
    let left = wake(p, 0, !wide);
    let mut x = p.bold(1, 0, "be9", t.straw) + 2;
    let name = match p.app.snap.project.name.as_str() {
        "" => "New project",
        n => n,
    };
    x = p.bold(x, 0, &cut(name, (left - x - 2).min(28)), t.ink);
    if p.app.sample {
        x = p.put(x + 1, 0, "(sample)", t.dim);
    }
    if wide {
        p.put(x + 2, 0, &cut(&p.app.snap.project.intent, left - x - 5), t.mist);
    }
}

/// The Wake, right aligned on row `y`. Returns where it starts.
fn wake(p: &mut Pane, y: i32, short: bool) -> i32 {
    let app = p.app;
    let t = &app.theme;
    let rounds = &app.snap.rounds;
    let last = &rounds[rounds.len().saturating_sub(12)..];
    let heading = app.snap.course.heading;
    let end = match heading {
        Heading::OnCourse => "▶",
        Heading::Drifting => "↘",
        Heading::Stalled => "‖",
        Heading::ReadyToShip => "▶║",
        Heading::JustStarting | Heading::Watching => "▷",
    };
    let n = app.queue().len();
    let need = match (n, short) {
        (0, _) => "○".to_string(),
        (n, true) => format!("● {n}"),
        (1, _) => "● 1 needs you".into(),
        (n, _) => format!("● {n} need you"),
    };
    let label = heading.label();
    let start = p.w() - 1 - width(&need) - 3 - width(label) - 1 - width(end) - 1 - last.len() as i32;
    let mut x = start;
    for r in last {
        let (g, c) = p.mark(r.call);
        x = p.put(x, y, g, c);
    }
    x = p.put(x + 1, y, end, t.straw);
    x = p.bold(x + 1, y, label, t.ink);
    p.hit(start, y, x - start, Hit::View(View::Rounds));
    x += 3;
    p.hit(x, y, width(&need), Hit::Queue);
    if n == 0 {
        p.put(x, y, "○", t.mist);
    } else {
        p.bold(x, y, "●", t.person);
        p.bold(x + 2, y, need.trim_start_matches("● "), t.ink);
    }
    start
}

fn tell_prefix(app: &App) -> Option<(String, bool)> {
    let Mode::Tell(tell) = &app.mode else { return None };
    let snap = &app.snap;
    Some(match &tell.targets[tell.at] {
        Target::Session(id) => {
            let s = snap.session(id);
            let tool = s.map_or("the agent", |s| s.tool.as_str());
            let on = s.and_then(|s| s.task.as_deref()).and_then(|t| snap.task(t)).map(|t| t.task.title.as_str());
            let on = on.or(s.map(|s| s.title.as_str())).unwrap_or_default();
            (if on.is_empty() { format!("To {tool}: ") } else { format!("To {tool} on {on}: ") }, true)
        }
        Target::Module { name, .. } => (format!("To every agent on {name}: "), true),
        Target::Every { .. } => ("To every agent: ".into(), true),
        Target::Start(id) => {
            let title = snap.task(id).map_or(id.as_str(), |t| &t.task.title);
            (format!("Start an agent on {title}: "), true)
        }
        Target::Plan => ("Start an agent on this: ".into(), true),
        Target::Nobody(why) => (why.clone(), false),
    })
}

/// The tell line as rows, and where the cursor is.
fn tell_rows(app: &App, w: i32) -> Option<(Vec<String>, (i32, i32))> {
    let (prefix, writes) = tell_prefix(app)?;
    let Mode::Tell(tell) = &app.mode else { return None };
    if !writes {
        return Some((wrap(&prefix, w - 2), (-1, 0)));
    }
    let mut rows = vec![String::new()];
    let mut cursor = (0, 0);
    let at = prefix.len() + tell.input.pos;
    let text = format!("{prefix}{}", tell.input.text);
    for (i, c) in text.char_indices() {
        let mut b = [0; 4];
        let c = c.encode_utf8(&mut b);
        if width(rows.last().unwrap()) + width(c) > w - 3 {
            rows.push(String::new());
        }
        if i == at {
            cursor = (width(rows.last().unwrap()), rows.len() as i32 - 1);
        }
        rows.last_mut().unwrap().push_str(c);
    }
    if at == text.len() {
        cursor = (width(rows.last().unwrap()), rows.len() as i32 - 1);
    }
    // Three rows at most, always with the cursor in sight.
    let skip = (cursor.1 - 2).max(0);
    let rows = rows.into_iter().skip(skip as usize).take(3).collect();
    Some((rows, (cursor.0, cursor.1 - skip)))
}

fn bottom_height(app: &App, w: i32) -> i32 {
    tell_rows(app, w).map_or(1, |r| r.0.len().min(3) as i32)
}

fn bottom_bar(p: &mut Pane, wide: bool, focus: bool) {
    let app = p.app;
    let t = &app.theme;
    match &app.mode {
        Mode::Tell(tell) => {
            p.fill(t.surface);
            let (rows, cursor) = tell_rows(app, p.w()).unwrap_or_default();
            let (prefix, writes) = tell_prefix(app).unwrap_or_default();
            for (i, row) in rows.iter().enumerate() {
                p.put(1, i as i32, row, if writes { t.ink } else { t.mist });
            }
            let mut above: Vec<(String, bool)> = vec![];
            if writes {
                if cursor.1 == 0 && rows.len() == 1 {
                    p.put(1, 0, &prefix, t.mist);
                }
                p.cell(1 + cursor.0, cursor.1, |c| c.set_style(ratatui::style::Style::new().fg(t.on_fill).bg(t.straw)));
                if tell.offers_ready() {
                    above = tell.ready.iter().enumerate().map(|(i, r)| (r.clone(), tell.pick == Some(i))).collect();
                }
            }
            let mut hint = vec![];
            if !above.is_empty() {
                hint.push("up for a ready line");
            }
            match tell.targets[tell.at] {
                Target::Nobody(_) => {}
                Target::Start(_) => hint.push("enter start, words are optional"),
                Target::Plan => hint.push("say what you want built   enter start"),
                _ => hint.push("enter send"),
            }
            if tell.targets.len() > 1 {
                hint.push("tab someone else");
            }
            hint.push("esc cancel");
            above.push((hint.join("   "), false));
            popup(p, &above, above.len() - 1);
        }
        Mode::Find { input, pick } => {
            p.fill(t.surface);
            let x = p.put(1, 0, "Find: ", t.mist);
            let shown = cut(&input.text, p.w() - 12);
            p.put(x, 0, &shown, t.ink);
            let cx = x + width(&input.text[..input.pos]).min(p.w() - 12);
            p.cell(cx, 0, |c| c.set_style(ratatui::style::Style::new().fg(t.on_fill).bg(t.straw)));
            let found = app.find(&input.text);
            let from = pick.saturating_sub(5);
            let mut rows: Vec<(String, bool)> = found
                .iter()
                .enumerate()
                .skip(from)
                .take(6)
                .map(|(i, x)| (format!("{} {}", p.glyph(x), x.task.title), i == *pick))
                .collect();
            if rows.is_empty() {
                rows.push(("No task has that in its title.".into(), false));
            }
            rows.push((format!("{} found   up and down   enter go there   esc cancel", found.len()), false));
            let last = rows.len() - 1;
            popup(p, &rows, last);
        }
        _ => {
            if !focus {
                p.fill(t.surface);
            }
            if let Some(h) = app.holds.last() {
                let mut x = p.bold(1, 0, "●", t.person) + 1;
                x = p.put(x, 0, &cut(&h.line, p.w() - 36), t.ink);
                x = p.put(x + 1, 0, "Press u to undo.", t.mist);
                if !app.still {
                    let left = h.until.saturating_duration_since(app.now).as_millis().div_ceil(1000) as usize;
                    p.put(x + 2, 0, &"●".repeat(left.min(5)), t.dim);
                }
                return;
            }
            if let Some((line, _)) = &app.notice {
                p.put(1, 0, &cut(line, p.w() - 2), t.ink);
                return;
            }
            if focus {
                return;
            }
            let keys = "t tell   space what needs me   ? help";
            p.right(0, keys, t.dim);
            let mut x = 1;
            for v in View::ALL {
                let on = v == app.view;
                let n = format!("{} ", v as usize + 1);
                let from = x;
                x = if on { p.bold(x, 0, &n, t.straw) } else { p.put(x, 0, &n, t.dim) };
                if on {
                    x = p.styled(x, 0, v.name(), ratatui::style::Style::new().fg(t.ink).add_modifier(Modifier::BOLD | Modifier::UNDERLINED));
                } else if wide {
                    x = p.put(x, 0, v.name(), t.dim);
                } else {
                    x -= 1;
                }
                p.hit(from, 0, x - from, Hit::View(v));
                x += 2;
            }
        }
    }
}

/// Rows of choices sitting on top of the bottom bar. `dim_from` starts the hints.
fn popup(p: &mut Pane, rows: &[(String, bool)], dim_from: usize) {
    let t = &p.app.theme;
    let n = rows.len() as i32;
    let up = p.above(n);
    let mut up = p.sub(up);
    up.fill(t.surface);
    for (i, (text, on)) in rows.iter().enumerate() {
        let y = i as i32;
        let text = cut(text, up.w() - 5);
        if *on {
            up.put(1, y, "▸", t.straw);
            up.bold(3, y, &text, t.ink);
        } else {
            up.put(3, y, &text, if i >= dim_from { t.dim } else { t.mist });
        }
    }
}

fn help(p: &mut Pane) {
    let app = p.app;
    let t = &app.theme;
    let w = p.w();
    let mid = (w / 2).min(56);
    p.bold(1, 0, "Keys", t.ink);
    let keys = [
        ("1 to 5, tab", "change the view"),
        ("arrows, h j k l", "move the selection"),
        ("enter", "open, or do it"),
        ("esc", "back"),
        ("space", "what needs me"),
        ("f", "answer decisions"),
        ("t", "tell an agent"),
        ("a b c d", "press a button"),
        ("s", "later"),
        ("u", "undo within 5 seconds"),
        ("[ ]", "other phase or page"),
        (".", "next task at work"),
        ("/", "find a task"),
        ("q", "quit"),
    ];
    for (i, (k, what)) in keys.iter().enumerate() {
        p.put(1, 1 + i as i32, k, t.straw);
        p.put(17, 1 + i as i32, what, t.mist);
    }
    let x = mid;
    p.bold(x, 0, "Dots", t.ink);
    p.put(x, 1, "A dot is a task. It moves right as it", t.mist);
    p.put(x, 2, "gets done. Orange means it needs you.", t.mist);
    let dots = [
        ("·", t.later, "later, its phase has not opened"),
        ("◌", t.mist, "blocked, waits on something"),
        ("○", t.straw, "ready, nobody is on it"),
        ("◉", t.straw, "doing"),
        ("◎", t.straw, "in review"),
        ("●", t.settled, "done"),
    ];
    for (i, (g, c, what)) in dots.iter().enumerate() {
        p.put(x, 3 + i as i32, g, *c);
        p.put(x + 2, 3 + i as i32, what, t.mist);
    }
    p.bold(x, 10, "Rounds", t.ink);
    p.put(x, 11, "A round is one turn of an agent.", t.mist);
    for (i, (call, what)) in
        [(Call::OnCourse, "moves the phase"), (Call::Side, "real work, not needed now"), (Call::Off, "outside its part")].iter().enumerate()
    {
        let (g, c) = p.mark(*call);
        p.put(x, 12 + i as i32, g, c);
        p.put(x + 2, 12 + i as i32, &format!("{}, {what}", call.label()), t.mist);
    }
    p.put(1, 16, "Core tasks decide when a phase ships. Support and polish never hold it up.", t.mist);
    for (i, line) in app.snap.problems.iter().take((p.h() - 18).max(0) as usize).enumerate() {
        p.put(1, 18 + i as i32, &cut(line, w - 2), t.dim);
    }
}

// Shared by the perspectives.

/// The strip that keeps every dot in sight. Lifted dots sit one row higher. Returns its height.
/// When there are too many dots, a phase that is done becomes one dot with its count.
fn rest_strip(p: &mut Pane, max_rows: i32, lifted: &[String]) -> i32 {
    let app = p.app;
    let t = &app.theme;
    if app.snap.tasks.is_empty() {
        return 1;
    }
    let mut phases: Vec<Vec<&TaskView>> = vec![vec![]; app.snap.phases.len().max(1)];
    for task in app.rest() {
        phases[app.phase_of(task)].push(task);
    }
    phases.retain(|p| !p.is_empty());
    let x0 = 5;
    let room = p.w() - x0 - 6;
    let all = phases.iter().map(|p| p.len() as i32 + 1).sum::<i32>();
    let fold = all > room * max_rows;
    let mut spots: Vec<(i32, i32, &TaskView)> = vec![];
    let mut counts: Vec<(i32, i32, String)> = vec![];
    let (mut x, mut y, mut left_out) = (0, 0, 0);
    for phase in &phases {
        if fold && phase.iter().all(|t| t.standing == Standing::Done && !app.is_selected(&t.task.id)) {
            let n = format!("●{}", phase.len());
            if x + width(&n) > room {
                (x, y) = (0, y + 1);
            }
            x += width(&n) + 1;
            counts.push((x - width(&n) - 1, y, n));
            continue;
        }
        for task in phase {
            if x >= room {
                (x, y) = (0, y + 1);
            }
            if y < max_rows { spots.push((x, y, task)) } else { left_out += 1 }
            x += 1;
        }
        x += (x > 0) as i32;
    }
    let rows = spots.iter().map(|s| s.1).chain(counts.iter().map(|c| c.1)).max().unwrap_or(0).min(max_rows - 1) + 1;
    let top = p.h() - rows;
    p.put(1, top, "all", t.dim);
    for (x, y, n) in counts.iter().filter(|c| c.1 < max_rows) {
        p.put(x0 + x, top + y, n, t.settled);
    }
    for (x, y, task) in spots {
        let lift = (rows == 1 && lifted.contains(&task.task.id)) as i32;
        p.dot(x0 + x, top + y - lift, task, true);
    }
    if left_out > 0 {
        p.right(p.h() - 1, &format!("+{left_out}"), t.dim);
    }
    rows
}

fn weight_name(w: Weight) -> &'static str {
    match w {
        Weight::Core => "core",
        Weight::Support => "support",
        Weight::Polish => "polish",
    }
}

fn unfinished<'a>(app: &'a App, ids: &'a [String]) -> impl Iterator<Item = &'a TaskView> {
    ids.iter().filter_map(|i| app.snap.task(i)).filter(|t| t.standing != Standing::Done)
}

fn tasks_n(n: usize) -> String {
    count(n, "task", "tasks")
}
