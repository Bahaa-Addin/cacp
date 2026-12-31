//! Puts a [`Layout`] on the canvas.

use crate::{
    layout::{self, Align, Draw, Layout, P, Role, Shape, Text},
    theme::{DISPLAY, SANS, color},
};
use be9_core::Standing;
use gpui::{App, BorderStyle, Bounds, FontWeight, Hsla, PathBuilder, Pixels, ShapedLine, TextAlign, TextRun, Window, font, point, px, quad, size};
use std::f32::consts::TAU;

/// A dot as it looks this instant.
pub struct Look {
    pub at: P,
    pub r: f32,
    pub ring: f32,
    pub alpha: f32,
    pub standing: Standing,
    pub person: bool,
    pub needs_you: bool,
    pub selected: bool,
    /// Rounds used, as a share of the limit.
    pub used: f32,
    /// A round just landed: 0 to 1, and its colour.
    pub landed: Option<(f32, Role)>,
}

pub fn shape(text: &str, px_size: f32, bold: bool, display: bool, c: Hsla, window: &Window) -> ShapedLine {
    let mut f = font(if display { DISPLAY } else { SANS });
    f.weight = if bold { FontWeight::SEMIBOLD } else { FontWeight::NORMAL };
    let run = TextRun { len: text.len(), font: f, color: c, background_color: None, underline: None, strikethrough: None };
    window.text_system().shape_line(text.replace('\n', " ").into(), px(px_size), &[run], None)
}

fn pt(q: P) -> gpui::Point<Pixels> {
    point(px(q.x), px(q.y))
}

fn stroke(b: PathBuilder, c: Hsla, window: &mut Window) {
    if let Ok(path) = b.build() {
        window.paint_path(path, c);
    }
}

fn disc(at: P, r: f32, c: Hsla, window: &mut Window) {
    let b = Bounds::new(point(px(at.x - r), px(at.y - r)), size(px(2. * r), px(2. * r)));
    window.paint_quad(quad(b, px(r), c, px(0.), c, BorderStyle::Solid));
}

/// A circle of this width whose outer edge is at `r + width / 2`.
fn ring(at: P, r: f32, width: f32, c: Hsla, window: &mut Window) {
    let o = r + width / 2.;
    let b = Bounds::new(point(px(at.x - o), px(at.y - o)), size(px(2. * o), px(2. * o)));
    window.paint_quad(quad(b, px(o), gpui::transparent_black(), px(width), c, BorderStyle::Solid));
}

/// Clockwise from twelve.
fn arc(at: P, r: f32, sweep: f32, width: f32, c: Hsla, dash: bool, window: &mut Window) {
    let mut b = PathBuilder::stroke(px(width));
    if dash {
        // A whole number of dashes, so that the ring has no seam.
        let n = ((TAU * r) / 7.).round().max(5.);
        let unit = TAU * r / n;
        b = b.dash_array(&[px(unit * 0.57), px(unit * 0.43)]);
    }
    let steps = ((sweep * r).abs() / 1.5).ceil().clamp(8., 96.) as usize;
    for i in 0..=steps {
        let a = sweep * i as f32 / steps as f32 - TAU / 4.;
        let q = pt(P { x: at.x + r * a.cos(), y: at.y + r * a.sin() });
        if i == 0 { b.move_to(q) } else { b.line_to(q) }
    }
    stroke(b, c, window);
}

fn draw(d: &Draw, alpha: f32, window: &mut Window) {
    let c = color(d.role).opacity(d.alpha * alpha);
    let dashed = |b: PathBuilder| if d.dash { b.dash_array(&[px(4.), px(4.)]) } else { b };
    match &d.shape {
        Shape::Line(a, b) => {
            let mut path = dashed(PathBuilder::stroke(px(d.width)));
            path.move_to(pt(*a));
            path.line_to(pt(*b));
            stroke(path, c, window);
        }
        Shape::Curve(a, b) => {
            let k = layout::curve_reach(*a, *b);
            let mut path = dashed(PathBuilder::stroke(px(d.width)));
            path.move_to(pt(*a));
            path.cubic_bezier_to(pt(*b), point(px(a.x + k), px(a.y)), point(px(b.x - k), px(b.y)));
            stroke(path, c, window);
        }
        Shape::Circle(at, r) => ring(*at, *r, d.width, c, window),
        Shape::Solid(at, r) => disc(*at, *r, c, window),
        Shape::Fill(r) => {
            let b = Bounds::new(point(px(r.x), px(r.y)), size(px(r.w), px(r.h)));
            window.paint_quad(gpui::fill(b, c));
        }
        Shape::Poly(v) => {
            let mut path = PathBuilder::fill();
            for (i, q) in v.iter().enumerate() {
                if i == 0 { path.move_to(pt(*q)) } else { path.line_to(pt(*q)) }
            }
            path.close();
            stroke(path, c, window);
        }
    }
}

