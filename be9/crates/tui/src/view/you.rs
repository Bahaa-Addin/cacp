//! 5 You: everything that needs the person, most important first.

use super::{pane::Pane, rest_strip, tasks_n};
use crate::app::Hit;
use crate::text::{count, cut, width, wrap_max};
use be9_core::{SessionState, Standing};
use ratatui::style::{Modifier, Style};

pub fn draw(p: &mut Pane) {
    let app = p.app;
    let t = &app.theme;
    let queue = app.queue();
    let Some(open) = app.current_item() else {
        rest_strip(p, 2, &[]);
        let n = app.snap.sessions.iter().filter(|s| s.state == SessionState::Working).count();
        let agents = match n {
            0 => "No agent is working.".to_string(),
            n => format!("{} working.", count(n, "agent is", "agents are")),
        };
        let y = p.h() / 3;
        let text = format!("Nothing needs you. {agents}");
        let x = (p.w() - width(&text) - 3) / 2;
        p.bold(x, y, "○", t.mist);
        p.bold(x + 3, y, &text, t.ink);
        return;
    };
    let named: Vec<String> = open.unlocks.iter().chain(&open.task).cloned().collect();
    let strip = rest_strip(p, 2, &named);
    p.sentence(&match queue.len() {
        1 => "1 thing needs you.".to_string(),
        n => format!("{n} things need you."),
    });

    let x = 14;
    let w = (p.w() - x - 2).min(90);
    let bottom = p.h() - strip - 2;
    let at = queue.iter().position(|a| a.id == open.id).unwrap_or(0);
    // The open item takes about seven rows. Scroll just enough to keep it whole.
    let before = ((bottom - 2 - 8) / 2).max(0) as usize;
    let from = if queue.len() as i32 * 2 + 6 <= bottom - 2 { 0 } else { at.saturating_sub(before) };
    let mut y = 2;
    let mut drawn = from;
    for (i, a) in queue.iter().enumerate().skip(from) {
        if y >= bottom {
            break;
        }
        drawn = i + 1;
        if i != at {
            let note = if a.unlocks.is_empty() { String::new() } else { format!("unlocks {}", a.unlocks.len()) };
            p.put(1, y, "●", t.person);
            p.put(3, y, a.kind.label(), t.dim);
            p.right(y, &note, t.dim);
            p.put(x, y, &cut(&a.title, p.w() - x - 3 - width(&note)), t.mist);
            p.hit(0, y, p.w(), Hit::Item(a.id.clone()));
            y += 2;
            continue;
        }
        p.bold(1, y, "●", t.person);
        p.put(3, y, a.kind.label(), t.mist);
        for l in wrap_max(&a.title, w, 3) {
            p.bold(x, y, &l, t.ink);
            y += 1;
        }
        y = p.para(x, y, w, 2, &a.why, Style::new().fg(t.mist));
        if !a.unlocks.is_empty() {
            let mut dx = p.put(x, y, &format!("Unlocks {}", tasks_n(a.unlocks.len())), t.mist) + 2;
            for u in a.unlocks.iter().filter_map(|u| app.snap.task(u)).filter(|u| u.standing != Standing::Done) {
                if dx < p.w() - 2 {
                    p.dot(dx, y, u, false);
                    dx += 2;
                }
            }
            y += 1;
        }
        y += 1;
        let mut dx = x;
        if a.actions.is_empty() {
            dx = p.put(dx, y, "Answer it in its own window.", t.mist) + 3;
        }
        for (k, act) in a.actions.iter().enumerate() {
            let from = dx;
            if k == 0 {
                let style = Style::new().bg(t.person).fg(t.on_fill).add_modifier(Modifier::BOLD);
                dx = p.styled(dx, y, &format!(" enter  {} ", act.label), style);
            } else {
                dx = p.bold(dx, y, &((b'a' + k as u8) as char).to_string(), t.straw) + 1;
                dx = p.put(dx, y, &act.label, t.ink);
            }
            p.hit(from, y, dx - from, Hit::Action(k));
            dx += 3;
        }
        if queue.len() > 1 {
            dx = p.bold(dx, y, "s", t.straw) + 1;
            p.put(dx, y, "Later", t.ink);
        }
        y += 2;
    }
    let below = queue.len() - drawn;
    if below > 0 {
        p.put(x, bottom, &format!("+{below} more below"), t.dim);
    }
}
