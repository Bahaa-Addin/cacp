//! Where everything goes. Pure: a snapshot, a perspective and a window size in; positions out.
//! Nothing here draws, and nothing here judges.

use be9_core::{Attention, Call, DecisionView, Heading, Owner, SessionState, Size, Snapshot, Standing, TaskView, Weight};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct P {
    pub x: f32,
    pub y: f32,
}

pub const fn p(x: f32, y: f32) -> P {
    P { x, y }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn contains(&self, q: P) -> bool {
        q.x >= self.x && q.x <= self.right() && q.y >= self.y && q.y <= self.bottom()
    }
    fn overlap(&self, o: &Rect) -> f32 {
        let w = self.right().min(o.right()) - self.x.max(o.x);
        let h = self.bottom().min(o.bottom()) - self.y.max(o.y);
        if w > 0. && h > 0. { w * h } else { 0. }
    }
}

/// Colour by meaning. The palette is in `theme`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Ground,
    Surface,
    Line,
    Ink,
    Mist,
    Dim,
    Straw,
    Settled,
    Later,
    Person,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum View {
    Course,
    Chain,
    Map,
    Rounds,
    You,
    Focus,
}

impl View {
    pub const TABS: [View; 5] = [View::Course, View::Chain, View::Map, View::Rounds, View::You];
    pub fn name(self) -> &'static str {
        match self {
            View::Course => "Course",
            View::Chain => "Chain",
            View::Map => "Map",
            View::Rounds => "Rounds",
            View::You => "You",
            View::Focus => "",
        }
    }
}

/// The window, cut into its fixed parts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub w: f32,
    pub h: f32,
    pub card_w: f32,
    pub field: Rect,
    /// Dot scale: 1 at 1280 by 800.
    pub s: f32,
}

pub const TOP: f32 = 56.;
pub const BOTTOM: f32 = 44.;
pub const PAD: f32 = 24.;

impl Frame {
    pub fn new(w: f32, h: f32) -> Self {
        let card_w = (w * 0.28125).clamp(288., 440.).round();
        let field = Rect::new(PAD, 152., (w - card_w - 2. * PAD).max(200.), (h - 152. - BOTTOM - 44.).max(200.));
        let s = (field.w / 872.).min(field.h / 560.).clamp(0.75, 1.5);
        Self { w, h, card_w, field, s }
    }
}

/// One task. Always the same dot, whatever the perspective.
#[derive(Debug, Clone, PartialEq)]
pub struct Dot {
    pub id: String,
    pub at: P,
    pub r: f32,
    /// How far outside the dot its attention and selection rings sit.
    pub ring: f32,
    /// False when there is no room for it here, or it is not part of this picture.
    pub shown: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Line(P, P),
    /// Left to right, flat at both ends.
    Curve(P, P),
    Circle(P, f32),
    Fill(Rect),
    Poly(Vec<P>),
    /// Drawn like a dot, but it is a round, a decision or an example.
    Solid(P, f32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Draw {
    pub shape: Shape,
    pub role: Role,
    pub alpha: f32,
    pub width: f32,
    pub dash: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// One line of text. `at` is its anchor: the vertical middle, and left, centre or right by `align`.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub at: P,
    pub align: Align,
    pub text: String,
    pub size: f32,
    pub bold: bool,
    pub display: bool,
    pub role: Role,
    /// Sits on a patch of ground, so that lines under it do not cross it out.
    pub patch: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Module(String),
    Decision(String),
    Round(usize),
    Item(usize),
    Phase(usize),
}

/// A button's place. The words and the act stay in the snapshot.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FocusGeo {
    pub options: Vec<Rect>,
    pub input: Rect,
    pub hint_y: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub dots: Vec<Dot>,
    pub draws: Vec<Draw>,
    pub texts: Vec<Text>,
    pub hits: Vec<(Rect, Target)>,
    /// The way the runner takes along the longest unfinished chain.
    pub runner: Vec<P>,
    /// Where the open item's buttons go in You.
    pub buttons: Option<P>,
    pub focus: FocusGeo,
    /// Rounds that fit on one page.
    pub page: usize,
}

impl Layout {
    pub fn dot(&self, id: &str) -> Option<&Dot> {
        self.dots.iter().find(|d| d.id == id)
    }
    fn draw(&mut self, shape: Shape, role: Role, alpha: f32, width: f32) {
        self.draws.push(Draw { shape, role, alpha, width, dash: false });
    }
    fn dashed(&mut self, shape: Shape, role: Role) {
        self.draws.push(Draw { shape, role, alpha: 1., width: 1.5, dash: true });
    }
    fn text(&mut self, at: P, align: Align, text: impl Into<String>, size: f32, role: Role) {
        self.texts.push(Text { at, align, text: text.into(), size, bold: false, display: false, role, patch: false });
    }
    fn bold(&mut self, at: P, align: Align, text: impl Into<String>, size: f32, role: Role) {
        self.texts.push(Text { at, align, text: text.into(), size, bold: true, display: false, role, patch: false });
    }
    fn show(&mut self, id: &str, at: P, r: f32, ring: f32) {
        self.dots.push(Dot { id: id.into(), at, r, ring, shown: true });
    }
}

pub type Measure<'a> = &'a dyn Fn(&str, f32, bool) -> f32;

pub struct Scene<'a> {
    pub snap: &'a Snapshot,
    pub view: View,
    pub selected: Option<&'a str>,
    /// The phase shown wide in Course.
    pub phase: usize,
    /// Pages back from the newest round.
    pub page: usize,
    pub round: Option<usize>,
    /// The queue in the order the person sees it, and the open item.
    pub items: &'a [&'a Attention],
    pub item: usize,
    pub focus: Option<Focus<'a>>,
    /// There is a plan, but it could not be read.
    pub broken: bool,
    pub measure: Measure<'a>,
}

pub struct Focus<'a> {
    pub queue: &'a [String],
    pub ix: usize,
    /// True once this one is answered and its tasks are let go.
    pub released: bool,
}

pub fn layout(sc: &Scene, f: &Frame) -> Layout {
    let mut out = Layout::default();
    match sc.view {
        View::Course => course(sc, f, &mut out),
        View::Chain => chain(sc, f, &mut out),
        View::Map => map(sc, f, &mut out),
        View::Rounds => rounds(sc, f, &mut out),
        View::You => you(sc, f, &mut out),
        View::Focus => focus(sc, f, &mut out),
    }
    out
}

// ---- small parts ----

pub fn fit(text: &str, size: f32, bold: bool, w: f32, m: Measure) -> String {
    if m(text, size, bold) <= w {
        return text.into();
    }
    let mut s = text.to_string();
    while !s.is_empty() {
        s.pop();
        let t = format!("{}…", s.trim_end());
        if m(&t, size, bold) <= w {
            return t;
        }
    }
    String::new()
}

pub fn wrap(text: &str, size: f32, bold: bool, w: f32, lines: usize, m: Measure) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut words = text.split_whitespace().peekable();
    let mut line = String::new();
    while let Some(word) = words.next() {
        let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if line.is_empty() || m(&next, size, bold) <= w {
            line = next;
            continue;
        }
        if out.len() + 1 == lines {
            let rest: Vec<&str> = words.collect();
            line = format!("{next} {}", rest.join(" "));
            break;
        }
        out.push(std::mem::replace(&mut line, word.to_string()));
    }
    if !line.is_empty() {
        out.push(fit(&line, size, bold, w, m));
    }
    out
}

fn headline(out: &mut Layout, f: &Frame, sc: &Scene, text: &str, w: f32) {
    let size = [24., 22., 20., 18.].into_iter().find(|s| (sc.measure)(text, *s, true) <= w).unwrap_or(18.);
    out.texts.push(Text {
        at: p(f.field.x, 96.),
        align: Align::Left,
        text: fit(text, size, true, w, sc.measure),
        size,
        bold: true,
        display: true,
        role: Role::Ink,
        patch: false,
    });
}

