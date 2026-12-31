//! The window: bars, the Card, focus mode and the overlays. The canvas between them belongs to `paint`.

use crate::{
    app::{Be9, Mode, one_line, since},
    layout::{self, BOTTOM, Layout, PAD, Role, TOP, View, ago, p},
    paint,
    theme::{DISPLAY, SANS, color},
};
use be9_core::*;
use gpui::{
    AnyElement, Context, Div, ElementId, FontWeight, IntoElement, MouseButton, MouseDownEvent, Render, SharedString, Stateful, Window, canvas,
    div, prelude::*, px, relative,
};
use std::time::Instant;

fn words(size: f32, role: Role) -> Div {
    div().text_size(px(size)).line_height(relative(1.3)).text_color(color(role))
}

fn display(size: f32) -> Div {
    words(size, Role::Ink).font_family(DISPLAY).font_weight(FontWeight::SEMIBOLD)
}

/// A dot in a line of text, the same shape as on the canvas.
fn dot(t: &TaskView) -> AnyElement {
    let live = if layout::is_person(t) { Role::Person } else { Role::Straw };
    let d = div().flex_none().size(px(10.)).rounded_full();
    match t.standing {
        Standing::Done => d.bg(color(if live == Role::Person { live } else { Role::Settled })),
        Standing::Doing => d.bg(color(live)),
        Standing::Ready => d.border_1().border_color(color(live)),
        Standing::Review => d.border_1().border_color(color(live)).flex().items_center().justify_center().child(div().size(px(4.)).rounded_full().bg(color(live))),
        Standing::Blocked => d.border_1().border_dashed().border_color(color(Role::Mist)),
        Standing::Later => d.size(px(8.)).mx(px(1.)).bg(color(Role::Later)),
    }
    .into_any_element()
}

fn call_mark(c: Call) -> Div {
    let d = div().flex_none().size(px(9.)).rounded_full();
    match c {
        Call::OnCourse => d.bg(color(Role::Straw)),
        Call::Side => d.bg(color(Role::Mist)),
        Call::Off => d.border_1().border_color(color(Role::Ink)),
    }
}

fn button(id: impl Into<ElementId>, key: &str, label: &str, primary: bool) -> Stateful<Div> {
    let b = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .h(px(36.))
        .px(px(16.))
        .rounded_full()
        .cursor_pointer()
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(div().text_size(px(13.)).font_weight(FontWeight::NORMAL).opacity(0.75).child(key.to_string()))
        .child(label.to_string());
    if primary {
        b.bg(color(Role::Person)).text_color(color(Role::Ground)).hover(|s| s.bg(color(Role::Person).opacity(0.85)))
    } else {
        b.border_1().border_color(color(Role::Mist)).text_color(color(Role::Ink)).hover(|s| s.bg(color(Role::Line)))
    }
}

fn heading(text: &str) -> Div {
    words(13., Role::Dim).mt(px(16.)).mb(px(4.)).child(text.to_string())
}

