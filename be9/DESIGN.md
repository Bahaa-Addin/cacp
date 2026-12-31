# Be9 design: The Field
One drawing, used everywhere: **every task is one dot, and it is always the same dot.** Work moves left to right toward a ship gate. A perspective is only a different arrangement of the same dots; pressing a key makes them travel to their new places. Orange is the person and nothing else. There is no red, no purple, no card grid.

## 1. The dot (identical in all perspectives)
| Property | Desktop (GPUI canvas) | TUI glyph |
|---|---|---|
| size S / M / L | radius 5 / 7 / 9 px | not drawn (shown in the Card) |
| later | solid, radius minus 2, `later` colour | `·` |
| blocked | 1.5px dashed ring (4 on, 3 off), `mist` | `◌` |
| ready | 1.5px ring, `straw`, hollow | `○` |
| doing | solid `straw`, breathing | `◉` |
| review | 1.5px `straw` ring plus solid centre at 40% of radius | `◎` |
| done | solid `settled` | `●` |
| owned by the person | same shape, drawn in `person` instead of straw | same glyph in `person` |
| in the attention queue | extra 2px `person` ring at radius + 4 | glyph in `person`, bold |
| selected | 2px `ink` ring at radius + 4, title label beside it | `[◉]` bold |
| rounds used / limit (doing only) | 1.5px `straw` arc at radius + 2.5, from 12 o'clock clockwise, sweep = used / limit, capped at full | Card only: `●●●●○○` |

Weight (core, support, polish) is never colour. It is always distance from the course line. Draw dots as quads with corner radius equal to the radius; rings and arcs as stroked paths.

## 2. Palette (dark is the only theme in v1; TUI uses the same values as 24-bit colour and sets its own background)
| Role | Hex | Use |
|---|---|---|
| `ground` | #14251c | window and terminal background |
| `surface` | #20372b | Card, top bar, bottom bar, option rows |
| `line` | #35523f | lane dividers, pod outlines, idle links (never text) |
| `ink` | #f6f7ea | primary text, selection ring, off course marks (hollow) |
| `mist` | #c3d0b8 | secondary text, side work marks, blocked rings |
| `dim` | #8fa391 | lane labels, hints, timestamps (4.7:1 on surface, 5.9:1 on ground) |
| `straw` | #dfe076 | agents' live work: ready, doing, review, on course, course line, gate |
| `settled` | #9aa85a | done dots, done links |
| `later` | #5f7a68 | later dots only (never text) |
| `person` | #ff5a26 | the person: needs you, yours, you did it. Nothing else, ever |

Orange text is allowed on `ground` only (5.1:1). On `surface` use an orange dot plus `ink` text. The primary button is `person` fill with `ground` text; every other button is a 1.5px `mist` outline with `ink` text. Buttons are full-radius, 36px tall, 16px side padding. Terminals without truecolor use the 256-colour indexes straw 186, settled 143, mist 151, dim 108, person 202, and keep the terminal's own background.

## 3. Type and spacing
Funnel Display 600 for 32 / 24 / 20 px (question in focus mode / the one sentence at the top of each perspective / task title in the Card and project name). Funnel Sans 400 and 600 for 17 / 15 / 13 px (option titles / body and labels on dots / hints and lane labels). Nothing below 13px. Line height 1.3. Letter spacing -0.02em on Display only. Spacing steps: 4, 8, 12, 16, 24, 32, 48. Outer padding 24. No shadows. No rounded panels: the Card and the bars are flat bands of `surface` that touch the window edge. Inputs have radius 10.

## 4. Frame at 1280x800
- Top bar: y 0 to 56, `surface`. Project name 20px at x 24. Intent 15px `mist`, one line, from 16px after the name to x 760, ellipsis.
- The Wake (section 6) sits in the top bar from x 800 to the right edge.
- Canvas: x 0 to 920, y 56 to 756. Each perspective draws inside the field rectangle x 24 to 896, y 152 to 712 (872x560). The one sentence of the perspective is 24px Display at x 24, baseline y 104; nothing else goes above the field.
- Card: x 920 to 1280, y 56 to 756, `surface`, padding 24. It always shows the selected task, in this order: title 20px; `phase · module · size · weight` 13px `dim`; standing sentence 15px with the rounds dots; who is on it and when; the module's one-line job 15px `mist`; Needs (up to 3 dot plus title rows); Unlocks (up to 3); Known gaps (up to 3 lines); last round's call and reason. `enter` expands the Card over the canvas with full lists and every round of the task. With no task selected the Card shows the open phase: name, promise, core done of total as a dot row, known gaps.
- Bottom bar: y 756 to 800, `surface`. Left: `1 Course  2 Chain  3 Map  4 Rounds  5 You`, the active one in `ink` 600 with a 2px straw underline, the rest `dim`. Right: `t tell   space what needs me   ?`. The bar becomes the Tell line (section 9).