fn count(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

pub fn radius(t: &TaskView, s: f32) -> f32 {
    let r = match t.task.size {
        Size::S => 5.,
        Size::M => 7.,
        Size::L => 9.,
    };
    (if t.standing == Standing::Later { r - 2. } else { r }) * s
}

fn standing_rank(s: Standing) -> u8 {
    match s {
        Standing::Done => 0,
        Standing::Review => 1,
        Standing::Doing => 2,
        Standing::Ready => 3,
        Standing::Blocked => 4,
        Standing::Later => 5,
    }
}

pub fn phase_of(snap: &Snapshot, t: &TaskView) -> usize {
    snap.phases.iter().position(|x| x.phase.id == t.task.phase).unwrap_or(0)
}

/// How a phase is named where there is only room for two letters.
fn short(snap: &Snapshot, i: usize) -> String {
    match snap.phases.get(i) {
        Some(x) if x.phase.id.chars().count() <= 4 => x.phase.id.clone(),
        _ => format!("P{}", i + 1),
    }
}

/// The place beside a dot where its title covers the least.
pub fn label_spot(at: P, reach: f32, w: f32, busy: &[Rect], bounds: Rect) -> (P, Align) {
    let h = 18.;
    let cx = at.x.clamp(bounds.x + w / 2., (bounds.right() - w / 2.).max(bounds.x + w / 2.));
    let spots = [
        (p(at.x + reach + 7., at.y), Align::Left),
        (p(cx, at.y - reach - 12.), Align::Center),
        (p(cx, at.y + reach + 12.), Align::Center),
        (p(at.x - reach - 7., at.y), Align::Right),
        (p(cx, at.y - reach - 32.), Align::Center),
        (p(cx, at.y + reach + 32.), Align::Center),
    ];
    let cost = |(q, a): &(P, Align)| {
        let r = text_rect(*q, *a, w, h);
        let out = w * h - r.overlap(&bounds);
        out * 4. + busy.iter().map(|b| r.overlap(b)).sum::<f32>()
    };
    let mut best = spots[0];
    let mut low = cost(&best);
    for s in &spots[1..] {
        let c = cost(s);
        if c < low - 1. {
            (best, low) = (*s, c);
        }
    }
    best
}

fn text_rect(at: P, align: Align, w: f32, h: f32) -> Rect {
    let x = match align {
        Align::Left => at.x,
        Align::Center => at.x - w / 2.,
        Align::Right => at.x - w,
    };
    Rect::new(x, at.y - h / 2., w, h)
}

/// What a label should not cover, apart from the dot it belongs to.
pub fn busy(out: &Layout, skip: &str, m: Measure) -> Vec<Rect> {
    let dots = out.dots.iter().filter(|d| d.shown && d.id != skip).map(|d| Rect::new(d.at.x - d.r, d.at.y - d.r, 2. * d.r, 2. * d.r));
    let texts = out.texts.iter().map(|t| text_rect(t.at, t.align, m(&t.text, t.size, t.bold), t.size * 1.2));
    dots.chain(texts).collect()
}

fn title_selected(sc: &Scene, out: &mut Layout, bounds: Rect) {
    let Some(t) = sc.selected.and_then(|id| sc.snap.task(id)) else { return };
    let Some(d) = out.dots.iter().find(|d| d.id == t.task.id && d.shown).cloned() else { return };
    let text = fit(&t.task.title, 15., true, bounds.w * 0.6, sc.measure);
    let w = (sc.measure)(&text, 15., true);
    let reach = d.r + d.ring + if t.needs_you { 5. } else { 2. };
    let (at, align) = label_spot(d.at, reach, w, &busy(out, &d.id, sc.measure), bounds);
    out.texts.push(Text { at, align, text, size: 15., bold: true, display: false, role: Role::Ink, patch: true });
}

/// Every task that has no place of its own in this perspective waits here, in plan order.
/// Returns the top of the strip.
fn strip(sc: &Scene, f: &Frame, out: &mut Layout) -> f32 {
    let placed: HashSet<String> = out.dots.iter().map(|d| d.id.clone()).collect();
    let mut rest: Vec<(usize, &TaskView)> =
        sc.snap.tasks.iter().filter(|t| !placed.contains(&t.task.id)).map(|t| (phase_of(sc.snap, t), t)).collect();
    rest.sort_by_key(|(i, t)| (*i, standing_rank(t.standing)));
    let k = f.s.clamp(0.9, 1.3);
    let (pitch, r) = (12. * k, 3. * k);
    let (x0, x1) = (f.field.x + r, f.field.right() - r);
    let flow = |list: &[(usize, &TaskView)]| {
        let (mut x, mut row, mut last) = (x0, 0usize, None);
        let mut at = vec![];
        for (i, _) in list {
            if last.is_some_and(|l| l != *i) {
                x += 12.;
            }
            last = Some(*i);
            if x > x1 {
                (x, row) = (x0, row + 1);
            }
            at.push((x, row));
            x += pitch;
        }
        at
    };
    let mut at = flow(&rest);
    let mut hidden = vec![];
    if at.last().is_some_and(|a| a.1 > 2) {
        // Too many for three rows: what is finished for good goes first.
        let open = sc.snap.phases.iter().position(|x| x.open).unwrap_or(0);
        let (gone, keep): (Vec<_>, Vec<_>) = rest.into_iter().partition(|(i, t)| *i < open && t.standing == Standing::Done && sc.selected != Some(&t.task.id));
        (hidden, rest) = (gone, keep);
        at = flow(&rest);
        // Whatever has to go, the selected dot stays.
        if let Some(i) = rest.iter().position(|(_, t)| sc.selected == Some(&t.task.id)).filter(|i| at[*i].1 > 2) {
            let me = rest.remove(i);
            rest.insert(0, me);
            at = flow(&rest);
        }
    }
    let rows = at.last().map_or(1, |a| a.1 + 1).min(3);
    let y = |row: usize| f.field.bottom() - r - (rows - 1 - row) as f32 * pitch;
    let mut over = hidden.len();
    for ((_, t), (x, row)) in rest.iter().zip(&at) {
        let shown = *row < rows;
        over += !shown as usize;
        out.dots.push(Dot { id: t.task.id.clone(), at: p(*x, y((*row).min(rows - 1))), r, ring: 1.5, shown });
    }
    if let Some((x, _)) = at.last().filter(|_| rows == 1 && !placed.is_empty()) {
        let label = "the rest of the plan";
        if x + 20. + (sc.measure)(label, 13., false) < f.field.right() {
            out.text(p(x + 16., y(0)), Align::Left, label, 13., Role::Dim);
        }
    }
    for (_, t) in hidden {
        out.dots.push(Dot { id: t.task.id.clone(), at: p(x0, y(0)), r, ring: 2., shown: false });
    }
    let top = y(0) - r;
    if over > 0 {
        out.text(p(f.field.x, top - 14.), Align::Left, format!("+{over} more"), 13., Role::Dim);
    }
    top
}

fn chevron(tip: P, len: f32, tilt: f32) -> Shape {
    let (sin, cos) = tilt.sin_cos();
    let turn = |x: f32, y: f32| p(tip.x + x * cos - y * sin, tip.y + x * sin + y * cos);
    Shape::Poly(vec![turn(0., 0.), turn(-len, -len * 0.58), turn(-len * 0.68, 0.), turn(-len, len * 0.58)])
}

// ---- 1 Course ----

fn course(sc: &Scene, f: &Frame, out: &mut Layout) {
    let (snap, fl, s) = (sc.snap, f.field, f.s);
    let n = snap.phases.len().max(1);
    let open = sc.phase.min(n - 1);

    // Columns: every phase, or far ones merged when there are many.
    let mut cols: Vec<(usize, usize)> = vec![];
    if n <= 9 {
        cols.extend((0..n).map(|i| (i, i)));
    } else {
        let (a, b) = (open.saturating_sub(3), (open + 3).min(n - 1));
        if a > 0 {
            cols.push((0, a - 1));
        }
        cols.extend((a..=b).map(|i| (i, i)));
        if b + 1 < n {
            cols.push((b + 1, n - 1));
        }
    }
    let side = if cols.len() > 1 { (64. * s).min(fl.w * 0.45 / (cols.len() - 1) as f32) } else { 0. };
    let wide = fl.w - side * (cols.len() - 1) as f32;
    let mut x = fl.x;
    let spans: Vec<((usize, usize), f32, f32)> = cols
        .iter()
        .map(|c| {
            let w = if *c == (open, open) { wide } else { side };
            x += w;
            (*c, x - w, w)
        })
        .collect();
    let (_, ox, ow) = *spans.iter().find(|c| c.0 == (open, open)).unwrap_or(&spans[0]);
    let gate_x = ox + ow - 10.;

    // Work that is moving stands in a stack, one under the other, with room for a title beside each.
    let sub = (ow - 16.) / 5.;
    let held = |w: Weight, i: usize| snap.tasks.iter().filter(|t| t.task.weight == w && phase_of(snap, t) == open && column(t.standing) == i).count();
    let air = 34. * s;
    let per_row = (((sub - 6.) / air) as usize).max(1);
    let stacked = |w: Weight, i: usize| (1..4).contains(&i) && held(w, i) <= if w == Weight::Core { 9 } else { 3 };
    let rows = |w: Weight| (0..5).map(|i| if stacked(w, i) { held(w, i) } else { held(w, i).div_ceil(per_row) }).max().unwrap_or(0).max(1);
    // Few tasks: each dot gets more air and more body.
    let sparse = rows(Weight::Core) <= 9 && rows(Weight::Support) <= 3 && rows(Weight::Polish) <= 3;
    let (pitch, body) = if sparse { (air, 1.25) } else { (22. * s, 1.) };

    // The side lanes take what they need, up to their share. The core lane gets the rest, its line in the middle.
    let most = |w: Weight| {
        let small = snap.phases.iter().enumerate().filter(|(i, _)| *i != open).map(|(i, _)| {
            snap.tasks.iter().filter(|t| t.task.weight == w && phase_of(snap, t) == i).count().div_ceil((((side - 8.) / (10. * s.clamp(0.9, 1.3))) as usize).max(1)) as f32 * 10. * s.clamp(0.9, 1.3)
        });
        (rows(w) as f32 * pitch).max(small.fold(0., f32::max)) + 34.
    };
    let support = most(Weight::Support).min(fl.h * 0.3);
    let polish = most(Weight::Polish).min(fl.h * 0.2);
    let core = fl.h - support - polish;
    let line_y = fl.y + core / 2.;
    let lanes = [
        (Weight::Core, "core", fl.y, core),
        (Weight::Support, "support", fl.y + core, support),
        (Weight::Polish, "polish", fl.y + core + support, polish),
    ];

    // Ground: lanes, line, gate.
    for (i, (_, name, y, _)) in lanes.iter().enumerate() {
        if i > 0 {
            out.draw(Shape::Line(p(fl.x, *y), p(fl.right(), *y)), Role::Line, 1., 1.);
        }
        out.text(p(fl.x, y + if i == 0 { 18. } else { 14. }), Align::Left, *name, 13., Role::Dim);
    }
    let shippable = snap.phases.get(open).is_some_and(|x| x.core_total > 0 && x.core_done == x.core_total);
    out.draw(Shape::Line(p(fl.x, line_y), p(gate_x - 10., line_y)), Role::Straw, 0.4, 2.);
    out.draw(chevron(p(gate_x - 2., line_y), 10. * s.max(1.), 0.), Role::Straw, if shippable { 1. } else { 0.6 }, 0.);
    out.draw(Shape::Line(p(gate_x, fl.y), p(gate_x, fl.y + core)), Role::Straw, if shippable { 1. } else { 0.6 }, 2.);

    // The headline and what the phase promises.
    if snap.tasks.is_empty() {
        let line = if sc.broken { "The plan could not be read. The reason is below." } else { "No plan yet. Press t and say what you want built." };
        headline(out, f, sc, line, fl.w);
    } else if let Some(ph) = snap.phases.get(open) {
        let left = ph.core_total - ph.core_done;
        let note = if ph.shipped { "Shipped".to_string() } else { format!("{left} core to ship") };
        let nw = (sc.measure)(&note, 15., false);
        headline(out, f, sc, &ph.phase.name, fl.w - nw - 24.);
        out.text(p(fl.right(), 97.), Align::Right, note, 15., Role::Mist);
        out.text(p(fl.x, 121.), Align::Left, fit(&ph.phase.promise, 15., false, fl.w, sc.measure), 15., Role::Mist);
    }

    for (i, name) in ["waiting", "ready", "doing", "review", "done"].iter().enumerate() {
        out.text(p(ox + 12. + i as f32 * sub, 145.), Align::Left, *name, 13., Role::Dim);
    }
    for ((a, b), x, w) in &spans {
        if (*a, *b) != (open, open) {
            let name = if a == b { short(snap, *a) } else { format!("{} to {}", short(snap, *a), short(snap, *b)) };
            out.text(p(*x + 2., 145.), Align::Left, fit(&name, 13., false, *w, sc.measure), 13., Role::Dim);
            out.hits.push((Rect::new(*x, 134., *w, fl.bottom() - 134.), Target::Phase(if *b < open { *b } else { *a })));
        }
    }

    if snap.tasks.is_empty() {
        if !sc.broken {
            examples(p(ox, line_y), sub, s, out);
        }
        return;
    }

    // The dots.
    let on_chain: HashMap<&str, usize> = snap.critical.iter().enumerate().map(|(i, t)| (t.as_str(), i)).collect();
    let place = |cell: Rect, core: bool, list: &[&TaskView], small: bool, stack: bool, out: &mut Layout| {
        let roomy = !small;
        let k = s.clamp(0.9, 1.3);
        let slots = |pitch: f32, stack: bool| -> Vec<P> {
            let cols = if stack { 1 } else { ((cell.w / pitch) as usize).max(1) };
            let xs = |c: usize| cell.x + pitch / 2. + c as f32 * pitch;
            let mut v = vec![];
            if core {
                let half = cell.h / 2. - pitch / 2.;
                let rows = (half / pitch) as i32;
                let mid = cell.y + cell.h / 2.;
                for step in 0..=rows {
                    for y in if step == 0 { vec![0] } else { vec![-step, step] } {
                        v.extend((0..cols).map(|c| p(xs(c), mid + y as f32 * pitch)));
                    }
                }
            } else {
                let rows = (cell.h / pitch) as usize;
                for r in 0..rows {
                    v.extend((0..cols).map(|c| p(xs(c), cell.y + pitch / 2. + r as f32 * pitch)));
                }
            }
            v
        };
        let (mut at, mut cap, mut ring) = if roomy { (slots(pitch, stack), f32::MAX, 4. * s.min(1.1)) } else { (slots(10. * k, false), 3. * k, 2.) };
        if stack && list.len() > at.len() {
            at = slots(pitch, false);
        }
        if roomy && list.len() > at.len() {
            (at, cap, ring) = (slots(14. * s, false), 5. * s, 2.);
        }
        // The last place says how many did not fit.
        let room = if list.len() > at.len() { at.len().saturating_sub(if roomy { 3 } else { 0 }) } else { list.len() };
        let mut list = list.to_vec();
        if let Some(i) = list.iter().position(|t| sc.selected == Some(&t.task.id)).filter(|i| *i >= room) {
            list.swap(0, i);
        }
        for (i, t) in list.iter().enumerate() {
            let spot = at.get(i.min(room.saturating_sub(1))).copied().unwrap_or(p(cell.x + 5., cell.y + 5.));
            out.dots.push(Dot { id: t.task.id.clone(), at: spot, r: (radius(t, s) * if roomy { body } else { 1. }).min(cap), ring, shown: i < room });
        }
        if room < list.len() && roomy {
            out.text(p(at[room].x - 6., at[room].y), Align::Left, format!("+{}", list.len() - room), 13., Role::Dim);
        }
    };
    for (weight, _, ly, lh) in lanes {
        let is_core = weight == Weight::Core;
        let head = 24.;
        for ((a, b), x, w) in &spans {
            let mut mine: Vec<&TaskView> = snap
                .tasks
                .iter()
                .filter(|t| t.task.weight == weight && (*a..=*b).contains(&phase_of(snap, t)))
                .collect();
            // What needs the person sits closest to the line.
            mine.sort_by_key(|t| (standing_rank(t.standing), !t.needs_you, on_chain.get(t.task.id.as_str()).copied().unwrap_or(usize::MAX)));
            let cell = |x: f32, w: f32| if is_core { Rect::new(x, ly + 26., w, lh - 52.) } else { Rect::new(x, ly + head, w, lh - head - 2.) };
            if (*a, *b) != (open, open) {
                place(cell(*x, *w - 8.), is_core, &mine, true, false, out);
                continue;
            }
            for i in 0..5 {
                let list: Vec<&TaskView> = mine
                    .iter()
                    .filter(|t| {
                        i == column(t.standing)
                    })
                    .copied()
                    .collect();
                place(cell(ox + 8. + i as f32 * sub, sub - 6.), is_core, &list, false, stacked(weight, i), out);
            }
        }
    }
    course_titles(sc, out, fl, open, [p(gate_x, fl.y), p(gate_x, fl.y + core)], &[fl.y + core, fl.y + core + support]);
}

/// Titles in Course, most telling first: the selected dot, then what needs the person, what is being worked on,
/// what is in review, what is ready. One that would touch anything is left out. A crowded phase goes quiet by itself.
fn course_titles(sc: &Scene, out: &mut Layout, fl: Rect, open: usize, gate: [P; 2], dividers: &[f32]) {
    let m = sc.measure;
    let mut taken: Vec<(String, Rect)> = vec![];
    for d in out.dots.iter().filter(|d| d.shown) {
        let ringed = sc.selected == Some(&d.id) || sc.snap.task(&d.id).is_some_and(|t| t.needs_you);
        let r = d.r + if ringed { d.ring + 1. } else { 1. };
        taken.push((d.id.clone(), Rect::new(d.at.x - r, d.at.y - r, 2. * r, 2. * r)));
    }
    let mut walls: Vec<Rect> = out.texts.iter().map(|t| text_rect(t.at, t.align, m(&t.text, t.size, t.bold), t.size * 1.2)).collect();
    walls.push(Rect::new(gate[0].x - 14., gate[0].y, 18., gate[1].y - gate[0].y));
    walls.extend(dividers.iter().map(|y| Rect::new(fl.x, y - 1., fl.w, 2.)));

    let mut list: Vec<(u8, &TaskView)> = sc
        .snap
        .tasks
        .iter()
        .filter_map(|t| {
            let mine = phase_of(sc.snap, t) == open;
            let rank = match t.standing {
                _ if sc.selected == Some(&t.task.id) => 0,
                _ if t.needs_you => 1,
                Standing::Doing if mine => 2,
                Standing::Review if mine => 3,
                Standing::Ready if mine => 4,
                _ => return None,
            };
            Some((rank, t))
        })
        .collect();
    list.sort_by_key(|x| x.0);
    for (rank, t) in list {
        let Some(d) = out.dots.iter().find(|d| d.id == t.task.id && d.shown).cloned() else { continue };
        let picked = rank == 0;
        let (size, role) = if picked { (15., Role::Ink) } else { (13., Role::Mist) };
        let reach = d.r + if picked || t.needs_you { d.ring + 1. } else { 0. } + if picked && t.needs_you { 3.5 } else { 0. };
        let spot = [32, 22, 16].into_iter().skip(!picked as usize).find_map(|chars| {
            let text = clip(&t.task.title, chars);
            let w = m(&text, size, picked);
            let cx = at_least(d.at.x, fl.x + w / 2., fl.right() - w / 2.);
            // Words above and below line up with the dot's left side where they can.
            let side = |x: f32| at_least(x, fl.x, fl.right() - w) + w / 2.;
            let lift = reach + 5. + size * 0.6;
            let spots = [
                (p(d.at.x + reach + 7., d.at.y), Align::Left),
                (p(cx, d.at.y - lift), Align::Center),
                (p(cx, d.at.y + lift), Align::Center),
                (p(d.at.x - reach - 7., d.at.y), Align::Right),
                (p(side(d.at.x - d.r), d.at.y - lift), Align::Center),
                (p(side(d.at.x - d.r), d.at.y + lift), Align::Center),
                (p(side(d.at.x + d.r - w), d.at.y - lift), Align::Center),
                (p(side(d.at.x + d.r - w), d.at.y + lift), Align::Center),
            ];
            // The selected dot may sit in a crowd. Its title then stands clear of it, right above or below.
            let far = (1..40).filter(|_| picked).flat_map(|k| {
                let y = lift + k as f32 * 10.;
                [(p(cx, d.at.y - y), Align::Center), (p(cx, d.at.y + y), Align::Center)]
            });
            let (at, align) = spots.into_iter().chain(far).find(|(q, a)| {
                let r = text_rect(*q, *a, w, size * 1.25);
                let r = Rect::new(r.x - 3., r.y, r.w + 6., r.h);
                let inside = r.x >= fl.x - 4. && r.right() <= fl.right() + 4. && r.y >= fl.y && r.bottom() <= fl.bottom() + 8.;
                inside && taken.iter().all(|(id, b)| *id == t.task.id || r.overlap(b) == 0.) && walls.iter().all(|b| r.overlap(b) == 0.)
            })?;
            Some((at, align, text, w))
        });
        if let Some((at, align, text, w)) = spot {
            walls.push(text_rect(at, align, w, size * 1.25));
            out.texts.push(Text { at, align, text, size, bold: picked, display: false, role, patch: true });
        }
    }
}

fn at_least(x: f32, lo: f32, hi: f32) -> f32 {
    x.min(hi).max(lo)
}

fn clip(text: &str, chars: usize) -> String {
    if text.chars().count() <= chars {
        return text.into();
    }
    let cut: String = text.chars().take(chars - 1).collect();
    format!("{}…", cut.trim_end())
}

/// The sub-column of the open phase a task stands in.
fn column(s: Standing) -> usize {
    match s {
        Standing::Later | Standing::Blocked => 0,
        Standing::Ready => 1,
        Standing::Doing => 2,
        Standing::Review => 3,
        Standing::Done => 4,
    }
}

/// The whole tutorial: three dots on the line. Also shown under `?`.
pub fn examples(at: P, sub: f32, s: f32, out: &mut Layout) {
    let r = 7. * s;
    let x = |i: f32| at.x + 12. + i * sub + r;
    let spots = [
        (x(0.2), Role::Straw, "A dot is a task.", -26. * s),
        (x(1.6), Role::Straw, "It moves right as it gets done.", 26. * s),
        (x(3.1), Role::Person, "Orange means it needs you.", -26. * s),
    ];
    for (i, (x, role, text, dy)) in spots.into_iter().enumerate() {
        let c = p(x, at.y);
        if i == 0 {
            out.draw(Shape::Solid(c, r), Role::Ground, 1., 0.);
            out.draw(Shape::Circle(c, r), role, 1., 1.5);
        } else {
            out.draw(Shape::Solid(c, r), role, 1., 0.);
        }
        out.text(p(x - r, at.y + dy), Align::Left, text, 15., Role::Ink);
    }
}

// ---- 2 Chain ----

/// Tasks within two steps of `id`, by step: needs of needs, needs, unlocks, what those unlock.
/// Also how many lie further back and further on.
pub fn neighbours<'a>(snap: &'a Snapshot, id: &str) -> ([Vec<&'a TaskView>; 4], usize, usize) {
    let mut seen: HashSet<&str> = HashSet::from_iter(snap.task(id).map(|t| t.task.id.as_str()));
    let mut walk = |from: &[&'a TaskView], back: bool| -> Vec<&'a TaskView> {
        let mut v = vec![];
        for t in from {
            for n in if back { &t.task.needs } else { &t.unlocks } {
                if let Some(t) = snap.task(n)
                    && seen.insert(&t.task.id)
                {
                    v.push(t);
                }
            }
        }
        v
    };
    let me: Vec<&TaskView> = snap.task(id).into_iter().collect();
    let needs = walk(&me, true);
    let unlocks = walk(&me, false);
    let needs2 = walk(&needs, true);
    let unlocks2 = walk(&unlocks, false);
    let mut far = |mut layer: Vec<&'a TaskView>, back: bool| {
        let mut n = 0;
        loop {
            layer = walk(&layer, back);
            if layer.is_empty() {
                return n;
            }
            n += layer.len();
        }
    };
    let back = far(needs2.clone(), true);
    let on = far(unlocks2.clone(), false);
    ([needs2, needs, unlocks, unlocks2], back, on)
}

enum Node<'a> {
    Task(&'a TaskView),
    Ask(&'a DecisionView),
}

impl<'a> Node<'a> {
    fn id(&self) -> &'a str {
        match self {
            Node::Task(t) => &t.task.id,
            Node::Ask(d) => &d.decision.id,
        }
    }
}

fn chain<'a>(sc: &Scene<'a>, f: &Frame, out: &mut Layout) {
    let (snap, fl, s) = (sc.snap, f.field, f.s);
    let Some(me) = sc.selected.and_then(|id| snap.task(id)) else {
        headline(out, f, sc, "Nothing depends on anything yet.", fl.w);
        strip(sc, f, out);
        return;
    };
    let any = snap.tasks.iter().any(|t| !t.task.needs.is_empty()) || snap.decisions.iter().any(|d| !d.decision.holds.is_empty());
    let holding: Vec<_> = snap.decisions.iter().filter(|d| !d.answered && d.decision.holds.contains(&me.task.id)).collect();
    let (near, back, on) = neighbours(snap, &me.task.id);

    let title = me.task.title.as_str();
    let open_needs = near[1].iter().filter(|t| t.standing != Standing::Done).count();
    let waits: Vec<String> = [(open_needs, "task"), (holding.len(), "decision")].iter().filter(|x| x.0 > 0).map(|x| count(x.0, x.1)).collect();
    let direct = near[2].iter().filter(|t| t.standing != Standing::Done).count();
    let more = me.unlocks_all.saturating_sub(direct);
    let first = if me.standing == Standing::Done {
        format!("{title} is done.")
    } else if waits.is_empty() {
        format!("{title} waits on nothing.")
    } else {
        format!("{title} waits on {}.", waits.join(" and "))
    };
    let then = match (direct, more) {
        (0, _) => "Nothing waits for it.".to_string(),
        (d, 0) => format!("It unlocks {}.", count(d, "task")),
        (d, m) => format!("It unlocks {}, then {m} more.", count(d, "task")),
    };
    let line = if any { format!("{first} {then}") } else { "Nothing depends on anything yet.".into() };
    headline(out, f, sc, &line, fl.w);

    // Columns. On a narrow field the outer two keep their dots and lose their titles.
    let tight = fl.w < 720.;
    let share = if tight { [0.05, 0.31, 0.3, 0.27, 0.07] } else { [0.18, 0.205, 0.24, 0.195, 0.18] };
    // A column with nothing in it lends most of its width to the others.
    let full = [!near[0].is_empty(), !near[1].is_empty() || !holding.is_empty(), true, !near[2].is_empty(), !near[3].is_empty()];
    let share: Vec<f32> = share.iter().zip(full).map(|(w, full)| if full { *w } else { w * 0.35 }).collect();
    let all: f32 = share.iter().sum();
    let mut x = fl.x + 8.;
    let cols: Vec<(f32, f32)> = share
        .iter()
        .map(|w| {
            let w = w / all * (fl.w - 8.);
            x += w;
            (x - w, w)
        })
        .collect();
    let (top, bottom) = (fl.y + 28., fl.bottom() - 64.);
    let mid = (top + bottom) / 2.;
    // Few neighbours sit further apart, with room for two lines each.
    let longest = near.iter().map(|c| c.len()).max().unwrap_or(0).max(near[1].len() + holding.len()).max(1) as f32;
    let pitch = ((bottom - top) / longest).clamp(36. * s.clamp(0.9, 1.25), 64. * s.max(1.));
    let rows = (((bottom - top) / pitch) as usize).clamp(1, 12);

    let mut start: HashMap<&'a str, (P, f32)> = HashMap::new(); // left edge, right edge of its title
    // Links run straight past every title in their column before they turn.
    let mut turn: HashMap<&'a str, f32> = HashMap::new();
    let mut put = |col: usize, list: Vec<Node<'a>>, out: &mut Layout| {
        let shown = if list.len() > rows { rows - 1 } else { list.len() };
        let lines = shown + (list.len() > shown) as usize;
        let y0 = mid - (lines as f32 - 1.) * pitch / 2.;
        for (i, node) in list.iter().take(shown).enumerate() {
            let (cx, w) = cols[col];
            let (id, text, r) = match node {
                Node::Task(t) => (t.task.id.as_str(), t.task.title.as_str(), radius(t, s)),
                Node::Ask(d) => (d.decision.id.as_str(), d.decision.question.as_str(), 7. * s),
            };
            let at = p(cx + 9. * s, y0 + i as f32 * pitch);
            let big = col == 2;
            let size = if big { 15. } else { 13. };
            let tx = at.x + 9. * s + if big { 12. } else { 8. };
            let label = if tight && (col == 0 || col == 4) { vec![] } else { wrap(text, size, big, cx + w - tx - 26., (pitch / 20.).clamp(1., 3.) as usize, sc.measure) };
            let wide = label.iter().map(|l| (sc.measure)(l, size, big)).fold(0., f32::max);
            let end = if label.is_empty() { at.x + r + 6. } else { tx + wide + 8. };
            let line = |i: usize| at.y + (i as f32 - (label.len() as f32 - 1.) / 2.) * size * 1.25;
            match node {
                Node::Task(t) => {
                    out.show(id, at, r, 4. * s.min(1.1));
                    let role = if big { Role::Ink } else if t.standing == Standing::Done { Role::Dim } else { Role::Mist };
                    for (i, l) in label.iter().enumerate() {
                        out.texts.push(Text { at: p(tx, line(i)), align: Align::Left, text: l.clone(), size, bold: big, display: false, role, patch: false });
                    }
                }
                Node::Ask(_) => {
                    out.draw(Shape::Solid(at, r), Role::Person, 1., 0.);
                    for (i, l) in label.iter().enumerate() {
                        out.text(p(tx, line(i)), Align::Left, l, size, Role::Ink);
                    }
                    out.hits.push((Rect::new(at.x - 12., at.y - 14., end - at.x + 12., 28.), Target::Decision(id.into())));
                }
            }
            start.insert(id, (p(at.x - r - 5., at.y), end));
        }
        let edge = list.iter().take(shown).filter_map(|n| start.get(n.id())).map(|s| s.1).fold(0., f32::max);
        turn.extend(list.iter().take(shown).map(|n| (n.id(), edge)));
        if lines > shown {
            out.text(p(cols[col].0, y0 + shown as f32 * pitch), Align::Left, format!("+{} more", list.len() - shown), 13., Role::Dim);
        }
    };
    let tasks = |v: &[&'a TaskView]| v.iter().map(|t| Node::Task(t)).collect::<Vec<_>>();
    let mut needs = tasks(&near[1]);
    needs.extend(holding.iter().map(|d| Node::Ask(d)));
    put(2, vec![Node::Task(me)], out);
    put(1, needs, out);
    put(3, tasks(&near[2]), out);
    put(0, tasks(&near[0]), out);
    put(4, tasks(&near[3]), out);

    // Links between neighbouring columns, only among what is on screen.
    let critical: HashSet<(&str, &str)> = snap.critical.windows(2).map(|w| (w[0].as_str(), w[1].as_str())).collect();
    let mut chain_links: HashMap<&str, (P, P)> = HashMap::new();
    let mut links = vec![];
    for t in near.iter().flatten().chain([&me]) {
        let Some((to, _)) = start.get(t.task.id.as_str()).copied() else { continue };
        for n in &t.task.needs {
            let Some((from, end)) = start.get(n.as_str()).copied() else { continue };
            // Neighbours in one column can need each other too. Such a link would only cross the names.
            if from.x + 60. > to.x {
                continue;
            }
            let a = p(turn[n.as_str()], from.y);
            let lead = Shape::Line(p(end, from.y), a);
            let done = snap.task(n).is_some_and(|x| x.standing == Standing::Done);
            let on = critical.contains(&(n.as_str(), t.task.id.as_str()));
            if on {
                chain_links.insert(snap.task(n).map_or("", |x| x.task.id.as_str()), (a, to));
            }
            let (role, alpha, dash) = match (on, done) {
                (true, _) => (Role::Straw, 1., false),
                (_, true) => (Role::Settled, 0.8, false),
                _ => (Role::Mist, 0.8, true),
            };
            links.extend([lead, Shape::Curve(a, to)].map(|shape| Draw { shape, role, alpha, width: 1.5, dash }));
        }
    }
    links.sort_by_key(|l| l.role == Role::Straw);
    for l in links {
        out.draws.push(l);
    }
    if let Some((to, _)) = start.get(me.task.id.as_str()).copied() {
        for d in &holding {
            if let Some((from, end)) = start.get(d.decision.id.as_str()) {
                let a = p(turn[d.decision.id.as_str()], from.y);
                out.dashed(Shape::Line(p(*end, from.y), a), Role::Person);
                out.dashed(Shape::Curve(a, to), Role::Person);
            }
        }
    }
    for id in &snap.critical {
        if let Some((a, b)) = chain_links.get(id.as_str()) {
            out.runner.extend((0..=16).map(|i| on_curve(*a, *b, i as f32 / 16.)));
        }
    }

    if back > 0 {
        out.text(p(fl.x, 145.), Align::Left, format!("◂ {back} further back"), 13., Role::Dim);
    }
    if on > 0 {
        out.text(p(fl.right(), 145.), Align::Right, format!("{on} further on ▸"), 13., Role::Dim);
    }
    strip(sc, f, out);
}

