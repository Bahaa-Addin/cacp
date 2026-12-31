//! The log: what happened, one JSON object per line. Nothing is ever rewritten.

use crate::plan::{Decision, Status};
use serde::{Deserialize, Serialize};

/// One turn of an agent: from an instruction to the moment it stops.
/// Holds counts and paths, never the agent's text.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Round {
    /// Stable, so that reading the same transcript twice never counts a round twice.
    pub id: String,
    pub tool: String,
    pub session: String,
    pub task: Option<String>,
    pub started: i64,
    pub ended: i64,
    /// Changed files, relative to the project. A path outside the project stays absolute.
    pub files: Vec<String>,
    /// How many commands the agent ran.
    pub commands: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FindingLevel {
    /// The phase cannot ship with this.
    Blocks,
    /// A known gap: accepted, fixed alongside or later.
    Gap,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Event {
    Status { task: String, status: Status },
    Round(Round),
    Ask { decision: Decision },
    Answer { decision: String, choice: Option<usize>, #[serde(default)] note: String },
    /// Takes back an answer.
    Reopen { decision: String },
    Finding { task: String, text: String, level: FindingLevel },
    /// The task gets this many more rounds than its limit.
    Allow { task: String, rounds: u32 },
    /// The person saw the drift and chose to let it run. Drift is judged on later rounds only.
    Accept,
    /// `be9 check` ran the task's commands.
    Check { task: String, passed: u32, total: u32 },
    /// The person shipped the phase. The next one opens.
    Ship { phase: String },
    /// Opens a phase without shipping anything.
    Phase { phase: String },
    Link { session: String, task: String },
    /// An instruction the person passed on. Only its target is kept, not its words.
    Told { tool: String, session: String, task: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub at: i64,
    /// "you", or the name of the tool that wrote it.
    #[serde(default)]
    pub by: String,
    #[serde(flatten)]
    pub event: Event,
}