Selection is one task id, global. It defaults to the task of the top attention item, else the most recently active doing task. Every perspective opens already centred on it.

## 5. The five perspectives
### 1 Course: how close the open phase is to shippable, and whether effort is going to what matters
- Field split into three lanes, top to bottom: core y 152 to 432, support y 432 to 600, polish y 600 to 712. 1px `line` dividers, lane name 13px `dim` at the left of each divider.
- Phases are columns in order. The open phase (default: the current one; `[` and `]` change it) is wide; every other phase is collapsed to `min(64, (872 - 480) / (n - 1))` px, dots radius 3 at pitch 10, with only `P1`, `P2` above it. The open phase therefore is never narrower than 480px.
- The open phase has five equal sub-columns, left to right: waiting (later and blocked), ready, doing, review, done. A dot literally moves right as it progresses. Sub-column names 13px `dim` at y 136.
- Dots pack on a 22px pitch inside their cell. In the core lane rows fill outward from the course line (offsets 0, -22, +22, -44 ...); in support and polish they fill top down.
- Course line: 2px `straw` at 40% alpha, y 292, from x 24 to the ship gate, ending in a filled chevron 10px long. Ship gate: 2px `straw` vertical at the right edge of the open phase, spanning the core lane only. Support and polish do not touch the gate, which is the point.
- Large: the sentence `{phase}: {promise}` and, right aligned on the same baseline in 15px, `{n} core to ship`. Hidden until asked: titles (only the selected dot and any dot under the pointer show one), collapsed phases' detail, known gaps (Card).
- Motion: doing dots breathe (radius plus or minus 1px, sine, 2.4s). When a round lands on a task its dot emits one ring, radius r to r + 10, 600ms, fading, coloured by the call (`straw`, `mist`, `ink`). A standing change moves the dot to its new cell in 500ms ease-out; neighbours reflow in 300ms. When every core dot is in done, the gate brightens to 100% and the chevron pulses once per 2s.
- Empty and first run (this is what a new project opens on): lanes, course line and gate are still drawn. Three example dots sit on the line with labels: `A dot is a task.` `It moves right as it gets done.` and an orange one `Orange means it needs you.` Sentence: `No plan yet. Press t and say what you want built.` The Wake reads `▷ Just starting` with the hollow ring. These three dots are the whole tutorial: they go when the first real task exists and stay under `?`. The first thing the core queues (usually confirming the intent) arrives as the first orange dot, so a new user's first key is `space`.

### 2 Chain: what holds up what, around the selected task
- Five columns with centres at x 80, 270, 460, 650, 840: needs of needs, needs, selected, unlocks, what those unlock. Row pitch 36, vertically centred on y 400, at most 12 rows per column, then `+{n} more`.
- Each dot has its title to the right, 13px, 24 characters then ellipsis; the selected one 15px 600.
- Links are cubic curves from the right edge of one dot to the left edge of the next, control points 60px out horizontally, 1.5px. Done need: `settled`. Unmet need: dashed `mist`. The longest unfinished chain to the gate: solid `straw`, with one radius-2 dot running along it left to right every 3s at 240px per second.
- A decision holding the task is an orange dot in the needs column with the question as its title and a dashed orange link.
- Beyond two hops: `◂ {n} further back` at x 24 and `{n} further on ▸` right aligned at x 896, y 136.
- Every other task waits in the rest strip, y 680 to 712: radius 3, pitch 10, ordered by phase then standing, a 12px gap between phases. Clicking one selects it and the chain reforms around it.
- Large: the sentence, for example `Round judge waits on 1 decision. It unlocks 2 tasks, then 4 more.` Hidden: all links outside the neighbourhood (never drawn). Left and right walk the chain; up and down move within a column.
- Empty: `Nothing depends on anything yet.` and the rest strip only.

