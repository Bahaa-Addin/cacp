# Be9

Benign Autonomy: a control plane over the coding agents and orchestrators you already use. Claude Code, Codex, T3 Code
and Orca do the work. Be9 keeps the plan, watches every round, judges it by fixed rules, and shows you the few things
that need you.

![The Course perspective](docs/course.png)

## Try it

Needs the current stable Rust. On a Mac, the desktop app also needs Xcode's command line tools.

```
cd be9
cargo install --path crates/cli
cargo install --path crates/desktop

be9 --sample          # the terminal view, on a made-up project
be9 app --sample      # the same in the desktop app
```

Then, in your own project:

```
be9 init --from PLAN.md --intent "One sentence on what this is for."
be9 doctor            # which agent tools it can see
be9
```

`--from` reads a plain checklist (`## Phase`, `- [ ] task`) or task cards and tables. Without it, open `be9`, press
`t`, and say what you want built. `be9 help` lists every command and `be9 format` explains the plan file.

## One drawing, five perspectives

Every task is one dot, and it is the same dot everywhere. Keys `1` to `5` rearrange the same dots:

| Key | Perspective | Answers |
|---|---|---|
| `1` | Course | How close is this phase to shipping, and is effort going to what matters? |
| `2` | Chain | What holds this up, and what does it unlock? |
| `3` | Map | What is the project made of, and where is work landing? |
| `4` | Rounds | What did the agents do, and how was each round judged? |
| `5` | You | What needs me, most important first? |

Orange always means the person. `space` jumps to what needs you, `f` answers decisions one at a time, `t` tells an
agent something, `u` takes back the last action for five seconds. [DESIGN.md](DESIGN.md) has the whole visual language.

## How a round is judged

No model is asked. The same plan and log always give the same call, and each call carries its reason.

| Call | When |
|---|---|
| on course | It moved a core task of the open phase, or no core task was waiting. |
| side work | Polish while core tasks are open; support while core tasks are ready and not started; a later phase; a finished task; a task past its round limit; or work tied to no task. |
| off course | More than half of the changed files are outside the task's part, or it is tied to no task and outside every part of the phase. |

From the last 12 rounds: **drifting** when more than 40% were not on course, **stalled** after 48 quiet hours,
**ready to ship** when every core task is done, whatever polish is left. A task past its limit (3, 5 or 8 rounds by size)
asks you to stop it and keep the rest as a known gap. Every number can be changed in the plan under `[limits]`.

`be9 judge` gives the same verdict as an exit code. To let Claude Code hear it before each prompt, and only when off
course, add this to the project's `.claude/settings.json`:

```json
{ "hooks": { "UserPromptSubmit": [ { "hooks": [ { "type": "command", "command": "be9 hook" } ] } ] } }
```

## Where things live

`.be9/project.toml` is the plan. `.be9/log.jsonl` is what happened, one line per event, never rewritten. It holds file
paths and counts, and the words of decisions, gaps and answers, but never an agent's messages or your instructions.
Commit both to share them, or ignore the folder to keep them to yourself. Be9 has no server and sends nothing anywhere;
the agents it starts talk to their own services as usual, and what they print is kept in `.be9/run/`, which git ignores.

| Crate | Job |
|---|---|
| `core` | The plan, the log, the rules, and the one snapshot every view draws |
| `adapters` | One door per tool: read sessions, pass on an instruction, start work; and the plan importer |
| `cli`, `tui`, `desktop` | The three ways in |

## Known gaps

- T3 Code and Orca do not report file changes. Be9 judges their work only when the agent inside is Claude Code or Codex.
- Agents that Be9 starts run without a terminal under your normal permission settings. One that has to ask for a
  permission stops there, so allow edits in that tool's own settings first.
- A Claude Code or Codex session in the middle of a round cannot be told anything until it stops.
- Commands reserved for the person refuse to run without a terminal. That stops an agent by habit, not by force: an
  agent that can write files can also write to the log.