pub fn curve_reach(a: P, b: P) -> f32 {
    ((b.x - a.x) * 0.6).clamp(12., 60.)
}

pub fn on_curve(a: P, b: P, t: f32) -> P {
    let k = curve_reach(a, b);
    let (c, d) = (p(a.x + k, a.y), p(b.x - k, b.y));
    let u = 1. - t;
    let mix = |a: f32, c: f32, d: f32, b: f32| u * u * u * a + 3. * u * u * t * c + 3. * u * t * t * d + t * t * t * b;
    p(mix(a.x, c.x, d.x, b.x), mix(a.y, c.y, d.y, b.y))
}

// ---- 3 Map ----

fn map(sc: &Scene, f: &Frame, out: &mut Layout) {
    let (snap, fl, s) = (sc.snap, f.field, f.s);
    if snap.modules.is_empty() {
        headline(out, f, sc, "No modules yet. They appear when the plan names them.", fl.w);
        strip(sc, f, out);
        title_selected(sc, out, fl);
        return;
    }
    let mut landing: Vec<_> = snap.modules.iter().filter(|m| m.recent_rounds > 0).collect();
    landing.sort_by_key(|m| std::cmp::Reverse(m.recent_rounds));
    let names: Vec<&str> = landing.iter().take(2).map(|m| m.module.name.as_str()).collect();
    let tail = if names.is_empty() { "No work has landed yet.".into() } else { format!("Work is landing in {}.", names.join(" and ")) };
    headline(out, f, sc, &format!("{}. {tail}", count(snap.modules.len(), "module")), fl.w);

    let loose = snap.tasks.iter().any(|t| snap.module(&t.task.module).is_none());
    let floor = if loose { strip_reserve(snap, f) } else { fl.bottom() };
    let picked = sc.selected.and_then(|id| snap.task(id)).map(|t| t.task.module.as_str()).unwrap_or("");
    let near: HashSet<&str> = snap
        .module(picked)
        .map(|m| m.module.needs.iter().chain(&m.needed_by).map(|x| x.as_str()).chain([picked]).collect())
        .unwrap_or_default();
    let many = snap.modules.len() > 16;

    // Columns by depth. A deep column splits into two staggered ones.
    let deepest = snap.modules.iter().map(|m| m.depth).max().unwrap_or(0);
    let mut cols: Vec<(Vec<&be9_core::ModuleView>, bool)> = vec![];
    for d in 0..=deepest {
        let mut v: Vec<_> = snap.modules.iter().filter(|m| m.depth == d).collect();
        v.sort_by(|a, b| a.module.name.cmp(&b.module.name));
        let limit = if fl.h < 460. { 4 } else { 5 };
        if v.len() > limit {
            let (a, b): (Vec<_>, Vec<_>) = v.into_iter().enumerate().partition(|(i, _)| i % 2 == 0);
            cols.push((a.into_iter().map(|x| x.1).collect(), false));
            cols.push((b.into_iter().map(|x| x.1).collect(), true));
        } else if !v.is_empty() {
            cols.push((v, false));
        }
    }
    let slot_w = fl.w / cols.len() as f32;
    let names: HashMap<&str, Vec<String>> = snap
        .modules
        .iter()
        .map(|m| (m.module.id.as_str(), wrap(&m.module.name, 15., m.module.id == picked, slot_w - 12., 2, sc.measure)))
        .collect();
    let words = if names.values().any(|n| n.len() > 1) { 62. } else { 44. };
    let mut pods: HashMap<&str, (P, f32)> = HashMap::new();
    for (c, (list, stagger)) in cols.iter().enumerate() {
        let slot_h = (floor - fl.y) / (list.len() as f32 + if *stagger { 0.5 } else { 0. });
        for (i, m) in list.iter().enumerate() {
            let small = many && !near.contains(m.module.id.as_str());
            let n = m.tasks.len() as f32;
            let want = if small { 28. * s } else { (28. + 4. * n.sqrt()).clamp(36., 84.) * s * 1.1 };
            let r = want.min(slot_w * 0.42).min((slot_h - words) / 2. - 4.).max(14.);
            let cy = fl.y + (i as f32 + 0.5 + if *stagger { 0.5 } else { 0. }) * slot_h - words / 2.;
            let c = p(fl.x + (c as f32 + 0.5) * slot_w, cy);
            pods.insert(&m.module.id, (c, r));
        }
    }

    // Links under the pods, the selected pod's on top of the others.
    let mut links = vec![];
    for m in &snap.modules {
        for n in &m.module.needs {
            if let (Some((a, ar)), Some((b, br))) = (pods.get(n.as_str()), pods.get(m.module.id.as_str())) {
                links.push((m.module.id == picked || n == picked, *a, *ar, *b, *br));
            }
        }
    }
    links.sort_by_key(|l| l.0);
    for (mine, a, ar, b, br) in links {
        // Out of the right side, into the left: work flows one way, and names stay clear.
        let (from, to) = (p(a.x + ar + 5., a.y), p(b.x - br - 7., b.y));
        let (role, alpha) = if mine { (Role::Mist, 1.) } else { (Role::Line, 1.) };
        out.draw(Shape::Curve(from, p(to.x - 6., to.y)), role, alpha, 1.5);
        out.draw(chevron(to, 8., 0.), role, alpha, 0.);
    }

    let landed: usize = snap.modules.iter().map(|m| m.recent_rounds).sum();
    for m in &snap.modules {
        let (c, r) = pods[m.module.id.as_str()];
        let mine = m.module.id == picked;
        let share = m.recent_rounds as f32 / landed.max(1) as f32;
        out.draw(Shape::Solid(c, r), Role::Ground, 1., 0.);
        if m.recent_rounds > 0 {
            out.draw(Shape::Circle(c, r), Role::Straw, 0.9, 1.5 + 2.5 * share);
        } else {
            out.draw(Shape::Circle(c, r), if mine { Role::Mist } else { Role::Line }, 1., 1.5);
        }
        let ny = c.y + r + 15.;
        for (i, l) in names[m.module.id.as_str()].iter().enumerate() {
            let at = p(c.x, ny + i as f32 * 18.);
            out.texts.push(Text { at, align: Align::Center, text: l.clone(), size: 15., bold: mine, display: false, role: Role::Ink, patch: true });
        }
        let ny = ny + (names[m.module.id.as_str()].len() as f32 - 1.) * 18.;
        if mine && !m.module.job.is_empty() {
            let (jw, x) = (fl.w.min(340.), c.x);
            let job = fit(&m.module.job, 13., false, jw, sc.measure);
            let half = (sc.measure)(&job, 13., false) / 2.;
            let x = x.clamp(fl.x + half, (fl.right() - half).max(fl.x + half));
            // The Card has it too, so on a crowded map it gives way.
            let place = text_rect(p(x, ny + 19.), Align::Center, 2. * half, 18.);
            let crowded = pods.iter().any(|(id, (c, r))| *id != picked && place.overlap(&Rect::new(c.x - r, c.y - r, 2. * r, 2. * r + 24.)) > 0.);
            if !crowded {
                out.texts.push(Text { at: p(x, ny + 19.), align: Align::Center, text: job, size: 13., bold: false, display: false, role: Role::Mist, patch: true });
            }
        }
        out.hits.push((Rect::new(c.x - r, c.y - r, 2. * r, 2. * r + 28.), Target::Module(m.module.id.clone())));

        // A sunflower: finished work fills the pod from its centre.
        let n = m.tasks.len();
        if many && !near.contains(m.module.id.as_str()) {
            for t in &m.tasks {
                out.dots.push(Dot { id: t.clone(), at: c, r: 3., ring: 2., shown: false });
            }
            out.text(c, Align::Center, format!("{}/{n}", m.done), 13., Role::Dim);
            continue;
        }
        let step = ((r - 9.) / ((n.max(1) as f32 - 1.).sqrt() + 0.45)).min(18. * s);
        let dr = (step * 0.42).min(6.5 * s);
        let seed = |i: usize| {
            let (dist, turn) = (step * (i as f32).sqrt(), (i as f32 * 137.508).to_radians());
            p(dist * turn.cos(), dist * turn.sin())
        };
        // A handful of seeds leans to one side, so the whole is centred.
        let (mx, my) = (0..n).map(seed).fold((0., 0.), |m, q| (m.0 + q.x / n as f32, m.1 + q.y / n as f32));
        for (i, t) in m.tasks.iter().enumerate() {
            let q = seed(i);
            out.show(t, p(c.x + q.x - mx, c.y + q.y - my), dr, (step * 0.5 - dr + 1.5).clamp(1.5, 3.5));
        }
    }
    if loose {
        strip(sc, f, out);
    }
}