### 3 Map: what the project is made of, each module's job, and where work is landing
- One pod per module: a 1.5px `line` circle. Column = dependency depth (modules that depend on nothing at the left, dependents to the right), rows sorted by name, pods centred in equal slots of the field. Pod radius `clamp(28 + 4 * sqrt(tasks), 36, 84)`, reduced so that it never exceeds 42% of its slot's smaller side.
- Task dots inside sit on a sunflower spiral from the pod centre: dot i at distance `9 * sqrt(i)` and angle `i * 137.5` degrees, radius 4 (3 when the pod holds more than 30), ordered done, review, doing, ready, blocked, later. A pod fills solid from its centre as its module completes.
- Name 15px `ink` under the pod. The one-line job shows under the name in 13px `mist` for the selected task's pod only, and always in the Card.
- Links: straight lines between pod edges, 1.5px, with a chevron at the dependent end. All at 25% `line` alpha except the selected pod's, which are `mist` at 100%.
- Where work lands: pod outline thickness runs from 1.5 to 4px by the pod's share of the last 20 rounds, in `straw`; each new round rings the outline once (600ms).
- Arrows move between pods and select that pod's most active task (doing, else review, else ready); `enter` steps through the dots inside the pod.
- Large: the sentence `{n} modules. Work is landing in {a} and {b}.` Hidden: jobs of unselected modules, task titles.
- Empty: `No modules yet. They appear when the plan names them.`

