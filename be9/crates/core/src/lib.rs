//! Be9 core. Three layers, one direction:
//!
//! 1. [`plan`]: what the person intends, in `.be9/*.toml`, written by hand or imported.
//! 2. [`log`]: what happened, in `.be9/log.jsonl`, append-only.
//! 3. [`snapshot`]: what it means now. Every number and sentence a view shows comes from here,
//!    so the CLI, the terminal view and the desktop app can never disagree.
//!
//! The core does no network calls and starts no processes. Talking to agents is `be9-adapters`.

pub mod judge;
pub mod log;
pub mod plan;
pub mod sample;
pub mod snapshot;
pub mod store;

pub use judge::{Call, Course, Heading, Judged};
pub use log::{Entry, Event, FindingLevel, Round};
pub use plan::{Decision, Limits, Module, Owner, Phase, Plan, Project, Size, Status, Task, Weight};
pub use snapshot::{
    Act, Action, Attention, DecisionView, Kind, ModuleView, Observation, PhaseView, Session, SessionState,
    Snapshot, Standing, TaskView, Told,
};
pub use store::Store;

/// Seconds since 1970.
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// "now", "4 min", "3 hours", "2 days".
pub fn duration(secs: i64) -> String {
    let plural = |n: i64, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
    match secs.max(0) {
        0..60 => "now".into(),
        s @ 60..3600 => format!("{} min", s / 60),
        s @ 3600..172_800 => plural(s / 3600, "hour"),
        s => plural(s / 86_400, "day"),
    }
}
