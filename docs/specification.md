# NudgePal Planner Specification

## Product Purpose

NudgePal Planner is a file-based, agent-led personal timetable planner. It helps individual users avoid choice paralysis by turning a large pool of tasks, routines, hobbies, and obligations into concrete daily, weekly, monthly, or immediate next-action plans.

The user should not need to know productivity frameworks. The agent chooses sensible practices based on the user's profile, goals, commitments, deadlines, energy, and feedback.

## Repository Model

This repository is the public source project.

- Root files support project development.
- `package/` is the source for the end-user release package.
- GitHub Releases distribute a ZIP built from `package/`.
- End users should work from the release ZIP, not from root source files.

## End-User Package Contract

The release package must contain:

- `AGENTS.md`: canonical end-user agent instructions.
- `README.md`: brief human quick start.
- `.gitignore`: ignores `/private/`.
- `templates/`: private workspace starter files.
- `examples/`: fictional examples.
- `skills/`: optional Agent Skills.
- `.kilo/agent/nudgepal-planner.md`: native Kilo primary agent definition.
- `.kilo/skills/`: copied native Kilo skill discovery layer in release artifacts.
- `.claude/skills/`: copied skill compatibility layer in release artifacts.

The package must not contain:

- Root source-development docs.
- Root source `AGENTS.md`.
- `.git/`.
- Symlinks, because release archivers may follow them outside the package tree.
- Any `private/` user data.
- Secrets, tokens, or account-specific paths.

The source tree contains the Kilo agent definition under `package/.kilo/agent/`, but not `package/.kilo/skills/`. The build creates the Kilo and Claude skill mirrors from the canonical `package/skills/` tree so the copies cannot drift independently.

## Native Kilo Agent Contract

Current Kilo Code releases must discover `nudgepal-planner` as a project-local primary agent after the release ZIP is extracted and its folder is opened.

- The agent body is a short, non-empty planning prompt. It replaces the provider-specific coding prompt used by built-in agents instead of appending more planning instructions to it.
- The release-root `AGENTS.md` is still canonical and is loaded by Kilo as workspace instructions.
- The agent allows questions, denies subagent/task delegation, and exposes only the six bundled NudgePal skills. This keeps unrelated coding skills and subagent descriptions out of planning context.
- File, shell, and other operational permissions are not redefined by the package. They inherit the user's current Kilo permission policy.
- The agent does not pin a model or generation settings. Users may select any Kilo-compatible model that can reliably use the required tools.
- Kilo's own core instructions, applicable global or organization instructions, and runtime tool schemas may still be present. The isolation guarantee concerns the built-in provider coding prompt, unrelated agent instructions, subagents, and skills controlled by this package.

Switching agents changes the active agent prompt but does not erase messages already in the conversation. Users should start a fresh conversation with `nudgepal-planner` selected when earlier coding discussion should not remain in context.

## Private Data Contract

On first setup, the end-user agent creates `private/` inside the release package.

Required private layout:

- `private/data/`: profile, rules, calendar, projects, tasks, routines, activities, someday, quick slots, inbox, completed log.
- `private/timetables/`: generated plans.
- `private/archive/`: old plans and snapshots.
- `private/memory/`: durable preferences and lessons.
- `private/reviews/`: raw feedback log.

`private/` must be ignored by the package Git ignore file. It also has its own nested local Git repository.

Private Git rules:

- Initialize local Git inside `private/`.
- Set local-only Git identity if needed.
- Never add a remote.
- Check that no remote exists before private commits.
- Commit each successful user operation once after all related private data changes are verified.
- Stop and ask the user if a remote appears.

## Data Format

Private planning data uses Markdown records, not wide Markdown tables.

Record IDs:

- Tasks: `T-YYYYMMDD-###`
- Projects: `PRJ-YYYYMMDD-###`
- Recurring items: `R-YYYYMMDD-###`
- Activities: `A-YYYYMMDD-###`
- Someday ideas: `S-YYYYMMDD-###`
- Inbox captures: `I-YYYYMMDD-###`
- Calendar commitments: `C-YYYYMMDD-###`
- Feedback entries: `F-YYYYMMDD-###`

Record templates put their fenced schema before a final `## Records` marker. Agents append real records only below that marker and never treat schema placeholders as data. New IDs use the profile timezone date and the next unused numeric suffix for that type and date.

Repeated calendar, recurring, and activity instances use occurrence keys in plans and completion history: `SERIES-ID@YYYY-MM-DD-NN`. The base source record keeps its ordinary ID. This lets completion and duplicate checks target exactly one instance.

Priorities:

- `P0`: non-negotiable must-do.
- `P1`: important.
- `P2`: useful.
- `P3`: optional.

Statuses:

- `inbox`
- `active`
- `blocked`
- `done`
- `dropped`

## Small-Model Reliability Contract

The package must remain usable by literal, tool-enabled local models. Reliability comes from bounded context and explicit state changes, not from filling the model's advertised context window.