pub fn text(t: &Text, alpha: f32, patch: Role, window: &mut Window, cx: &mut App) {
    if t.text.is_empty() {
        return;
    }
    let line = shape(&t.text, t.size, t.bold, t.display, color(t.role).opacity(alpha), window);
    let w = f32::from(line.width());
    let h = t.size * 1.3;
    let x = match t.align {
        Align::Left => t.at.x,
        Align::Center => t.at.x - w / 2.,
        Align::Right => t.at.x - w,
    };
    if t.patch {
        let b = Bounds::new(point(px(x - 5.), px(t.at.y - h / 2.)), size(px(w + 10.), px(h)));
        let c = color(patch).opacity(alpha * 0.92);
        window.paint_quad(quad(b, px(5.), c, px(0.), c, BorderStyle::Solid));
    }
    let _ = line.paint(point(px(x), px(t.at.y - h / 2.)), px(h), TextAlign::Left, None, window, cx);
}

/// Lines and marks under the dots.
pub fn under(l: &Layout, alpha: f32, window: &mut Window) {
    if alpha > 0. {
        l.draws.iter().for_each(|d| draw(d, alpha, window));
    }
}

/// Words over the dots.
pub fn over(l: &Layout, alpha: f32, window: &mut Window, cx: &mut App) {
    if alpha > 0. {
        l.texts.iter().for_each(|t| text(t, alpha, Role::Ground, window, cx));
    }
}

pub fn look(d: &Look, window: &mut Window) {
    if d.alpha <= 0.01 {
        return;
    }
    let live = color(if d.person { Role::Person } else { Role::Straw }).opacity(d.alpha);
    let (at, r) = (d.at, d.r);
    // Hollow dots cover what runs behind them.
    if !matches!(d.standing, Standing::Done | Standing::Doing | Standing::Later) {
        disc(at, r, color(Role::Ground).opacity(d.alpha), window);
    }
    match d.standing {
        Standing::Later => disc(at, r, color(if d.person { Role::Person } else { Role::Later }).opacity(d.alpha), window),
        Standing::Blocked if r < 4. => ring(at, r - 0.5, 1., color(if d.person { Role::Person } else { Role::Mist }).opacity(d.alpha * 0.7), window),
        Standing::Blocked => arc(at, r - 0.75, TAU, 1.5, color(if d.person { Role::Person } else { Role::Mist }).opacity(d.alpha), true, window),
        Standing::Ready => ring(at, r - 0.75, 1.5, live, window),
        Standing::Doing => disc(at, r, live, window),
        Standing::Review => {
            ring(at, r - 0.75, 1.5, live, window);
            disc(at, r * 0.4, live, window);
        }
        Standing::Done => disc(at, r, color(if d.person { Role::Person } else { Role::Settled }).opacity(d.alpha), window),
    }
    if d.standing == Standing::Doing && d.used > 0. && d.ring > 2.5 {
        arc(at, r + 2.5, TAU * d.used.min(0.999), 1.5, live, false, window);
    }
    if d.needs_you {
        ring(at, r + d.ring, 2., color(Role::Person).opacity(d.alpha), window);
    }
    if d.selected {
        let out = if d.needs_you { d.ring + 3.5 } else { d.ring };
        ring(at, r + out, 2., color(Role::Ink).opacity(d.alpha), window);
    }
    if let Some((t, role)) = d.landed {
        ring(at, r + 10. * t + 1., 2., color(role).opacity((1. - t) * d.alpha), window);
    }
}

/// The runner on the longest unfinished chain.
pub fn runner(way: &[P], gone: f32, alpha: f32, window: &mut Window) {
    let mut left = gone;
    for w in way.windows(2) {
        let d = (w[1].x - w[0].x).hypot(w[1].y - w[0].y);
        if left <= d {
            let t = left / d.max(0.01);
            let at = P { x: w[0].x + (w[1].x - w[0].x) * t, y: w[0].y + (w[1].y - w[0].y) * t };
            disc(at, 3., color(Role::Straw).opacity(alpha), window);
            return;
        }
        left -= d;
    }
}

pub fn length(way: &[P]) -> f32 {
    way.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum()
}

pub fn spot(at: P, r: f32, role: Role, window: &mut Window) {
    disc(at, r, color(role), window);
}

pub fn hollow(at: P, r: f32, role: Role, window: &mut Window) {
    ring(at, r - 0.75, 1.5, color(role), window);
}
