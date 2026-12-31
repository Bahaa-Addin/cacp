//! Decision focus mode: one question at a time and nothing else.

use super::{pane::Pane, tasks_n};
use crate::app::{App, Focus, Hit};
use crate::text::{cut, list, width, wrap_max};
use be9_core::Standing;
use ratatui::style::{Modifier, Style};

pub fn draw(p: &mut Pane, f: &Focus) {
    let app = p.app;
    let t = &app.theme;
    let x = (p.w() - 64) / 2;
    let h = p.h();
    let mut p = p.part(x, 0, 64, h);
    if f.finished.is_some() {
        let y = h / 3;
        let all = if f.answered.len() == f.ids.len() { "All answered." } else { "That is all for now." };
        p.bold(0, y, &"●".repeat(f.answered.len()), t.straw);
        p.bold(0, y + 2, &format!("{all} {} unlocked.", tasks_n(App::freed(f))), t.ink);
        return;
    }
    let Some(d) = app.snap.decision(&f.ids[f.at]) else { return };
    let q = &d.decision;
    let title = wrap_max(&q.question, 62, 3);
    let why = wrap_max(if d.can_wait { "Nothing waits for this one yet." } else { &q.why }, 62, 2);
    // Four options in a small terminal get one line each for what follows.
    let lines = if q.options.len() == 4 && h < 26 { 1 } else { 2 };
    let then: Vec<Vec<String>> = q.options.iter().map(|o| wrap_max(&o.then, 58, lines)).collect();
    let each: i32 = then.iter().map(|t| 1 + t.len() as i32).sum::<i32>().max(1);
    let base = 2 + title.len() as i32 + why.len() as i32 + 1 + each + 1 + 2 + 2;
    let air = (base + q.options.len() as i32 <= h) as i32;
    let mut y = ((h - base - air * q.options.len() as i32) / 3).clamp(0, 6);

    if f.ids.len() > 1 {
        for (i, id) in f.ids.iter().enumerate() {
            let (g, c) = if f.answered.iter().any(|a| a.0 == *id) {
                ("●", t.straw)
            } else if i == f.at {
                ("●", t.person)
            } else {
                ("○", t.mist)
            };
            p.put(i as i32 * 2, y, g, c);
        }
    }
    y += 2;
    for l in title {
        p.bold(0, y, &l, t.ink);
        y += 1;
    }
    for l in why {
        p.put(0, y, &l, t.mist);
        y += 1;
    }
    y += 1;
    if q.options.is_empty() {
        let cx = p.put(0, y, "▸ ", t.straw);
        p.put(cx, y, &cut(&f.input.text, 60), t.ink);
        let at = cx + width(&f.input.text[..f.input.pos]).min(60);
        p.cell(at, y, |c| c.set_style(Style::new().fg(t.on_fill).bg(t.straw)));
        y += 1;
    }
    for (i, o) in q.options.iter().enumerate() {
        let on = i == f.pick;
        let rows = 1 + then[i].len() as i32;
        p.part(0, y, 64, rows).fill(t.surface);
        if on {
            p.bold(0, y, "▸", t.straw);
        }
        let key = ((b'a' + i as u8) as char).to_string();
        p.put(2, y, &key, if on { t.straw } else { t.dim });
        let room = if i == q.recommended { 46 } else { 58 };
        let style = Style::new().fg(t.ink).add_modifier(if on { Modifier::BOLD } else { Modifier::empty() });
        p.styled(5, y, &cut(&o.title, room), style);
        if i == q.recommended {
            p.right(y, "Recommended", t.straw);
        }
        for (k, l) in then[i].iter().enumerate() {
            p.put(5, y + 1 + k as i32, l, t.mist);
        }
        for k in 0..rows {
            p.hit(0, y + k, 64, Hit::Choice(i));
        }
        y += rows + air;
    }
    y += 1 - air;
    let held: Vec<_> = match app.snap.attention.iter().find(|a| a.decision.as_ref() == Some(&q.id)) {
        Some(a) => a.unlocks.clone(),
        None => q.holds.clone(),
    };
    let held: Vec<_> = held.iter().filter_map(|h| app.snap.task(h)).filter(|t| t.standing != Standing::Done).collect();
    if !held.is_empty() {
        if f.titles {
            let names: Vec<String> = held.iter().map(|t| t.task.title.clone()).collect();
            y = p.para(0, y, 64, 2, &format!("Holds up {}.", list(&names)), Style::new().fg(t.mist));
        } else {
            let mut dx = p.put(0, y, &format!("Holds up {}", tasks_n(held.len())), t.mist) + 1;
            for u in &held {
                if dx < 62 {
                    p.put(dx, y, p.glyph(u), t.person);
                    dx += 2;
                }
            }
            y += 1;
        }
    }
    let hint = match q.options.len() {
        0 => "type your answer   enter answer   esc leave".to_string(),
        1 => "a or enter choose it   s later   esc leave".into(),
        n => format!("a to {} choose   enter take the marked one   s later   esc leave", (b'a' + n as u8 - 1) as char),
    };
    p.put(0, (y + 1).min(h - 1), &hint, t.dim);
}