fn strip_reserve(_: &Snapshot, f: &Frame) -> f32 {
    f.field.bottom() - 40.
}

// ---- 4 Rounds ----

pub struct Lane<'a> {
    pub session: &'a str,
    pub tool: &'a str,
    pub task: Option<&'a str>,
    pub state: SessionState,
    pub last: i64,
}

/// Sessions seen now, then ones only the log remembers.
pub fn lanes(snap: &Snapshot) -> Vec<Lane<'_>> {
    let mut out: Vec<Lane> = snap
        .sessions
        .iter()
        .map(|s| Lane { session: &s.id, tool: &s.tool, task: s.task.as_deref(), state: s.state, last: s.last })
        .collect();
    let mut known: HashSet<&str> = snap.sessions.iter().map(|s| s.id.as_str()).collect();
    for r in snap.rounds.iter().rev() {
        if known.insert(&r.round.session) {
            out.push(Lane { session: &r.round.session, tool: &r.round.tool, task: r.round.task.as_deref(), state: SessionState::Idle, last: r.round.ended });
        }
    }
    out
}

fn rounds(sc: &Scene, f: &Frame, out: &mut Layout) {
    let (snap, fl) = (sc.snap, f.field);
    let all = lanes(snap);
    let left = 208.;
    let right = 112.;
    let (lx, rx) = (fl.x + left, fl.right() - right);
    out.page = (((rx - lx - 12.) / 20.) as usize).max(1);
    if snap.rounds.is_empty() && all.is_empty() {
        headline(out, f, sc, "No rounds yet. The first one appears here when an agent starts.", fl.w);
        strip(sc, f, out);
        title_selected(sc, out, fl);
        return;
    }
    let c = &snap.course;
    headline(out, f, sc, &c.verdict, fl.w);

    // The facts behind the verdict: one bar, one threshold.
    let n = c.counted();
    if n > 0 {
        let mut x = fl.x;
        let mut key = fl.x;
        for (k, role, word) in [(c.on_course, Role::Straw, "on course"), (c.side, Role::Mist, "side work"), (c.off, Role::Ink, "off course")] {
            let w = fl.w * k as f32 / n as f32;
            if k > 0 {
                let bar = Rect::new(x, 124., (w - 2.).max(2.), 8.);
                if role == Role::Ink {
                    let q = [p(bar.x, bar.y), p(bar.right(), bar.y), p(bar.right(), bar.bottom()), p(bar.x, bar.bottom())];
                    for i in 0..4 {
                        out.draw(Shape::Line(q[i], q[(i + 1) % 4]), role, 1., 1.);
                    }
                } else {
                    out.draw(Shape::Fill(bar), role, 1., 0.);
                }
                let label = format!("{word} {k}");
                let m = p(key + 5., 150.);
                if role == Role::Ink {
                    out.draw(Shape::Circle(m, 4.), role, 1., 1.5);
                } else {
                    out.draw(Shape::Solid(m, 4.), role, 1., 0.);
                }
                out.text(p(key + 15., 150.), Align::Left, &label, 13., Role::Mist);
                key += 15. + (sc.measure)(&label, 13., false) + 18.;
            }
            x += w;
        }
        let tick = fl.x + fl.w * (1. - c.drift_share);
        out.draw(Shape::Line(p(tick, 120.), p(tick, 142.)), Role::Ink, 1., 1.);
        let w = (sc.measure)("drifts past here", 13., false);
        out.text(p(tick.max(key + w / 2. + 4.), 150.), Align::Center, "drifts past here", 13., Role::Dim);
    }

    let y0 = fl.y + 52.;
    let floor = fl.bottom() - 56.;
    let step = ((floor - y0) / all.len().max(1) as f32).clamp(60., 84.);
    let fits = (((floor - y0) / step) as usize).clamp(1, 8);
    let live = all.iter().filter(|l| l.state != SessionState::Idle).count();
    let cursor = sc.round.and_then(|i| snap.rounds.get(i));
    let pick = cursor.and_then(|r| all.iter().position(|l| l.session == r.round.session)).unwrap_or(0);
    let from = (pick + 1).saturating_sub(fits);
    let seen = &all[from..(from + fits).min(all.len())];
    let end = snap.rounds.len().saturating_sub(sc.page * out.page);
    let start = end.saturating_sub(out.page);
    let col = |i: usize| rx - 12. - (end - 1 - i) as f32 * 20.;
    let mut placed: HashSet<&str> = HashSet::new();
    for (k, lane) in seen.iter().enumerate() {
        let y = y0 + k as f32 * step;
        out.draw(Shape::Line(p(lx, y), p(rx, y)), Role::Line, 1., 1.);
        let title = lane.task.and_then(|t| snap.task(t));
        if let Some(t) = title
            && placed.insert(&t.task.id)
        {
            out.show(&t.task.id, p(fl.x + 13. * f.s, y), radius(t, f.s), 4.);
        }
        let tx = fl.x + 26. * f.s + 14.;
        out.text(p(tx, y), Align::Left, fit(lane.tool, 15., false, lx - tx - 8., sc.measure), 15., Role::Ink);
        if let Some(t) = title {
            out.text(p(tx, y + 19.), Align::Left, fit(&t.task.title, 13., false, lx - tx - 8., sc.measure), 13., Role::Mist);
        }
        for (i, r) in snap.rounds.iter().enumerate().take(end).skip(start).filter(|(_, r)| r.round.session == lane.session) {
            let q = p(col(i), y + drop(r.call, 12.));
            let alpha = if sc.selected.is_none() || r.round.task.as_deref() == sc.selected { 1. } else { 0.55 };
            round_mark(q, 5., r.call, alpha, out);
            if sc.round == Some(i) {
                out.draw(Shape::Circle(q, 9.), Role::Ink, 1., 2.);
            }
            out.hits.push((Rect::new(q.x - 10., q.y - 11., 20., 22.), Target::Round(i)));
        }
        for t in snap.told.iter().filter(|t| t.session == lane.session) {
            let after = snap.rounds.iter().take_while(|r| r.round.ended <= t.at).count();
            if after >= start && after <= end && end > 0 {
                let x = (rx - 12. - (end as f32 - 0.5 - after as f32) * 20.).clamp(lx, rx);
                out.draw(Shape::Solid(p(x, y), 4.), Role::Person, 1., 0.);
            }
        }
        let sx = rx + 24.;
        let word = match lane.state {
            SessionState::Working => {
                out.draw(Shape::Solid(p(sx, y), 5.), Role::Straw, 1., 0.);
                "working"
            }
            SessionState::Waiting => {
                out.draw(Shape::Circle(p(sx, y), 5.), Role::Person, 1., 2.);
                "waiting"
            }
            SessionState::Idle => {
                out.draw(Shape::Solid(p(sx, y), 4.), Role::Later, 1., 0.);
                "idle"
            }
        };
        out.text(p(sx + 13., y), Align::Left, word, 15., if lane.state == SessionState::Idle { Role::Dim } else { Role::Ink });
        out.text(p(sx + 13., y + 19.), Align::Left, ago(snap.at - lane.last), 13., Role::Dim);
    }
    let hidden = all.len() - seen.len();
    if hidden > 0 {
        let word = if seen.len() >= live { "idle" } else { "more" };
        out.text(p(fl.x, floor + 8.), Align::Left, format!("+{hidden} {word}"), 13., Role::Dim);
    }
    if sc.page > 0 {
        out.text(p(rx, floor + 8.), Align::Right, format!("{} newer, press ]", snap.rounds.len() - end), 13., Role::Dim);
    } else if start > 0 {
        out.text(p(lx, floor + 8.), Align::Left, format!("{start} older, press ["), 13., Role::Dim);
    }
    strip(sc, f, out);
    if sc.selected.is_some_and(|t| !placed.contains(t)) {
        title_selected(sc, out, fl);
    }
}