impl Be9 {
    fn top_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let w = self.frame.w;
        // Room for the three window buttons.
        let left = if cfg!(target_os = "macos") { 88. } else { PAD };
        let name = if self.snap.project.name.is_empty() { "Be9".to_string() } else { self.snap.project.name.clone() };
        let n = self.items().len();
        div()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(TOP))
            .bg(color(Role::Surface))
            .child(
                div()
                    .absolute()
                    .left(px(left))
                    .top_0()
                    .h_full()
                    .w(px(w - 480. - left - 24.))
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    // On macOS the bar is also what moves the window.
                    .when(cfg!(target_os = "macos"), |d| {
                        d.on_mouse_down(MouseButton::Left, |e: &MouseDownEvent, window, _| {
                            if e.click_count == 2 { window.titlebar_double_click() } else { window.start_window_move() }
                        })
                    })
                    .child(display(20.).flex_none().child(name))
                    .child(words(15., Role::Mist).flex_1().min_w_0().truncate().child(self.snap.project.intent.clone())),
            )
            .child(
                div()
                    .id("wake")
                    .absolute()
                    .left(px(w - 488.))
                    .top_0()
                    .h_full()
                    .w(px(290.))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| this.go(View::Rounds, cx))),
            )
            .child(
                div()
                    .id("needs")
                    .absolute()
                    .right(px(0.))
                    .top_0()
                    .h_full()
                    .w(px(180.))
                    .pr(px(58.))
                    .flex()
                    .items_center()
                    .justify_end()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| this.needs_me(cx)))
                    .when(n > 0, |d| d.child(words(15., Role::Ink).child(if n == 1 { "1 needs you".to_string() } else { format!("{n} need you") }))),
            )
    }

    fn bottom_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = div().absolute().bottom_0().left_0().w_full().h(px(BOTTOM)).bg(color(Role::Surface)).px(px(PAD)).flex().items_center();
        let label = match &self.mode {
            Mode::Tell { targets, ix, .. } => Some(targets[*ix].label.clone()),
            Mode::Find { .. } => Some("Find a task:".into()),
            _ => None,
        };
        if let Some(label) = label {
            let hint = match &self.mode {
                Mode::Tell { targets, .. } if targets.len() > 1 => "tab someone else   enter send   esc cancel",
                Mode::Tell { .. } => "enter send   esc cancel",
                _ => "enter go to it   esc cancel",
            };
            return bar
                .gap(px(12.))
                .child(words(15., Role::Mist).flex_none().max_w(relative(0.45)).truncate().child(label))
                .child(words(15., Role::Ink).flex_1().min_w_0().child(self.input.clone()))
                .child(words(13., Role::Dim).flex_none().child(hint));
        }
        let tabs = View::TABS.into_iter().enumerate().map(|(i, v)| {
            let on = v == self.view;
            div()
                .id(("tab", i))
                .relative()
                .h_full()
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .text_size(px(15.))
                .text_color(color(if on { Role::Ink } else { Role::Dim }))
                .when(on, |d| {
                    d.font_weight(FontWeight::SEMIBOLD).child(div().absolute().bottom(px(6.)).left_0().w_full().h(px(2.)).bg(color(Role::Straw)))
                })
                .hover(|s| s.text_color(color(Role::Ink)))
                .on_click(cx.listener(move |this, _, _, cx| this.go(v, cx)))
                .child(div().text_size(px(13.)).child((i + 1).to_string()))
                .child(v.name())
        });
        let tabs: Vec<_> = tabs.collect();
        let right = if let Some(h) = &self.hold {
            self.undo_line(&h.text, cx).into_any_element()
        } else if let Some((text, _)) = &self.notice {
            words(15., Role::Ink).truncate().child(text.clone()).into_any_element()
        } else if let Some(p) = self.snap.problems.first() {
            words(13., Role::Mist).truncate().child(one_line(p)).into_any_element()
        } else {
            let hint = |id: &'static str, key: &'static str, what: &'static str| {
                div().id(id).flex().items_baseline().gap(px(6.)).cursor_pointer().hover(|s| s.text_color(color(Role::Ink))).child(words(13., Role::Mist).child(key)).child(what)
            };
            words(13., Role::Dim)
                .flex()
                .gap(px(24.))
                .child(hint("h-tell", "t", "tell").on_click(cx.listener(|this, _, w, cx| this.tell(None, w, cx))))
                .child(hint("h-you", "space", "what needs me").on_click(cx.listener(|this, _, _, cx| this.needs_me(cx))))
                .child(hint("h-help", "?", "keys").on_click(cx.listener(|this, _, _, cx| {
                    this.mode = Mode::Help;
                    cx.notify();
                })))
                .into_any_element()
        };
        bar.gap(px(24.)).children(tabs).child(div().flex_1().min_w_0().flex().justify_end().child(right))
    }

    fn undo_line(&self, text: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("undo")
            .flex()
            .items_center()
            .gap(px(8.))
            .min_w_0()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, w, cx| this.undo(w, cx)))
            .child(div().flex_none().size(px(8.)).rounded_full().bg(color(Role::Person)))
            .child(words(15., Role::Ink).min_w_0().truncate().child(text.to_string()))
            .child(words(15., Role::Mist).flex_none().child("Press u to undo."))
    }

    // ---- the Card ----

    fn standing_line(&self, t: &TaskView) -> Div {
        let over = t.rounds > t.limit;
        let pips = if t.standing == Standing::Doing && t.limit > 0 && t.limit <= 12 { t.limit.max(t.rounds).min(14) } else { 0 };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(10.))
            .gap_y(px(4.))
            .child(words(15., Role::Ink).max_w_full().child(t.standing_text.clone()))
            .child(div().flex().items_center().gap(px(4.)).children((0..pips).map(|i| {
                let d = div().size(px(8.)).rounded_full();
                let d = if i < t.rounds { d.bg(color(Role::Straw)) } else { d.border_1().border_color(color(Role::Straw)) };
                // A gap marks where the limit was.
                d.when(over && i == t.limit, |d| d.ml(px(6.)))
            })))
    }

    fn task_rows(&self, key: &'static str, ids: &[String], max: usize, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut v: Vec<AnyElement> = ids
            .iter()
            .filter_map(|id| self.snap.task(id))
            .take(max)
            .enumerate()
            .map(|(i, t)| {
                let id = t.task.id.clone();
                div()
                    .id((key, i))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .py(px(2.))
                    .cursor_pointer()
                    .hover(|s| s.text_color(color(Role::Straw)))
                    .text_color(color(Role::Ink))
                    .text_size(px(15.))
                    .line_height(relative(1.3))
                    .on_click(cx.listener(move |this, _, _, cx| this.select(&id, cx)))
                    .child(dot(t))
                    .child(div().min_w_0().truncate().child(t.task.title.clone()))
                    .into_any_element()
            })
            .collect();
        if ids.len() > max {
            v.push(words(13., Role::Dim).child(format!("+{} more", ids.len() - max)).into_any_element());
        }
        v
    }

    fn facts(&self, t: &TaskView) -> String {
        let phase = self.snap.phases.iter().find(|x| x.phase.id == t.task.phase).map(|x| x.phase.name.clone());
        let module = self.snap.module(&t.task.module).map(|m| m.module.name.clone());
        let weight = match t.task.weight {
            Weight::Core => "core",
            Weight::Support => "support",
            Weight::Polish => "polish",
        };
        [phase, module, Some(format!("{:?}", t.task.size)), Some(weight.into())].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }

    fn who(&self, t: &TaskView) -> Option<String> {
        if let Some(s) = t.sessions.first().and_then(|s| self.snap.session(s)) {
            let state = match s.state {
                SessionState::Working => "is on it".to_string(),
                SessionState::Waiting => "is waiting".into(),
                SessionState::Idle => "was on it".into(),
            };
            return Some(format!("{} {state}{} {}", s.tool, if self.snap.at - s.last < 60 { "" } else { "," }, ago(self.snap.at - s.last)));
        }
        layout::is_person(t).then(|| "Yours to do".to_string()).or(t.last.map(|l| format!("Last moved {}", ago(self.snap.at - l))))
    }

    fn needs(&self, t: &TaskView, max: usize, cx: &mut Context<Self>) -> Div {
        let asked: Vec<&DecisionView> = self.snap.decisions.iter().filter(|d| !d.answered && d.decision.holds.contains(&t.task.id)).collect();
        // What still holds it up comes first.
        let mut needs = t.task.needs.clone();
        needs.sort_by_key(|n| self.snap.task(n).is_none_or(|n| n.standing == Standing::Done));
        div()
            .children(asked.into_iter().take(2).enumerate().map(|(i, d)| {
                let id = d.decision.id.clone();
                div()
                    .id(("asked", i))
                    .flex()
                    .gap(px(10.))
                    .py(px(2.))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, w, cx| this.ask(Some(&id), w, cx)))
                    .child(div().flex_none().mt(px(5.)).size(px(10.)).rounded_full().bg(color(Role::Person)))
                    .child(words(15., Role::Ink).min_w_0().child(d.decision.question.clone()))
            }))
            .children(self.task_rows("needs", &needs, max, cx))
    }

    fn card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let f = self.frame;
        let card = div()
            .id("card")
            .absolute()
            .right_0()
            .top(px(TOP))
            .w(px(f.card_w))
            .h(px(f.h - TOP - BOTTOM))
            .bg(color(Role::Surface))
            .border_l_1()
            .border_t_1()
            .border_b_1()
            .border_color(color(Role::Ground))
            .p(px(24.))
            .overflow_hidden();
        let Some(t) = self.selected.as_ref().and_then(|t| self.snap.task(t)) else { return card.child(self.phase_card()) };
        let round = self.round.and_then(|r| self.snap.rounds.get(r));
        let last = self.snap.rounds.iter().rev().find(|r| r.round.task.as_deref() == Some(&t.task.id));
        let job = self.snap.module(&t.task.module).map(|m| m.module.job.clone()).filter(|j| !j.is_empty());
        let short = f.h < 720.;
        card.child(
            div()
                .flex()
                .flex_col()
                .when_some(round, |d, r| {
                    d.child(
                        div()
                            .pb(px(16.))
                            .mb(px(16.))
                            .border_b_1()
                            .border_color(color(Role::Line))
                            .child(words(13., Role::Dim).child(format!("Round by {}, {}", r.round.tool, ago(self.snap.at - r.round.ended))))
                            .child(self.verdict(r, 15.))
                            .child(words(13., Role::Mist).mt(px(4.)).child(match r.round.files.len() {
                                0 => "No files changed".to_string(),
                                1 => r.round.files[0].clone(),
                                n => format!("{n} files: {}", r.round.files.iter().take(3).map(|f| f.rsplit('/').next().unwrap_or(f)).collect::<Vec<_>>().join(", ")),
                            })),
                    )
                })
                .child(display(20.).text_ellipsis().line_clamp(3).child(t.task.title.clone()))
                .child(words(13., Role::Dim).mt(px(4.)).child(self.facts(t)))
                .child(self.standing_line(t).mt(px(12.)))
                .children(self.who(t).map(|w| words(13., Role::Dim).mt(px(4.)).child(w)))
                .when(!t.task.goal.is_empty() && !short, |d| d.child(words(15., Role::Mist).mt(px(12.)).text_ellipsis().line_clamp(3).child(t.task.goal.clone())))
                .when(t.task.goal.is_empty() || short, |d| d.children(job.map(|j| words(15., Role::Mist).mt(px(12.)).text_ellipsis().line_clamp(2).child(j))))
                .when(!t.task.needs.is_empty() || !t.blocked_by.is_empty() || self.snap.decisions.iter().any(|d| !d.answered && d.decision.holds.contains(&t.task.id)), |d| {
                    d.child(heading("Needs")).child(self.needs(t, 3, cx))
                })
                .when(!t.unlocks.is_empty(), |d| d.child(heading("Unlocks")).children(self.task_rows("unlocks", &t.unlocks, 3, cx)))
                .child(heading("Known gaps"))
                .when(t.gaps.is_empty(), |d| d.child(words(15., Role::Mist).child("None yet")))
                .children(t.gaps.iter().take(3).map(|g| words(15., Role::Ink).text_ellipsis().line_clamp(2).child(g.clone())))
                .when(round.is_none(), |d| d.when_some(last, |d, r| d.child(heading("Last round")).child(self.verdict(r, 15.)))),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .w_full()
                .px(px(24.))
                .py(px(12.))
                .bg(color(Role::Surface))
                .child(
                    words(13., Role::Dim)
                        .id("more")
                        .cursor_pointer()
                        .hover(|s| s.text_color(color(Role::Ink)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.mode = Mode::Open;
                            cx.notify();
                        }))
                        .child(if matches!(self.view, View::You | View::Map) { "Everything about it" } else { "enter  everything about it" }),
                ),
        )
    }

    fn verdict(&self, r: &Judged, size: f32) -> Div {
        div()
            .flex()
            .gap(px(10.))
            .mt(px(2.))
            .child(call_mark(r.call).mt(px(5.)))
            .child(words(size, Role::Ink).min_w_0().child(format!("{}. {}", sentence(r.call.label()), r.reason)))
    }

    fn phase_card(&self) -> Div {
        let Some(x) = self.snap.open() else {
            return div()
                .child(display(20.).child("Nothing here yet"))
                .child(words(15., Role::Mist).mt(px(12.)).child("This side always tells you about the dot you picked."));
        };
        div()
            .child(display(20.).child(x.phase.name.clone()))
            .child(words(15., Role::Mist).mt(px(8.)).child(x.phase.promise.clone()))
            .child(words(15., Role::Ink).mt(px(12.)).child(format!("{} of {} core tasks done", x.core_done, x.core_total)))
            .child(div().mt(px(8.)).flex().flex_wrap().gap(px(5.)).children((0..x.core_total.min(60)).map(|i| {
                let d = div().size(px(10.)).rounded_full();
                if i < x.core_done { d.bg(color(Role::Settled)) } else { d.border_1().border_color(color(Role::Straw)) }
            })))
            .child(words(15., Role::Mist).mt(px(12.)).child(match x.gaps {
                0 => "Known gaps: none yet".to_string(),
                n => format!("Known gaps: {n}"),
            }))
    }

    /// The Card over the canvas: full lists and every round.
    fn card_open(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = self.selected.as_ref().and_then(|t| self.snap.task(t))?;
        let f = self.frame;
        let rounds: Vec<&Judged> = self.snap.rounds.iter().rev().filter(|r| r.round.task.as_deref() == Some(&t.task.id)).collect();
        let module = self.snap.module(&t.task.module);
        let left = div()
            .w(relative(0.5))
            .min_w_0()
            .pr(px(32.))
            .child(display(24.).child(t.task.title.clone()))
            .child(words(13., Role::Dim).mt(px(4.)).child(format!("{} · {}", t.task.id, self.facts(t))))
            .child(self.standing_line(t).mt(px(12.)))
            .children(self.who(t).map(|w| words(13., Role::Dim).mt(px(4.)).child(w)))
            .when(!t.task.goal.is_empty(), |d| d.child(words(17., Role::Ink).mt(px(16.)).child(t.task.goal.clone())))
            .when(!t.task.done_when.is_empty(), |d| {
                d.child(heading("Done when")).children(t.task.done_when.iter().map(|x| {
                    div().flex().gap(px(10.)).py(px(2.)).child(div().flex_none().mt(px(9.)).size(px(4.)).bg(color(Role::Mist))).child(words(15., Role::Ink).min_w_0().child(x.clone()))
                }))
            })
            .when_some(t.check, |d, (ok, all)| d.child(words(15., Role::Mist).mt(px(8.)).child(format!("{ok} of {all} checks passed"))))
            .when_some(module, |d, m| d.child(heading("Part")).child(words(15., Role::Ink).child(m.module.name.clone())).child(words(15., Role::Mist).child(m.module.job.clone())));
        let right = div()
            .w(relative(0.5))
            .min_w_0()
            .child(heading("Needs").mt_0())
            .child(self.needs(t, 99, cx))
            .when(t.task.needs.is_empty() && t.blocked_by.is_empty(), |d| d.child(words(15., Role::Mist).child("Nothing")))
            .child(heading("Unlocks"))
            .when(t.unlocks.is_empty(), |d| d.child(words(15., Role::Mist).child("Nothing else")))
            .children(self.task_rows("open-unlocks", &t.unlocks, 99, cx))
            .when(!t.blockers.is_empty(), |d| d.child(heading("Must be fixed")).children(t.blockers.iter().map(|g| words(15., Role::Ink).child(g.clone()))))
            .child(heading("Known gaps"))
            .when(t.gaps.is_empty(), |d| d.child(words(15., Role::Mist).child("None yet")))
            .children(t.gaps.iter().map(|g| words(15., Role::Ink).child(g.clone())))
            .child(heading(&match rounds.len() {
                0 => "No rounds yet".to_string(),
                1 => "1 round".into(),
                n => format!("{n} rounds, newest first"),
            }))
            .children(rounds.iter().map(|r| {
                div()
                    .py(px(4.))
                    .child(self.verdict(r, 15.))
                    .child(words(13., Role::Dim).pl(px(19.)).child(format!(
                        "{}, {}, {}",
                        r.round.tool,
                        ago(self.snap.at - r.round.ended),
                        if r.round.files.len() == 1 { "1 file".to_string() } else { format!("{} files", r.round.files.len()) }
                    )))
            }));
        Some(
            self.sheet(f.h - TOP - BOTTOM, cx)
                .child(div().flex().child(left).child(right))
                .into_any_element(),
        )
    }

    /// A flat band over everything between the bars. A click beside the text or `esc` closes it.
    fn sheet(&self, h: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("sheet")
            .absolute()
            .left_0()
            .top(px(TOP))
            .w_full()
            .h(px(h))
            .bg(color(Role::Surface))
            .border_t_1()
            .border_b_1()
            .border_color(color(Role::Ground))
            .px(px(48.))
            .py(px(32.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .occlude()
            .child(
                words(13., Role::Dim)
                    .id("close")
                    .absolute()
                    .right(px(24.))
                    .top(px(16.))
                    .cursor_pointer()
                    .hover(|s| s.text_color(color(Role::Ink)))
                    .on_click(cx.listener(|this, _, _, cx| this.leave(cx)))
                    .child("esc  close"),
            )
    }

    // ---- help ----

    fn help(&self, cx: &mut Context<Self>) -> AnyElement {
        let keys = [
            ("1 to 5, tab", "five ways to look at the same dots"),
            ("arrows, h j k l", "move to another dot"),
            ("enter, esc", "open, go back"),
            ("space", "what needs me"),
            ("f", "answer decisions, one after the other"),
            ("t", "tell an agent something"),
            ("a b c d", "press a button or choose an answer"),
            ("s, u", "later, undo within five seconds"),
            ("[ ]", "another phase in Course, older rounds in Rounds"),
            (". and /", "next task being worked on, find a task"),
            ("q", "quit"),
        ];
        let live = |s| {
            let d = div().size(px(14.)).rounded_full().flex_none();
            match s {
                Standing::Later => d.size(px(10.)).mx(px(2.)).bg(color(Role::Later)),
                Standing::Blocked => d.border_1().border_dashed().border_color(color(Role::Mist)),
                Standing::Ready => d.border_1().border_color(color(Role::Straw)),
                Standing::Doing => d.bg(color(Role::Straw)),
                Standing::Review => d.border_1().border_color(color(Role::Straw)).flex().items_center().justify_center().child(div().size(px(6.)).rounded_full().bg(color(Role::Straw))),
                Standing::Done => d.bg(color(Role::Settled)),
            }
        };
        let legend = [
            (live(Standing::Later), "Later: its phase has not opened"),
            (live(Standing::Blocked), "Blocked: waits for something"),
            (live(Standing::Ready), "Ready to start"),
            (live(Standing::Doing), "Being worked on now"),
            (live(Standing::Review), "In review"),
            (live(Standing::Done), "Done"),
            (live(Standing::Done).bg(color(Role::Person)), "Orange is you: yours to do, or your answer is needed"),
        ];
        let rounds = [(Call::OnCourse, "On course: moved what the phase needs"), (Call::Side, "Side work: real, but not needed now"), (Call::Off, "Off course: outside the task or the plan")];
        self.sheet(self.frame.h - TOP - BOTTOM, cx)
            .child(display(24.).child("Every dot is a task. It moves right as it gets done."))
            .child(
                div()
                    .flex()
                    .mt(px(24.))
                    .child(div().w(relative(0.52)).flex().flex_col().gap(px(8.)).children(keys.map(|(k, what)| {
                        div().flex().child(words(15., Role::Ink).font_weight(FontWeight::SEMIBOLD).w(px(150.)).flex_none().child(k)).child(words(15., Role::Mist).min_w_0().child(what))
                    })))
                    .child(
                        div()
                            .w(relative(0.48))
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .children(legend.map(|(d, what)| div().flex().items_center().gap(px(12.)).child(d).child(words(15., Role::Mist).min_w_0().child(what))))
                            .child(heading("Rounds"))
                            .children(rounds.map(|(c, what)| {
                                div().flex().items_center().gap(px(12.)).child(call_mark(c).mx(px(2.))).child(words(15., Role::Mist).min_w_0().child(what))
                            })),
                    ),
            )
            .into_any_element()
    }

    // ---- tell and find ----

    fn lines_above(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let empty = self.input.read(cx).content.is_empty();
        let list = div().absolute().left_0().bottom(px(BOTTOM)).w_full().bg(color(Role::Surface)).px(px(PAD)).py(px(8.)).occlude();
        let row = |i: usize, on: bool| {
            div().id(("line", i)).h(px(32.)).flex().items_center().gap(px(10.)).px(px(8.)).mx(px(-8.)).rounded(px(6.)).cursor_pointer().text_size(px(15.)).text_color(color(Role::Ink)).hover(|s| s.bg(color(Role::Line))).when(on, |d| d.bg(color(Role::Line)))
        };
        match &self.mode {
            Mode::Tell { pick, .. } if empty => {
                let ready = self.ready_lines();
                (!ready.is_empty()).then(|| {
                    list.children(ready.into_iter().enumerate().map(|(i, l)| {
                        let text = l.clone();
                        row(i, *pick == Some(i)).on_click(cx.listener(move |this, _, w, cx| this.send(Some(text.clone()), w, cx))).child(l)
                    }))
                    .into_any_element()
                })
            }
            Mode::Find { pick } if !empty => {
                let found = self.found(cx);
                if found.is_empty() {
                    return Some(list.child(words(15., Role::Mist).child("No task has that in its title.")).into_any_element());
                }
                Some(
                    list.children(found.into_iter().enumerate().filter_map(|(i, id)| {
                        let t = self.snap.task(&id)?;
                        Some(
                            row(i, *pick == i)
                                .on_click(cx.listener(move |this, _, w, cx| this.open_found(&id, w, cx)))
                                .child(dot(t))
                                .child(t.task.title.clone())
                                .child(words(13., Role::Dim).child(t.standing_text.clone())),
                        )
                    }))
                    .into_any_element(),
                )
            }
            _ => None,
        }
    }

    // ---- focus mode ----

    fn focus_view(&self, l: &Layout, now: Instant, cx: &mut Context<Self>) -> AnyElement {
        let f = self.frame;
        let base = div().absolute().top(px(TOP)).left_0().w_full().h(px(f.h - TOP)).bg(color(Role::Ground));
        let Mode::Focus(a) = &self.mode else { return base.into_any_element() };
        let Some(d) = self.asking() else {
            let line = match a.freed {
                0 => "All answered.".to_string(),
                1 => "All answered. 1 task unlocked.".into(),
                n => format!("All answered. {n} tasks unlocked."),
            };
            return base.flex().flex_col().gap(px(16.)).items_center().justify_center().child(display(32.).child(line)).children(self.hold.as_ref().map(|h| self.undo_line(&h.text, cx))).into_any_element();
        };
        let slide = self.slide(now);
        let options = d.decision.options.iter().enumerate().zip(&l.focus.options).map(|((i, o), r)| {
            let chosen = a.chosen == Some(i);
            let on = a.pick == i && a.chosen.is_none();
            let (title, sub) = if chosen { (Role::Ground, Role::Ground) } else { (Role::Ink, Role::Mist) };
            div()
                .id(("option", i))
                .absolute()
                .left(px(r.x + slide))
                .top(px(r.y - TOP))
                .w(px(r.w))
                .h(px(r.h))
                .rounded(px(10.))
                .border_1()
                .border_color(color(if on { Role::Straw } else if chosen { Role::Person } else { Role::Surface }))
                .bg(color(if chosen { Role::Person } else { Role::Surface }))
                .cursor_pointer()
                .when(!chosen, |d| d.hover(|s| s.border_color(color(Role::Mist))))
                .px(px(16.))
                .flex()
                .items_center()
                .gap(px(16.))
                .on_click(cx.listener(move |this, _, _, cx| this.answer(Some(i), cx)))
                .child(words(15., if chosen { Role::Ground } else { Role::Dim }).flex_none().child(["a", "b", "c", "d"][i.min(3)]))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(words(17., title).truncate().child(o.title.clone()))
                        .when(!o.then.is_empty(), |d| d.child(words(13., sub).truncate().child(o.then.clone()))),
                )
                .when(i == d.decision.recommended && !chosen, |d| d.child(words(13., Role::Straw).flex_none().child("Recommended")))
        });
        let g = &l.focus;
        let hint = if d.decision.options.is_empty() {
            "enter answer   esc leave".to_string()
        } else {
            let last = ["a", "b", "c", "d"][(d.decision.options.len() - 1).min(3)];
            format!("a to {last} choose   enter take the highlighted one   s later   esc leave")
        };
        let x = (f.w - 640f32.min(f.w - 2. * PAD)) / 2.;
        base.children(options)
            .when(d.decision.options.is_empty(), |b| {
                b.child(
                    words(17., Role::Ink)
                        .absolute()
                        .left(px(g.input.x))
                        .top(px(g.input.y - TOP))
                        .w(px(g.input.w))
                        .h(px(g.input.h))
                        .rounded(px(10.))
                        .bg(color(Role::Surface))
                        .px(px(16.))
                        .flex()
                        .items_center()
                        .child(self.input.clone()),
                )
            })
            .child(
                div().absolute().left(px(x)).top(px(g.hint_y - TOP - 10.)).child(match &self.hold {
                    Some(h) => self.undo_line(&h.text, cx).into_any_element(),
                    None => words(13., Role::Dim).child(hint).into_any_element(),
                }),
            )
            .into_any_element()
    }

    /// A new question comes in from the right.
    fn slide(&self, now: Instant) -> f32 {
        match &self.mode {
            Mode::Focus(a) if !self.still && a.answered > 0 && a.chosen.is_none() => 60. * (1. - (since(a.since, now) / 0.25).clamp(0., 1.)).powi(3),
            _ => 0.,
        }
    }

    fn buttons(&self, l: &Layout, alpha: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let at = l.buttons.filter(|_| self.view == View::You && !matches!(self.mode, Mode::Focus(_)))?;
        let items = self.items();
        let a = items.get(self.item_ix())?;
        Some(
            div()
                .absolute()
                .left(px(at.x))
                .top(px(at.y))
                .opacity(alpha)
                .flex()
                .items_center()
                .gap(px(12.))
                .children(a.actions.iter().enumerate().map(|(i, x)| {
                    button(("act", i), if i == 0 { "enter" } else { ["a", "b", "c", "d"][i.min(3)] }, &x.label, i == 0).on_click(cx.listener(move |this, _, w, cx| {
                        cx.stop_propagation();
                        this.press(i, w, cx)
                    }))
                }))
                .child(words(13., Role::Dim).ml(px(8.)).child("s  later"))
                .into_any_element(),
        )
    }
}

