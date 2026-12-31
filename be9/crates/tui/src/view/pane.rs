//! A clipped piece of the screen with its own origin. Drawing outside it does nothing.

use crate::app::{App, Hit};
use crate::text::{width, wrap_max};
use be9_core::{Call, Owner, Standing, TaskView};
use ratatui::{
    buffer::{Buffer, Cell},
    layout::Rect,
    style::{Color, Modifier, Style},
};

pub struct Pane<'a> {
    buf: &'a mut Buffer,
    area: Rect,
    pub app: &'a App,
}

impl<'a> Pane<'a> {
    pub fn new(buf: &'a mut Buffer, area: Rect, app: &'a App) -> Self {
        let area = area.intersection(buf.area);
        Pane { buf, area, app }
    }

    /// A part of the screen, in screen coordinates.
    pub fn sub(&mut self, area: Rect) -> Pane<'_> {
        Pane::new(self.buf, area, self.app)
    }

    /// A part of this pane, in its own coordinates.
    pub fn part(&mut self, x: i32, y: i32, w: i32, h: i32) -> Pane<'_> {
        let r = self.rect(x, y, w, h);
        self.sub(r)
    }

    /// The `n` rows just above this pane.
    pub fn above(&self, n: i32) -> Rect {
        let n = (n.max(0) as u16).min(self.area.y);
        Rect::new(self.area.x, self.area.y - n, self.area.width, n)
    }

    pub fn w(&self) -> i32 {
        self.area.width as i32
    }

    pub fn h(&self) -> i32 {
        self.area.height as i32
    }

    fn rect(&self, x: i32, y: i32, w: i32, h: i32) -> Rect {
        let (x0, y0) = (x.clamp(0, self.w()), y.clamp(0, self.h()));
        let (x1, y1) = ((x + w).clamp(x0, self.w()), (y + h).clamp(y0, self.h()));
        Rect::new(self.area.x + x0 as u16, self.area.y + y0 as u16, (x1 - x0) as u16, (y1 - y0) as u16)
    }

    pub fn fill(&mut self, bg: Color) {
        for y in self.area.top()..self.area.bottom() {
            for x in self.area.left()..self.area.right() {
                self.buf[(x, y)].reset();
                self.buf[(x, y)].set_bg(bg);
            }
        }
    }

    pub fn cell(&mut self, x: i32, y: i32, f: impl FnOnce(&mut Cell) -> &mut Cell) {
        if x >= 0 && y >= 0 && x < self.w() && y < self.h() {
            f(&mut self.buf[(self.area.x + x as u16, self.area.y + y as u16)]);
        }
    }

    /// Writes and returns the column after the text.
    pub fn styled(&mut self, x: i32, y: i32, s: &str, style: Style) -> i32 {
        if x >= 0 && y >= 0 && x < self.w() && y < self.h() {
            self.buf.set_stringn(self.area.x + x as u16, self.area.y + y as u16, s, (self.w() - x) as usize, style);
        }
        x + width(s)
    }

    pub fn put(&mut self, x: i32, y: i32, s: &str, c: Color) -> i32 {
        self.styled(x, y, s, Style::new().fg(c))
    }

    pub fn bold(&mut self, x: i32, y: i32, s: &str, c: Color) -> i32 {
        self.styled(x, y, s, Style::new().fg(c).add_modifier(Modifier::BOLD))
    }

    /// Right aligned, one column from the edge. Returns where it starts.
    pub fn right(&mut self, y: i32, s: &str, c: Color) -> i32 {
        let x = self.w() - 1 - width(s);
        self.put(x, y, s, c);
        x
    }

    /// Wrapped text of at most `max` rows. Returns the row after it.
    pub fn para(&mut self, x: i32, y: i32, w: i32, max: usize, s: &str, style: Style) -> i32 {
        let lines = wrap_max(s, w, max);
        for (i, l) in lines.iter().enumerate() {
            self.styled(x, y + i as i32, l, style);
        }
        y + lines.len() as i32
    }

    /// The sentence at the top of a perspective, always on rows 0 and 1.
    pub fn sentence(&mut self, s: &str) {
        let style = Style::new().fg(self.app.theme.ink).add_modifier(Modifier::BOLD);
        let w = self.w() - 2;
        self.para(1, 0, w, 2, s, style);
    }

    pub fn hit(&mut self, x: i32, y: i32, w: i32, hit: Hit) {
        let r = self.rect(x, y, w, 1);
        if !r.is_empty() {
            self.app.hits.borrow_mut().push((r, hit));
        }
    }

    pub fn glyph(&self, t: &TaskView) -> &'static str {
        match t.standing {
            Standing::Later => "·",
            Standing::Blocked => "◌",
            Standing::Ready => "○",
            Standing::Doing => "◉",
            Standing::Review => "◎",
            Standing::Done => "●",
        }
    }

    /// The task's one dot. `tight` rows have no room for brackets, so the selected dot is shown in reverse.
    pub fn dot(&mut self, x: i32, y: i32, task: &TaskView, tight: bool) {
        let app = self.app;
        let th = &app.theme;
        let id = &task.task.id;
        let yours = task.task.owner == Owner::Person;
        let color = match task.standing {
            _ if app.wants_person(task) => th.person,
            Standing::Later => th.later,
            Standing::Blocked => th.mist,
            Standing::Done => th.settled,
            _ if yours => th.person,
            _ => th.straw,
        };
        let mut style = Style::new().fg(color);
        let lively = task.standing == Standing::Doing && app.breath();
        if app.wants_person(task) || lively || app.moved.contains_key(id) || app.is_selected(id) {
            style = style.add_modifier(Modifier::BOLD);
        }
        if app.landed.contains_key(id) || (tight && app.is_selected(id)) {
            style = style.add_modifier(Modifier::REVERSED);
        }
        self.styled(x, y, self.glyph(task), style);
        if !tight && app.is_selected(id) {
            self.bold(x - 1, y, "[", th.ink);
            self.bold(x + 1, y, "]", th.ink);
        }
        self.hit(x, y, if tight { 1 } else { 2 }, Hit::Task(id.clone()));
    }

    /// How a round's call looks, everywhere.
    pub fn mark(&self, c: Call) -> (&'static str, Color) {
        match c {
            Call::OnCourse => ("●", self.app.theme.straw),
            Call::Side => ("•", self.app.theme.mist),
            Call::Off => ("○", self.app.theme.ink),
        }
    }
}