pub fn ago(secs: i64) -> String {
    match be9_core::duration(secs).as_str() {
        "now" => "now".into(),
        d => format!("{d} ago"),
    }
}

fn drop(c: Call, step: f32) -> f32 {
    match c {
        Call::OnCourse => 0.,
        Call::Side => step,
        Call::Off => step * 2.,
    }
}

fn round_mark(q: P, r: f32, call: Call, alpha: f32, out: &mut Layout) {
    match call {
        Call::OnCourse => out.draw(Shape::Solid(q, r), Role::Straw, alpha, 0.),
        Call::Side => out.draw(Shape::Solid(q, r), Role::Mist, alpha, 0.),
        Call::Off => out.draw(Shape::Circle(q, r - 0.75), Role::Ink, alpha, 1.5),
    }
}

// ---- 5 You ----

const ROW: f32 = 56.;

fn you(sc: &Scene, f: &Frame, out: &mut Layout) {
    let (snap, fl, s) = (sc.snap, f.field, f.s);
    if sc.items.is_empty() {
        let c = p(fl.x + fl.w / 2., fl.y + fl.h * 0.4);
        let busy = snap.sessions.iter().filter(|x| x.state == SessionState::Working).count();
        let agents = match busy {
            0 => "No agent is working.".to_string(),
            1 => "1 agent is working.".into(),
            n => format!("{n} agents are working."),
        };
        out.draw(Shape::Circle(c, 10.), Role::Mist, 1., 1.5);
        out.texts.push(Text { at: p(c.x, c.y + 40.), align: Align::Center, text: "Nothing needs you.".into(), size: 24., bold: true, display: true, role: Role::Ink, patch: false });
        out.text(p(c.x, c.y + 70.), Align::Center, agents, 15., Role::Mist);
        strip(sc, f, out);
        title_selected(sc, out, fl);
        return;
    }
    headline(out, f, sc, &match sc.items.len() {
        1 => "1 thing needs you.".to_string(),
        n => format!("{n} things need you."),
    }, fl.w);
    let tx = fl.x + 112.;
    let tw = fl.right() - tx;
    let open = sc.item.min(sc.items.len() - 1);
    let it = sc.items[open];
    let title = wrap(&it.title, 24., true, tw, 2, sc.measure);
    let why = wrap(&it.why, 15., false, tw, 2, sc.measure);
    let tall = 20. + title.len() as f32 * 30. + why.len() as f32 * 20. + 8. + 32. + if it.actions.is_empty() { 0. } else { 52. } + 20.;
    let floor = fl.bottom() - 52.;
    let open_y = open as f32 * ROW;
    let room = floor - fl.y + 24.;
    // Keep the open item in view, with a glimpse of what follows.
    let after = if open + 1 < sc.items.len() { ROW } else { 0. };
    let off = (((open_y + tall + after - room) / ROW).ceil().max(0.) * ROW).min(open_y);
    let start = fl.y - 24.;
    let mut y = start - off;
    for (i, a) in sc.items.iter().enumerate() {
        let h = if i == open { tall } else { ROW };
        let top = y;
        y += h;
        if top < start - 1. {
            continue;
        }
        if top + h > floor + 1. && i != open {
            out.text(p(tx, top + 12.), Align::Left, format!("+{} more", sc.items.len() - i), 13., Role::Dim);
            break;
        }
        if i > 0 && top > start {
            out.draw(Shape::Line(p(fl.x, top), p(fl.right(), top)), Role::Line, 1., 1.);
        }
        if i != open {
            let cy = top + ROW / 2.;
            out.draw(Shape::Solid(p(fl.x + 6., cy - 9.), 5.), Role::Person, 1., 0.);
            out.text(p(fl.x + 22., cy - 9.), Align::Left, a.kind.label(), 13., Role::Dim);
            let note = if a.unlocks.is_empty() { String::new() } else { format!("unlocks {}", a.unlocks.len()) };
            let nw = (sc.measure)(&note, 13., false);
            out.text(p(tx, cy - 9.), Align::Left, fit(&a.title, 15., false, tw - nw - 16., sc.measure), 15., Role::Ink);
            out.text(p(tx, cy + 11.), Align::Left, fit(&a.why, 13., false, tw - nw - 16., sc.measure), 13., Role::Mist);
            out.text(p(fl.right(), cy - 9.), Align::Right, note, 13., Role::Dim);
            out.hits.push((Rect::new(fl.x, top, fl.w, ROW), Target::Item(i)));
            continue;
        }
        let mut cy = top + 35.;
        out.draw(Shape::Solid(p(fl.x + 6., cy), 6.), Role::Person, 1., 0.);
        out.text(p(fl.x + 22., cy), Align::Left, a.kind.label(), 13., Role::Dim);
        for l in &title {
            out.texts.push(Text { at: p(tx, cy), align: Align::Left, text: l.clone(), size: 24., bold: true, display: true, role: Role::Ink, patch: false });
            cy += 30.;
        }
        cy -= 2.;
        for l in &why {
            out.text(p(tx, cy), Align::Left, l, 15., Role::Mist);
            cy += 20.;
        }
        cy += 14.;
        let text = match a.unlocks.len() {
            0 => "Unlocks nothing else".to_string(),
            n => format!("Unlocks {}", count(n, "task")),
        };
        out.text(p(tx, cy), Align::Left, &text, 15., Role::Mist);
        // The same dots, come over to show what they wait for.
        let x = tx + (sc.measure)(&text, 15., false) + 20.;
        named(sc, &a.unlocks, p(x, cy), fl.right(), s, out);
        if !a.actions.is_empty() {
            out.buttons = Some(p(tx, cy + 26.));
        }
    }
    strip(sc, f, out);
}

