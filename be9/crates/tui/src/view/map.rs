//! 3 Map: what the project is made of, each part's job, and where work is landing.

use super::pane::Pane;
use crate::app::Hit;
use crate::text::{count, cut, list, width};
use be9_core::{Standing, TaskView};
use ratatui::style::Style;

struct Pod<'a> {
    id: String,
    name: String,
    depth: usize,
    landed: usize,
    tasks: Vec<&'a TaskView>,
}

pub fn draw(p: &mut Pane) {
    let app = p.app;
    let t = &app.theme;
    let mut pods: Vec<Pod> = app
        .snap
        .modules
        .iter()
        .map(|m| Pod {
            id: m.module.id.clone(),
            name: m.module.name.clone(),
            depth: m.depth,
            landed: m.recent_rounds,
            tasks: app.module_tasks(&m.module.id),
        })
        .collect();
    if pods.is_empty() {
        return p.sentence("No modules yet. They appear when the plan names them.");
    }
    let loose = app.module_tasks("");
    if !loose.is_empty() {
        pods.push(Pod { id: String::new(), name: "In no module".into(), depth: 0, landed: 0, tasks: loose });
    }
    pods.sort_by(|a, b| a.depth.cmp(&b.depth).then(a.id.is_empty().cmp(&b.id.is_empty())).then(a.name.cmp(&b.name)));

    let mut busy: Vec<&Pod> = pods.iter().filter(|p| p.landed > 0).collect();
    busy.sort_by_key(|p| std::cmp::Reverse(p.landed));
    busy.truncate(2);
    let names: Vec<String> = busy.iter().map(|p| p.name.clone()).collect();
    let busy: Vec<String> = busy.iter().map(|p| p.id.clone()).collect();
    let n = count(app.snap.modules.len(), "module", "modules");
    p.sentence(&if names.is_empty() { format!("{n}. No work has landed yet.") } else { format!("{n}. Work is landing in {}.", list(&names)) });

    let here = app.selected().map(|s| s.task.module.clone());
    let module = here.as_deref().and_then(|m| app.snap.module(m));
    let name_of = |ids: &[String]| list(&ids.iter().filter_map(|i| app.snap.module(i)).map(|m| m.module.name.clone()).collect::<Vec<_>>());
    let mut y = 2;
    if let Some(m) = module {
        let mut about = if m.module.job.is_empty() { format!("{}.", m.module.name) } else { format!("{}: {}", m.module.name, m.module.job) };
        if !m.module.needs.is_empty() {
            about += &format!(" Builds on {}.", name_of(&m.module.needs));
        }
        if !m.needed_by.is_empty() {
            about += &format!(" Holds up {}.", name_of(&m.needed_by));
        }
        y = p.para(1, y, p.w() - 2, 2, &about, Style::new().fg(t.mist));
    }
    y = y.max(4) + 1;

    // How the pod relates to the selected one: work flows from left to right.
    let feeds = |id: &str| module.is_some_and(|m| m.module.needs.iter().any(|n| n == id));
    let fed = |id: &str| module.is_some_and(|m| m.needed_by.iter().any(|n| n == id));
    let columns = pods.iter().map(|p| p.depth).max().unwrap_or(0) as i32 + 1;
    let col = (p.w() - 1) / columns;
    let per = ((col - 3) / 2).clamp(1, 10) as usize;
    let height = |pod: &Pod| 2 + pod.tasks.len().div_ceil(per).max(1) as i32;
    let tallest = (0..columns).map(|c| pods.iter().filter(|p| p.depth as i32 == c).map(height).sum::<i32>()).max().unwrap_or(0);
    let widest = pods.iter().map(|p| width(&p.name)).max().unwrap_or(0) + 7;
    if p.w() < 78 || p.h() < 24 || col < widest.min(26) || y + 1 + tallest > p.h() {
        return lines(p, y, &pods, here.as_deref(), &busy);
    }

    for (i, h) in ["foundations", "built on them", "built on those", "and so on"].iter().enumerate().take(columns as usize) {
        p.put(1 + i as i32 * col, y, h, t.dim);
    }
    let start = y + 2;
    let mut bottoms = vec![start; columns as usize];
    // Spare rows become air between the pods.
    let most = bottoms.iter().enumerate().map(|(c, _)| pods.iter().filter(|p| p.depth == c).count()).max().unwrap_or(1) as i32;
    let air = ((p.h() - start - tallest) / most.max(1)).clamp(0, 2);
    for pod in &pods {
        let x = 1 + pod.depth as i32 * col;
        let y = bottoms[pod.depth];
        bottoms[pod.depth] += height(pod) + air;
        let on = here.as_deref() == Some(&pod.id);
        let related = on || feeds(&pod.id) || fed(&pod.id);
        let color = if busy.contains(&pod.id) { t.straw } else if related { t.ink } else { t.dim };
        let mut nx = x;
        if fed(&pod.id) {
            nx = p.put(x, y, "━▶ ", t.mist);
        }
        let name = cut(&pod.name, col - (nx - x) - 3);
        p.hit(x, y, col - 1, Hit::Module(pod.id.clone()));
        if on {
            nx = p.bold(nx, y, "[", t.ink);
            nx = p.bold(nx, y, &name, color);
            nx = p.bold(nx, y, "]", t.ink);
        } else {
            nx = p.put(nx, y, &name, color);
        }
        if feeds(&pod.id) || (on && module.is_some_and(|m| !m.needed_by.is_empty())) {
            let n = x + col - nx - 3;
            if n > 0 {
                p.put(nx + 1, y, &format!("{}▶", "━".repeat(n as usize)), t.mist);
            }
        }
        if pod.tasks.is_empty() {
            p.put(x, y + 1, "no tasks yet", t.dim);
        }
        for (i, task) in pod.tasks.iter().enumerate() {
            p.dot(x + 1 + (i % per) as i32 * 2, y + 1 + (i / per) as i32, task, false);
        }
    }
}

/// One line per module, when there is no room for the drawing.
fn lines(p: &mut Pane, y: i32, pods: &[Pod], here: Option<&str>, busy: &[String]) {
    let t = &p.app.theme;
    let name_w = pods.iter().map(|p| width(&p.name)).max().unwrap_or(0).min(p.w() * 45 / 100);
    let x = name_w + 5;
    let room = ((p.h() - y).max(1)) as usize;
    let at = pods.iter().position(|q| Some(q.id.as_str()) == here).unwrap_or(0);
    let from = if pods.len() <= room { 0 } else { at.saturating_sub(room / 2).min(pods.len() - room) };
    for (i, pod) in pods.iter().skip(from).take(room).enumerate() {
        let y = y + i as i32;
        let on = here == Some(pod.id.as_str());
        let done = pod.tasks.iter().filter(|t| t.standing == Standing::Done).count();
        let tail = format!("{done} of {}", pod.tasks.len());
        let end = p.right(y, &tail, t.dim);
        let name = cut(&pod.name, name_w);
        let color = if busy.contains(&pod.id) { t.straw } else { t.ink };
        p.hit(0, y, x - 1, Hit::Module(pod.id.clone()));
        if on {
            p.bold(1, y, "▸", t.ink);
            p.bold(3, y, &name, color);
        } else {
            p.put(3, y, &name, color);
        }
        let room = end - x - 1;
        let tight = pod.tasks.len() as i32 * 2 > room;
        for (i, task) in pod.tasks.iter().enumerate() {
            let dx = i as i32 * if tight { 1 } else { 2 };
            if dx < room {
                p.dot(x + dx, y, task, tight);
            }
        }
    }
}