### 4 Rounds: what the agents actually did, and how each round was judged
- Sentence at the top is the course verdict with its deciding fact (section 10).
- Share bar under it: x 24 to 896, y 128 to 136. Three segments by share of recent rounds: on course solid `straw`, side work solid `mist`, off course `ink` outline only. A 1px `ink` tick 12px tall marks each threshold supplied by the core, with its label in 13px `dim` below. This bar and those ticks are the whole of "the facts behind the call"; no other gauges exist.
- One lane per session below, 64px each, up to 8, sorted by last activity; further idle sessions fold into `+{n} idle`. Lane label at x 24: tool 15px `ink`, task title 13px `mist`. Lane line 1px `line` from x 240 to 760.
- A round is a radius-5 mark at pitch 20, newest at x 760, 27 rounds visible (`[` and `]` page). On course: solid `straw` on the line. Side work: solid `mist`, 12px below the line. Off course: hollow `ink` ring, 24px below. A message the person sent is an orange dot on the line. Rounds of the selected task at 100% alpha, others at 55%.
- Lane end, x 784: session state. Working: breathing straw dot and `working`. Waiting: orange ring and `waiting`. Idle: `later` dot and `idle`. Then last activity, 13px `dim`.
- Left and right move a round cursor (the selection follows to that round's task); the Card then leads with that round: call, reason, files changed.
- Large: the verdict sentence. Hidden: reasons and file counts (Card), older rounds (paging).
- Empty: `No rounds yet. The first one appears here when an agent starts.`

### 5 You: everything that needs the person, in one ranked list
- Single column, x 24 to 896. The first item is open: kind 13px `dim` at x 24, title 24px Display at x 136, why 15px `mist`, `Unlocks {n} tasks` followed by those dots, then its 1 to 3 buttons (the first one primary). Every later item is one 56px row: orange dot, kind, title 15px, why 13px `mist`, unlock dots right aligned. Eight rows, then scroll.
- Kinds, as plain words: `Decision`, `Ship`, `Enough`, `Drift`, `Waiting`, `Stalled`, `Yours`.
- Moving down the list moves the global selection to that item's task. `enter` runs the primary action; on a Decision it opens focus mode. `a` `b` `c` press the buttons in order.
- In this perspective the field shrinks to the strip y 680 to 712 (same rest strip as Chain) so the dots stay in sight; the ones named by the open item lift 8px.
- Empty: one hollow `mist` ring, radius 10, and `Nothing needs you. {n} agents are working.`

## 6. The Wake (the persistent element)
Always in the top bar, also in focus mode. It answers both questions without being read.

- Left part, "are we on course": the last 12 rounds as radius-3 dots at pitch 12 from x 800, oldest first, on a 1px `line` baseline at y 24. Same grammar as Rounds: on course on the line in `straw`, side work 6px below in `mist`, off course 12px below as a hollow `ink` ring. A straight, level row means on course; a sagging row means drift. After the last dot, a chevron: level for on course; tilted 25 degrees down for drifting; replaced by a 2x10px bar for stalled; chevron touching a 2x16px straw gate for ready to ship; chevron alone with no dots for just starting. Then the heading in 15px `ink` 600 at x 960.
- Right part, "does anything need me": a radius-10 circle centred at x 1244, y 28. Filled `person` with the count in `ground` 13px 600 when the queue is not empty, with `{n} need you` in 15px to its left. A hollow `mist` ring and no label when it is empty. When the count rises the circle scales 1 to 1.25 to 1 over 400ms, once.
- Click the left part or press `4` for Rounds. Click the circle or press `space` to go to You with the top item open.
- TUI, right aligned on row 0: `●●●•●●●●●●●● ▶ On course   ● 3 need you`. On course `●` straw, side work `•` mist, off course `○` ink. Ending: `▶` on course, `↘` drifting, `‖` stalled, `▶║` ready to ship, `▷` just starting.

## 7. Decision focus mode (`f`, or `enter` on a Decision)
Everything leaves except the top bar. `ground` fills the window. One column 640px wide, centred (x 320 to 960):

- y 120: one dot per pending decision, radius 5, pitch 20. Answered `straw`, current `person`, remaining hollow `mist`.
- y 168: the question, 32px Display, up to 3 lines. Under it the why, 15px `mist`, up to 2 lines.
- Options: rows 64px tall, 8px apart, `surface`, radius 10. Key letter `a` `b` `c` `d` 15px `dim` at 16px in, title 17px `ink`, one-line consequence 13px `mist`. The recommended row starts highlighted (1.5px `straw` border) with the word `Recommended` in 13px `straw` at its right edge.
- Under the options: `Holds up {n} tasks` and their dots with orange rings; the pointer or `tab` shows titles.
- Last line, 13px `dim`: `a to d choose   enter take the highlighted one   s later   esc leave`.
- On answer: the row fills `person` with `ground` text for 200ms, the held dots lose their orange ring and travel 48px right (300ms), the next decision slides in from the right (250ms). `Answered. Press u to undo.` stays for 5s. After the last: `All answered. {n} tasks unlocked.` then back to the previous perspective after 1.2s or any key.

## 8. Keymap (identical in both apps)
| Key | Action |
|---|---|
| `1` to `5`, `tab` / `shift tab` | Course, Chain, Map, Rounds, You; next / previous perspective |
| arrows or `h` `j` `k` `l` | move the selection inside the perspective |
| `enter` / `esc` | open (expand the Card; in You, run the primary action) / back (close Card, Tell, focus mode, help) |
| `space` / `f` / `t` | what needs me (You, top item open) / decision focus mode / tell an agent |
| `a` `b` `c` `d` | press action 1 to 4 (You) or choose an option (focus mode) |
| `s` / `u` | later (skip this item) / undo the last answer or tell, within 5s |
| `[` `]` | previous / next: phase in Course, page of rounds in Rounds |
| `.` / `/` | jump to the next task an agent is working on now / find a task by title |
| `?` / `q` | keys and the dot legend / quit |

## 9. Tell
`t` turns the bottom bar into one input line (44px, grows to 3 lines). At its left, in 15px `mist`, the target: `To {tool} on {task title}:` for the session working on the selected task. `tab` cycles the target: that session, `To every agent on {module}:`, `To every agent:`. If no session is on the task: `To whichever agent picks up {task title}:`. While the input is empty, three ready-made lines sit above the bar, chosen with up and down: `Stop here. Ship it with the known gaps.` `Get back to {task title}.` `Pause.` `enter` sends, `esc` cancels. On send an orange radius-4 dot leaves the bar and lands on the task's dot (400ms ease-out), the bar reads `Told {tool}. Press u to undo.` for 5s (the message is held for those 5s and only then delivered), and the message appears as an orange dot in that session's lane in Rounds.

## 10. Microcopy (exact; sentence case; no dashes, no exclamation marks)
- Headings: `On course` `Drifting` `Stalled` `Ready to ship` `Just starting` `Watching`
- Verdicts: `On course. {n} of the last {m} rounds moved core tasks.` / `Drifting. {n} of the last {m} rounds were side work.` / `Stalled. No round has landed in {duration}.` / `Ready to ship. Every core task of {phase} is done.` / `Just starting. {n} rounds so far, too few to judge.` After the person steps in or a phase opens: `Watching. {n} rounds since the count began again, too few to judge.`
- Round calls: `on course` `side work` `off course`
- Standing: `Later` `Blocked by {title}` `Ready` `Doing, round {n} of {limit}` `In review` `Done`
- Queue titles: `{question}` / `{phase} is ready to ship with {n} known gaps.` / `{task} has used {n} rounds. Its limit is {limit}.` / `Agents are drifting from {phase}.` / `{tool} is waiting for you on {task}.` / `{task} has not moved in {duration}.` / `{task} is yours to do.`
- Buttons: `Answer` `Ship it` `Keep going` `Stop here` `Give it {n} more rounds` `Steer back` `Let it run` `Reply` `Nudge` `Mark done` `Later`
- Always: `Unlocks {n} tasks` `{n} core to ship` `{n} need you` `Known gaps: none yet` `Nothing needs you.`

## 11. Motion
- Perspective change: every dot travels from its old position to its new one in 450ms ease-in-out, each starting 2ms after the previous (capped at 200ms total); links and labels fade out in 120ms before and in over 200ms after. The selected dot is drawn last so it is always visible in flight.
- Only four things move unprompted: breathing on doing dots, the ring when a round lands, the runner on the critical chain, the Wake shifting one pitch left when a round arrives (300ms). Nothing else loops. Redraw only while something is animating.
- Reduced motion (OS setting, or `--still`): no breathing, no runner, no travel. Perspective change is a 120ms cross-fade; a landed round is a static ring held for 1s; the count change is instant.
- TUI: 4 ticks per second. Breathing is `◉` alternating bold and normal every 1.2s. Dots jump to new cells and stay bold for 1s. A landed round shows its dot in reverse video for 500ms. With `--still` none of these happen.

## 12. Scale: 100+ tasks, 12+ modules, many phases
- Course: at the minimum open width of 480px each sub-column is 96px, so a core cell holds 4 x 12 = 48 dots, support 28, polish 20. When a cell would overflow, that cell alone drops to pitch 14 with radius capped at 5 (a core cell then holds 120); past that it shows the first rows and `+{n}`. Collapsed phases hold 6 dots per row, 28 rows in core. More than 9 phases: phases further than 3 from the open one merge into one 64px column at each side labelled `P1 to P4`.
- Chain never draws more than 5 x 12 dots with links. The rest strip holds 87 dots per row and wraps to 3 rows (261 tasks); past that, done tasks in closed phases become one `settled` bar per phase with a count.
- Map: up to 16 pods (4 columns by 4 rows) are drawn with their dots. With 17 or more, pods other than the selected one and its direct neighbours shrink to radius 28 with no inner dots and a `settled` arc for done share; a depth column with more than 5 pods becomes two staggered sub-columns.
- Rounds: 8 lanes; You: 8 rows. Both scroll, and both keep the first row pinned.
- Labels are never shown for all dots at any size. The selected dot, its Chain neighbourhood and the dot under the pointer are the only titled ones; `/` finds the rest.

## 13. TUI at 110x32
Row 0 is the top bar, row 31 the bottom bar. Canvas is 78 columns by 30 rows, then a `│` and the Card in 31 columns. Dots sit at a 2-column pitch. Course gives the core lane 13 rows, support 8, polish 6, and collapsed phases 4 columns each. The mocks below are abridged in height, exact in width. Course, whole frame:
```
 be9  Trip Tracker    A tracker one person can trust at a glance     ●●●•●●●●●●●● ▶ On course   ● 3 need you
 Tracker core: a CLI that shows live course for one repo.   5 core to ship    │ Round judge
                                                                              │ Tracker core · judge
 P1  P2  waiting     ready       doing       review      done       ║ P4  P5  │ M · core
 ●●  ●●                                                             ║         │ Doing, round 4 of 6  ●●●●○○
 ●●  ●●  ◌ ◌         ○ ○         ◉ ◉         ◎           ● ● ● ●    ║ ··  ··  │ Claude Code, 2 min ago
─●●──●●──◌───────────○─○─────────◉─[◉]───────◎───────────●─●─●─●───▶║ ··  ··  │
 ●●  ●●              ○           ◉                       ● ● ●      ║ ··  ··  │ judge scores each round
 ●   ●●                                                             ║ ··  ·   │ against the intent.
 core ┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄ │
 ●●  ●●  ◌           ○ ○ ○       ◉                       ● ● ●        ··  ··  │ Needs
 ●   ●                                                   ●            ·   ··  │ ● Round log reader
 support ┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄ │ ● Which judge model? (you)
 ●   ●   · ·         ○           ◉ ◉ ◉                   ● ●          ··  ·   │ Unlocks
 polish                                                                       │ ○ Course heading ○ Drift alert
                                                                              │ Gaps: none. Last: on course
 1 Course  2 Chain  3 Map  4 Rounds  5 You                                   t tell   space what needs me   ?
```

Chain (canvas only; the TUI always shows three columns, with further hops as counts):
```
 Round judge waits on 1 decision. It unlocks 2 tasks, then 4 more.

  needs                        selected               unlocks
  ● Round log reader ──────╮                       ╭── ○ Course heading   +3
  ● Intent parser ─────────┼──── [◉] Round judge ──┤
  ● Which judge model? you ╯                       ╰── ○ Drift alert      +1

  ◂ 2 further back                                        4 further on ▸

 rest ●●●●●●●●●●●●●●●●●●●●●●●●●●●● ◉◉◉◎○○○○◌◌◌ ·························
```

Map (a pod is a name plus its dots, 10 per row; only the selected pod's links are drawn):
```
 8 modules. Work is landing in judge and tui.

  foundations             built on them            built on those
  core       ━━━━━━━━━━▶ [judge]      ━━━━━━━━━━▶  tui
  ●●●●●●●●                ●●●◉◉○○○◌                ●●◉○○○····

  adapters                attention                desktop
  ●●●●◉○                  ●○○○··                   ●◉○○······

  store                   cli
  ●●●●●                   ●●●◎○
```

Rounds (each lane is 3 rows: on the line, side work one row down, off course two rows down):
```
 Drifting. 4 of the last 12 rounds were side work.
 ██████████████████████▒▒▒▒▒▒▒▒▒▒▒▒▒░░░ on course 7  side work 4  off course 1
                       ╵ drifting starts here
 Claude Code  Round judge      ●─●─●─●─●───●─●───●─●─[●]   ◉ working   now
                                         •     •
 Codex        Card polish      ●─●───────────●───────────   ◉ working   2 min
                                   • • • •     • • •
                                         ○           ○
 T3 Code      Session adapter  ●─●─●─●─●                   ● waiting   9 min
```

You:
```
 3 things need you.

 ● Decision   Which model judges the rounds?
              Round judge cannot finish until this is chosen.
              Unlocks 4 tasks ○○○○
              enter Answer     s Later

 ● Enough     Card polish has used 9 rounds. Its limit is 6.        unlocks 0
 ● Waiting    T3 Code is waiting for you on Session adapter.        unlocks 2
```

Focus mode in the TUI is the same column, 64 wide and centred: dots row, question in bold, options as `a  Title` with the consequence indented under it, the recommended one marked `▸` and `Recommended`.

At 80x24: the Card is replaced by two rows at the bottom of the canvas (title and standing sentence; `enter` opens the Card full screen). The intent leaves the top bar; the Wake keeps its 12 dots and shortens to `● 2`. Bottom bar shows `1 2 3 4 5` with only the active name spelled out. Course: collapsed phases 2 columns each, lanes 8 / 5 / 3 rows. Chain: titles cut to 16 characters, rest strip one row. Map: one line per module (`name  ●●●◉○○··  3 of 8`), sorted by depth, links listed in the Card as `builds on core, store`. Rounds: 5 lanes, 20 rounds. You: the open item plus 5 rows. Below 80x24 show only `Be9 needs 80 by 24.` and the Wake.