fn sentence(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

impl Render for Be9 {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        if self.prepare(window, now) {
            window.request_animation_frame();
        }
        let f = self.frame;
        let l = self.now_layout.clone();
        let old = self.old_layout.clone();
        let in_focus = matches!(self.mode, Mode::Focus(_));

        // Words and lines leave first, the dots travel, then the new words come.
        let t = since(self.changed, now);
        let leaving = (1. - t / 0.12).clamp(0., 1.);
        let coming = if self.still { (t / 0.12).clamp(0., 1.) } else { ((t - 0.3) / 0.25).clamp(0., 1.) };
        let looks = self.looks(now);
        let runner = self.runner_at();
        let label = self.hover.as_ref().filter(|h| !in_focus || l.dot(h).is_some_and(|d| d.shown)).and_then(|h| {
            let (task, d) = (self.snap.task(h)?, l.dot(h)?);
            let measure = |t: &str, s: f32, b: bool| f32::from(paint::shape(t, s, b, false, gpui::black(), window).width());
            let w = measure(&task.task.title, 15., true);
            let mut bounds = f.field;
            if in_focus {
                bounds = layout::Rect::new(PAD, TOP, f.w - 2. * PAD, f.h - TOP);
            }
            let (at, align) = layout::label_spot(d.at, d.r + 4., w, &layout::busy(&l, h, &measure), bounds);
            Some(layout::Text { at, align, text: task.task.title.clone(), size: 15., bold: true, display: false, role: Role::Ink, patch: true })
        });
        let mut wake = Layout::default();
        layout::wake(&self.snap, f.w - 480., &mut wake);
        let shift = self.wake_moved.filter(|_| !self.still).map_or(0., |w| 12. * (1. - (since(w, now) / 0.3).clamp(0., 1.)));
        for d in wake.draws.iter_mut() {
            if let layout::Shape::Solid(at, _) | layout::Shape::Circle(at, _) = &mut d.shape {
                at.x += shift;
            }
        }
        let count = self.items().len();
        let pop = self.count_rose.filter(|_| !self.still).map_or(1., |c| 1. + 0.25 * ((since(c, now) / 0.4).clamp(0., 1.) * std::f32::consts::PI).sin());
        let flying = self.message.as_ref().and_then(|(start, id)| {
            let t = 1. - (1. - (since(*start, now) / 0.4).clamp(0., 1.)).powi(3);
            let to = self.dot_now(id, now)?.0;
            let from = p(f.w * 0.3, f.h - BOTTOM / 2.);
            Some(p(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t))
        });
        let slide = self.slide(now);
        let covered = matches!(self.mode, Mode::Open | Mode::Help);
        let mut picture = (*l).clone();
        if slide > 0. {
            picture.texts.iter_mut().for_each(|t| t.at.x += slide);
        }

        let drawing = canvas(
            |_, _, _| (),
            move |_, _, window, cx| {
                if !covered {
                    if let Some(o) = &old {
                        paint::under(o, leaving, window);
                    }
                    paint::under(&picture, coming, window);
                    if let Some(gone) = runner {
                        paint::runner(&picture.runner, gone, coming, window);
                    }
                    looks.iter().for_each(|d| paint::look(d, window));
                    if let Some(o) = &old {
                        paint::over(o, leaving, window, cx);
                    }
                    paint::over(&picture, coming, window, cx);
                    if let Some(t) = &label {
                        paint::text(t, 1., Role::Surface, window, cx);
                    }
                    if let Some(at) = flying {
                        paint::spot(at, 4., Role::Person, window);
                    }
                }
                paint::under(&wake, 1., window);
                paint::over(&wake, 1., window, cx);
                let at = p(f.w - 36., 28.);
                if count > 0 {
                    paint::spot(at, 10. * pop, Role::Person, window);
                    let t = layout::Text { at, align: layout::Align::Center, text: count.to_string(), size: 13., bold: true, display: false, role: Role::Ground, patch: false };
                    paint::text(&t, 1., Role::Person, window, cx);
                } else {
                    paint::hollow(at, 10., Role::Mist, window);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let key = SharedString::from("Be9");
        div()
            .key_context(key.as_ref())
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .bg(color(Role::Ground))
            .font_family(SANS)
            .text_color(color(Role::Ink))
            .on_action(cx.listener(Self::minimize))
            .on_action(cx.listener(Self::close))
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(Self::point))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::click))
            .when(self.hover.is_some() || self.hover_target, |d| d.cursor_pointer())
            .child(self.top_bar(cx))
            .when(in_focus, |d| d.child(self.focus_view(&l, now, cx)))
            .when(!in_focus, |d| d.child(self.card(cx)).children(self.buttons(&l, coming, cx)).child(self.bottom_bar(cx)))
            .child(drawing)
            .children(match self.mode {
                Mode::Open => self.card_open(cx),
                Mode::Help => Some(self.help(cx)),
                _ => None,
            })
            .children(self.lines_above(cx))
    }
}
