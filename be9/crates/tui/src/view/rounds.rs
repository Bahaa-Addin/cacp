//! 4 Rounds: what the agents did, and how each round was judged.

use super::pane::Pane;
use crate::app::Hit;
use crate::text::{cut, width};
use be9_core::{Call, Judged, SessionState, duration};
use ratatui::style::{Modifier, Style};

pub fn draw(p: &mut Pane) {
    let app = p.app;
    let t = &app.theme;
    let snap = &app.snap;
    p.sentence(&snap.course.verdict);
    if snap.rounds.is_empty() && snap.sessions.is_empty() {
        p.put(1, 3, "No rounds yet. The first one appears here when an agent starts.", t.mist);
        return;
    }
    share(p);

    let lanes = app.lanes();
    let cursor = app.round();
    let top = 5;
    let room = p.h() - top - 1;
    let pitch = if (lanes.len() as i32) * 4 <= room { 4 } else { 3 };
    let fits = ((room / pitch).max(1) as usize).min(8);
    let at = cursor.and_then(|r| lanes.iter().position(|l| l.session == r.round.session)).unwrap_or(0);
    let from = (at + 1).saturating_sub(fits);
    let label = if p.w() > 100 { 34 } else { 25 };
    let end = p.w() - 20;
    let slots = ((end - label) / 2).max(1) as usize;
    for (i, lane) in lanes.iter().skip(from).take(fits).enumerate() {
        let y = top + i as i32 * pitch;
        p.put(1, y, &cut(&lane.tool, label - 3), t.ink);
        p.put(1, y + 1, &cut(&lane.title, label - 3), t.dim);
        p.put(label, y, &"─".repeat(slots * 2 - 1), t.line);

        // Rounds and the person's messages, on one line of time.
        let mut marks: Vec<(i64, Option<&Judged>)> = lane.rounds.iter().map(|r| (r.round.ended, Some(*r))).collect();
        marks.extend(snap.told.iter().filter(|m| m.session == lane.session).map(|m| (m.at, None)));
        marks.sort_by_key(|m| m.0);
        let here = marks.iter().position(|m| m.1.is_some_and(|r| cursor.is_some_and(|c| c.round.id == r.round.id)));
        // The newest rounds, unless the cursor is further back.
        let last = here.map_or(marks.len(), |h| if h + slots < marks.len() { h + slots / 2 + 1 } else { marks.len() });
        let first = last.saturating_sub(slots);
        let shown = &marks[first..last];
        let x0 = label + (slots - shown.len()) as i32 * 2;
        for (k, (_, r)) in shown.iter().enumerate() {
            let x = x0 + k as i32 * 2;
            let Some(r) = r else {
                p.bold(x, y, "●", t.person);
                continue;
            };
            let (g, color) = p.mark(r.call);
            let y = y + match r.call {
                Call::OnCourse => 0,
                Call::Side => 1,
                Call::Off => 2,
            };
            let mine = r.round.task.is_some() && r.round.task == app.sel;
            let style = if mine { Style::new().fg(color).add_modifier(Modifier::BOLD) } else { t.faded(color) };
            p.styled(x, y, g, style);
            if cursor.is_some_and(|c| c.round.id == r.round.id) {
                p.bold(x - 1, y, "[", t.ink);
                p.bold(x + 1, y, "]", t.ink);
            }
            p.hit(x, y, 2, Hit::Round(r.round.id.clone()));
        }
        if first > 0 {
            p.put(label - 2, y, "◂", t.dim);
        }
        if last < marks.len() {
            p.put(end - 1, y, "▸", t.dim);
        }

        let (g, c, word) = match lane.state {
            SessionState::Working => ("◉", t.straw, "working"),
            SessionState::Waiting => ("●", t.person, "waiting"),
            SessionState::Idle => ("·", t.later, "idle"),
        };
        let bold = lane.state == SessionState::Working && app.breath();
        if bold { p.bold(end + 1, y, g, c) } else { p.put(end + 1, y, g, c) };
        p.put(end + 3, y, word, if lane.state == SessionState::Idle { t.dim } else { t.ink });
        let ago = match duration(snap.at - lane.last).as_str() {
            "now" => "just now".to_string(),
            d => format!("{d} ago"),
        };
        p.put(end + 3, y + 1, &ago, t.dim);
    }
    let hidden = lanes.len().saturating_sub(fits);
    if hidden > 0 {
        let rest = lanes.iter().enumerate().filter(|(i, _)| *i < from || *i >= from + fits);
        let idle = rest.clone().all(|(_, l)| l.state == SessionState::Idle);
        p.put(1, p.h() - 1, &format!("+{hidden} {}", if idle { "idle" } else { "more, press down" }), t.dim);
    }
}

/// How the counted rounds split, and the one threshold that decides.
fn share(p: &mut Pane) {
    let t = &p.app.theme;
    let c = &p.app.snap.course;
    let n = c.counted() as i32;
    let words = [(Call::OnCourse, c.on_course), (Call::Side, c.side), (Call::Off, c.off)];
    let texts: Vec<String> = words.iter().map(|(call, n)| format!("{} {n}", call.label())).collect();
    let legend: i32 = texts.iter().map(|s| width(s) + 4).sum();
    let bar = (p.w() - 2 - legend).max(6);
    if n == 0 {
        p.put(1, 2, &"░".repeat(bar as usize), t.line);
    } else {
        let a = (c.on_course as i32 * bar + n / 2) / n;
        let b = ((c.on_course + c.side) as i32 * bar + n / 2) / n;
        let x = p.put(1, 2, &"█".repeat(a as usize), t.straw);
        let x = p.put(x, 2, &"▒".repeat((b - a) as usize), t.mist);
        p.put(x, 2, &"░".repeat((bar - b) as usize), t.ink);
    }
    let mut x = 1 + bar + 2;
    for ((call, _), text) in words.iter().zip(&texts) {
        let (g, color) = p.mark(*call);
        x = p.put(x, 2, g, color) + 1;
        x = p.put(x, 2, text, t.mist) + 2;
    }
    let tick = 1 + ((1.0 - c.drift_share) * bar as f32).round() as i32;
    p.put(tick.min(bar), 3, "╵ on course when yellow reaches here", t.dim);
}