/// A row of the real dots of these tasks. What does not fit stays in the strip.
fn named(sc: &Scene, ids: &[String], from: P, x1: f32, s: f32, out: &mut Layout) {
    let pitch = 26. * s.clamp(0.9, 1.2);
    let room = ((x1 - from.x) / pitch) as usize;
    let list: Vec<&TaskView> = ids.iter().filter_map(|t| sc.snap.task(t)).collect();
    let fits = if list.len() > room { room.saturating_sub(2) } else { list.len() };
    for (i, t) in list.iter().take(fits).enumerate() {
        out.show(&t.task.id, p(from.x + i as f32 * pitch + 6., from.y), radius(t, s.min(1.2)).min(pitch / 2. - 1.), 3.);
    }
    if fits < list.len() {
        out.text(p(from.x + fits as f32 * pitch + 2., from.y), Align::Left, format!("+{}", list.len() - fits), 13., Role::Dim);
    }
}

// ---- Decision focus mode ----

fn focus(sc: &Scene, f: &Frame, out: &mut Layout) {
    let Some(fo) = &sc.focus else { return };
    let w = 640f32.min(f.w - 2. * PAD);
    let x = (f.w - w) / 2.;
    let mut y = TOP + 28. + (f.h - 640.).max(0.) * 0.3;
    for i in 0..fo.queue.len() {
        let c = p(x + 5. + i as f32 * 20., y);
        let done = sc.snap.decision(&fo.queue[i]).is_some_and(|d| d.answered);
        if i == fo.ix {
            out.draw(Shape::Solid(c, 5.), Role::Person, 1., 0.);
        } else if done {
            out.draw(Shape::Solid(c, 5.), Role::Straw, 1., 0.);
        } else {
            out.draw(Shape::Circle(c, 4.25), Role::Mist, 1., 1.5);
        }
    }
    let Some(d) = fo.queue.get(fo.ix).and_then(|id| sc.snap.decision(id)) else {
        out.dots.extend(sc.snap.tasks.iter().map(|t| Dot { id: t.task.id.clone(), at: p(f.w / 2., f.h * 0.6), r: 3., ring: 2., shown: false }));
        return;
    };
    y += 44.;
    for l in wrap(&d.decision.question, 32., true, w, 3, sc.measure) {
        out.texts.push(Text { at: p(x, y), align: Align::Left, text: l, size: 32., bold: true, display: true, role: Role::Ink, patch: false });
        y += 41.;
    }
    y -= 6.;
    for l in wrap(&d.decision.why, 15., false, w, 2, sc.measure) {
        out.text(p(x, y), Align::Left, l, 15., Role::Mist);
        y += 20.;
    }
    y += 10.;
    if d.decision.options.is_empty() {
        out.focus.input = Rect::new(x, y, w, 48.);
        y += 56.;
    }
    let n = d.decision.options.len() as f32;
    let row = if n > 0. { ((f.h - y - 96.) / n - 8.).clamp(48., 64.) } else { 0. };
    for _ in &d.decision.options {
        out.focus.options.push(Rect::new(x, y, w, row));
        y += row + 8.;
    }
    y += 20.;
    let held: Vec<String> = d.decision.holds.iter().filter(|t| sc.snap.task(t).is_some_and(|t| t.standing != Standing::Done)).cloned().collect();
    if !held.is_empty() {
        let text = format!("Holds up {}", count(held.len(), "task"));
        out.text(p(x, y), Align::Left, &text, 15., Role::Mist);
        let dx = (sc.measure)(&text, 15., false) + 24. + if fo.released { 48. } else { 0. };
        named(sc, &held, p(x + dx, y), x + w, 1., out);
        if held.len() == 1
            && let Some(t) = sc.snap.task(&held[0])
        {
            out.text(p(x + dx + 24., y), Align::Left, fit(&t.task.title, 15., false, 280., sc.measure), 15., Role::Ink);
        }
    }
    out.focus.hint_y = (y + 40.).min(f.h - 28.);
    // Everything else leaves the room but keeps its place.
    let placed: HashSet<String> = out.dots.iter().map(|d| d.id.clone()).collect();
    out.dots.extend(
        sc.snap.tasks.iter().filter(|t| !placed.contains(&t.task.id)).map(|t| Dot { id: t.task.id.clone(), at: p(f.w / 2., f.h * 0.6), r: 3., ring: 2., shown: false }),
    );
}