- Route the request before loading private planning files.
- Load only files and dated history required by that route.
- Never load `private/archive/` or all timetables by default.
- Search large append-only files by ID, date, status, or due field before reading full candidate records.
- Use one numbered workflow, type-specific safe defaults, collision-free IDs, and one private commit per completed user operation.
- Re-read changed records and validate dates, dependencies, statuses, plan capacity, and completion truth before replying.
- Plain Ollama chat is not sufficient by itself. The host must let the model read and write workspace files, run local Git commands, know the current date and timezone, and load `AGENTS.md`.

## Common Scenario Contract

The following representations are canonical:

- A long-term pet project is one lightweight project plus a linked concrete next-action task. If the user wants a durable time rhythm, use a recurring focus-session record linked to the project. A timetable must schedule the requested rhythm or name the shortfall.
- A regular responsibility uses a recurring record. `cadence` is the recurrence rule, `target_frequency` is an optional flexible count, `preferred_windows` are placement preferences, and `next_due` is the next deadline-like occurrence. Planning expands occurrences in the requested date range, counts completions and overlapping plans, and avoids duplicates.
- A repeating fixed commitment uses one calendar series record. Planning expands its repeat rule into dated fixed blocks before placing flexible work.
- A flexible hobby or recovery practice uses an activity record. When its frequency target is explicitly protected, plans count completed and already planned sessions before adding more.
- A one-off must-do uses a task with `P0` only when it is truly non-negotiable. Same-context components may be checklist boxes. Components needing their own errand, dependency, time block, or deadline become separate tasks.
- Multi-stage event or travel preparation may use a project, prerequisite tasks, a final checklist task, and a fixed calendar commitment. Planning works backward so prerequisites and final packing happen before departure with a buffer.
- An unclear capture stays in inbox until converted. Conversion preserves the original capture and links it to the destination ID.

## Planning Behavior

For plans, the agent should:

- Convert relative dates into absolute dates.
- Block fixed commitments first.
- Expand repeating calendar series for the exact planning range before calculating free capacity.
- Protect sleep, meals, recovery, and transition buffers.
- Treat active projects as lightweight focus signals, not detailed implementation plans.
- Put projects on timetables through linked next-action tasks or linked recurring focus sessions, not vague project titles.
- Treat planned items as unfinished unless the user explicitly marks them done or completion is directly evident.
- Ask about unresolved prior items only when the answer materially changes the new plan.
- Schedule due and `P0` items before optional work.
- Expand recurring occurrences and protected frequency targets for the exact planning range, honor skip rules, and avoid duplicate occurrences across overlapping saved plans.
- Work backward from hard deadlines and fixed events. State an impossible `P0` conflict instead of producing an overlapping or over-capacity plan.
- Use project focus, intended work dates, energy, context, dependencies, carryover history, and friction as internal tie breakers.
- Put demanding work in high-energy windows.
- Shrink, split, or add a start cue for items that are hard to start or repeatedly carried over.
- Keep at least 15 percent daily discretionary buffer by default.
- Keep at least one weekly catch-up block.
- Use month plans for themes, focus projects, and milestones, not minute-by-minute scheduling.
- Include plan health in daily and weekly plans: planned focus minutes, fixed commitment load, protected recovery, buffer, overload status, and top risk.
- Include overflow with reasons and carryover decisions when not everything fits.
- Pick one immediate recommendation for unexpected free time unless the user asks for options. Include a start cue, minimum exit condition, and fallback if stuck.

## Feedback Learning

The agent must learn from corrections without overfitting.

- Always log user feedback in `private/reviews/feedback-log.md`.
- For unfinished planned items, use carryover decisions: move, split, shrink, block, overflow, drop, or learn.
- Ask before dropping an unfinished item unless the user clearly says to drop it.
- Ask before promoting ambiguous feedback into durable memory.
- Store stable preferences in `private/memory/preferences.md`.
- Store "do not repeat" lessons in `private/memory/lessons.md`.
- Update estimates, routines, priorities, or rules when feedback clearly implies the source data is wrong.

## Reports And Capture

The package may include prompt templates for common report views and braindump capture.

- Reports summarize private data without changing it unless the user asks for edits.
- Useful reports include due soon, overdue, blocked, quick wins, low-energy work, high-energy work, active focus projects, and repeated carryovers.
- Braindumps should be split into records only when classification is clear.
- Unclear but useful braindump items should go to inbox.
- The package does not provide default cloud sync, remote calendar sync, or import/export automation.

## Optional Skills

Agent Skills are optional context-efficiency modules. They must never be the only copy of critical privacy or planning rules.

- `package/AGENTS.md` remains authoritative.
- `package/skills/` stores source-of-truth skills.
- Release automation copies skills to `.kilo/skills/` for native Kilo discovery.
- Release automation copies skills to `.claude/skills/` for Claude Code compatibility.
- Skills are instruction-only in v1.