// ---- The Wake ----

/// The last twelve rounds and where they point. Drawn into the top bar from `x`.
pub fn wake(snap: &Snapshot, x: f32, out: &mut Layout) {
    let y = 24.;
    let from = snap.rounds.len().saturating_sub(12);
    let last = &snap.rounds[from..];
    let heading = snap.course.heading;
    let mut tip = x;
    if heading != Heading::JustStarting && !last.is_empty() {
        out.draw(Shape::Line(p(x, y), p(x + 132., y)), Role::Line, 1., 1.);
        for (i, r) in last.iter().enumerate() {
            let q = p(x + (12 - last.len() + i) as f32 * 12., y);
            round_mark(p(q.x, y + drop(r.call, 6.)), if r.call == Call::Off { 3.25 } else { 3. }, r.call, 1., out);
        }
        tip = x + 150.;
    } else {
        tip += 150.;
        out.draw(Shape::Line(p(x + 96., y), p(x + 134., y)), Role::Line, 1., 1.);
    }
    match heading {
        Heading::Stalled => {
            out.draw(Shape::Fill(Rect::new(tip - 6., y - 5., 2., 10.)), Role::Straw, 1., 0.);
        }
        Heading::Drifting => out.draw(chevron(p(tip + 1., y + 5.), 10., 25f32.to_radians()), Role::Mist, 1., 0.),
        Heading::ReadyToShip => {
            out.draw(chevron(p(tip - 3., y), 12., 0.), Role::Straw, 1., 0.);
            out.draw(Shape::Fill(Rect::new(tip - 2., y - 8., 2., 16.)), Role::Straw, 1., 0.);
        }
        _ => out.draw(chevron(p(tip, y), 12., 0.), Role::Straw, 1., 0.),
    }
    out.bold(p(x + 160., 28.), Align::Left, heading.label(), 15., Role::Ink);
}

pub fn is_person(t: &TaskView) -> bool {
    t.task.owner == Owner::Person
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data;
    use be9_core::sample;

    const NOW: i64 = 1_800_000_000;
    const SIZES: [(f32, f32); 4] = [(960., 640.), (1280., 800.), (1440., 900.), (1920., 1200.)];

    fn measure(t: &str, size: f32, _: bool) -> f32 {
        t.chars().count() as f32 * size * 0.55
    }

    fn snapshots() -> Vec<Snapshot> {
        [(13, 110), (24, 320)]
            .into_iter()
            .map(|(m, t)| {
                let plan = data::large(m, t);
                let (log, seen) = data::large_history(&plan, NOW);
                Snapshot::build(&plan, &log, &seen, NOW)
            })
            .chain([sample::snapshot(NOW)])
            .collect()
    }

    /// Runs `check` on every perspective, window size and a spread of selections.
    fn each(check: impl Fn(&Snapshot, &Layout, &Frame, &str, View)) {
        for snap in snapshots() {
            let items: Vec<&Attention> = snap.attention.iter().collect();
            let open = snap.phases.iter().position(|x| x.open).unwrap();
            for (w, h) in SIZES {
                let f = Frame::new(w, h);
                for view in View::TABS {
                    for (i, t) in snap.tasks.iter().enumerate().step_by(7) {
                        let sc = Scene {
                            snap: &snap,
                            view,
                            selected: Some(&t.task.id),
                            phase: if i % 2 == 0 { open } else { i % snap.phases.len() },
                            page: 0,
                            round: None,
                            items: &items,
                            item: i % items.len(),
                            focus: None,
                            broken: false,
                            measure: &measure,
                        };
                        check(&snap, &layout(&sc, &f), &f, &t.task.id, view);
                    }
                }
            }
        }
    }

    #[test]
    fn dots_never_overlap() {
        each(|_, l, f, picked, view| {
            let v: Vec<&Dot> = l.dots.iter().filter(|d| d.shown).collect();
            for (i, a) in v.iter().enumerate() {
                for b in &v[i + 1..] {
                    let gap = (a.at.x - b.at.x).hypot(a.at.y - b.at.y) - a.r - b.r;
                    assert!(gap > -0.01, "{view:?} {}x{} {picked}: {a:?} and {b:?}", f.w, f.h);
                }
            }
        });
    }

    #[test]
    fn dots_stay_inside_the_field() {
        each(|_, l, f, picked, view| {
            for d in l.dots.iter().filter(|d| d.shown) {
                let r = f.field;
                let inside = d.at.x - d.r > r.x - 1. && d.at.x + d.r < r.right() + 1. && d.at.y - d.r > r.y - 25. && d.at.y + d.r < r.bottom() + 1.;
                assert!(inside, "{view:?} {}x{} {picked}: {d:?} outside {r:?}", f.w, f.h);
            }
        });
    }

    #[test]
    fn every_task_is_one_dot() {
        each(|snap, l, f, picked, view| {
            let ids: HashSet<&str> = l.dots.iter().map(|d| d.id.as_str()).collect();
            assert_eq!(l.dots.len(), ids.len(), "{view:?} {}x{} {picked}: a task twice", f.w, f.h);
            assert_eq!(ids.len(), snap.tasks.len(), "{view:?} {}x{} {picked}: a task missing", f.w, f.h);
        });
    }

    #[test]
    fn the_selected_dot_is_always_in_sight() {
        each(|_, l, f, picked, view| {
            assert!(l.dot(picked).is_some_and(|d| d.shown), "{view:?} {}x{}: {picked} is hidden", f.w, f.h);
        });
    }

    #[test]
    fn course_titles_touch_nothing() {
        each(|snap, l, f, picked, view| {
            if view != View::Course {
                return;
            }
            let titles: Vec<Rect> =
                l.texts.iter().filter(|t| t.patch).map(|t| text_rect(t.at, t.align, measure(&t.text, t.size, t.bold), t.size)).collect();
            for (i, a) in titles.iter().enumerate() {
                assert!(titles[i + 1..].iter().all(|b| a.overlap(b) == 0.), "{}x{} {picked}: two titles touch", f.w, f.h);
                for d in l.dots.iter().filter(|d| d.shown) {
                    let dot = Rect::new(d.at.x - d.r, d.at.y - d.r, 2. * d.r, 2. * d.r);
                    assert!(a.overlap(&dot) == 0., "{}x{} {picked}: a title covers {}", f.w, f.h, d.id);
                }
            }
            if snap.tasks.len() < 200 {
                assert!(l.texts.iter().any(|t| t.patch && t.bold), "{}x{}: {picked} has no title", f.w, f.h);
            }
        });
        let snap = sample::snapshot(NOW);
        let sc = Scene {
            snap: &snap,
            view: View::Course,
            selected: snap.default_task(),
            phase: 1,
            page: 0,
            round: None,
            items: &[],
            item: 0,
            focus: None,
            broken: false,
            measure: &measure,
        };
        let most = layout(&sc, &Frame::new(1280., 800.)).texts.iter().filter(|t| t.patch).count();
        assert!(most >= 5, "a small plan should explain itself, only {most} titles");
    }

    #[test]
    fn long_words_are_cut_to_fit() {
        let lines = wrap("one two three four five six seven", 10., false, 60., 2, &measure);
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|l| measure(l, 10., false) <= 60.) && lines[1].ends_with('…'), "{lines:?}");
    }
}
