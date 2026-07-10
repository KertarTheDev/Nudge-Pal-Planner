# Comparable Projects Improvement Report

Prepared: 2026-07-05

This report scans existing task, planning, time-blocking, and executive-function tools for ideas that may be worth adopting in NudgePal Planner. It is a decision aid only. It does not change product behavior.

Status note: this is a point-in-time research report, not the current product contract. Several gaps and shortlist items below have since been implemented. Use `docs/specification.md` and `package/AGENTS.md` as the authoritative current state.

## Current Baseline

NudgePal Planner is already strong on:

- Local-first privacy: end-user data lives in ignored `private/` with its own local Git history.
- Agent-led planning: the user can ask in plain language instead of learning a productivity framework.
- Markdown source data: tasks, recurring items, activities, calendar commitments, quick slots, inbox, completions, reviews, and memory are plain files.
- Timetable behavior: fixed commitments first, sleep/meals/recovery protected, due and P0 work prioritized, at least 15 percent daily buffer, weekly catch-up, overflow with reasons.
- Feedback learning: raw feedback is logged, durable preferences require care, and source data can be corrected when feedback is clear.

Current gaps worth comparing against other tools:

- There is no explicit project or goal layer tying tasks to larger outcomes.
- Daily plans have an overflow section but no compact "plan health" summary showing capacity, risk, or overload.
- The completed log records completion but not actual duration, estimate accuracy, or energy impact.
- Reviews ask what happened but do not provide a structured carryover decision for unfinished work.
- Tasks have due date, estimate, energy, context, dependencies, and minimum viable progress, but no explicit "do date", earliest start, friction/resistance level, or confidence.
- Recurring items have cadence and preferred window, but not flexible scheduling windows, skip policy, target frequency, or habit progress.
- There are no reusable query/report views such as "due soon", "blocked", "waiting", "quick wins", or "stuck projects".

## Fit Criteria

Ideas should be favored when they:

- Preserve the source/release split and the local privacy model.
- Work in Markdown without requiring a server, account, remote sync, or database.
- Reduce choice paralysis without exposing the user to complex methodology.
- Add practical agent instructions or templates before adding scripts.
- Improve planning quality without making setup heavy for non-technical users.

Ideas should be deferred or rejected when they:

- Require cloud sync or live calendar access by default.
- Turn the package into a full app instead of an agent-ready planning workspace.
- Add many fields that users must maintain manually.
- Encourage automatic background changes without explicit user interaction.

## Projects Reviewed

| Project | Why it is comparable | Useful patterns to consider | Source |
| --- | --- | --- | --- |
| Motion | AI task and calendar planner focused on priorities, deadlines, dependencies, durations, dynamic rescheduling, and warnings when work is at risk. | Separate due dates from when work must be done, flag at-risk tasks before deadlines, and keep "what next" recommendations tied to schedule reality. | [Motion homepage](https://www.usemotion.com/) |
| Reclaim.ai | AI calendar planner for tasks, habits, focus time, buffer time, and adaptive daily planning. | Treat tasks, habits, breaks, and focus time as schedulable objects; include human approvals; track time analytics and weekly reports. | [Reclaim Tasks](https://reclaim.ai/features/tasks), [Reclaim Planner](https://reclaim.ai/features/planner), [Reclaim Habits](https://reclaim.ai/features/habits), [Reclaim Buffer Time](https://reclaim.ai/features/buffer-time) |
| SkedPal | Auto-scheduler that turns priorities, preferences, constraints, and calendars into a realistic schedule. | Add plan realism feedback, status tracking, and flexible constraints rather than rigid lists. | [SkedPal homepage](https://www.skedpal.com/) |
| Sunsama | Guided daily planner with timeboxing, weekly objectives, daily shutdown, focus mode, and analytics. | Add planning rituals: daily startup, daily shutdown, weekly objective selection, and workload/energy reflection. | [Sunsama homepage](https://www.sunsama.com/) |
| Todoist | Mainstream task manager with projects, priorities, labels, filters, views, templates, activity history, and completed-task archive. | Add lightweight projects/labels/report views; make "today", "upcoming", and custom filters easy to request from the agent. | [Todoist features](https://www.todoist.com/features) |
| Taskwarrior | Open-source CLI task manager with urgency scoring, contexts, custom reports, recurrence, dependencies, and user-defined attributes. | Use a transparent ranking model, named context filters, custom reports, recurrence templates, and typed optional metadata. | [Taskwarrior docs](https://taskwarrior.org/docs/), [urgency](https://taskwarrior.org/docs/urgency/), [reports](https://taskwarrior.org/docs/report/), [contexts](https://taskwarrior.org/docs/context/), [recurrence](https://taskwarrior.org/docs/recurrence/), [UDAs](https://taskwarrior.org/docs/udas/) |
| Org mode | Plain-text planning system with agenda views, TODO states, deadlines, scheduled start dates, priorities, logs, and clocking. | Distinguish deadline from intended start date, collect scattered items into agenda-style views, log state changes, and optionally track actual time. | [Agenda views](https://orgmode.org/manual/Agenda-Views.html), [deadlines and scheduling](https://orgmode.org/manual/Deadlines-and-Scheduling.html), [priorities](https://orgmode.org/manual/Priorities.html), [state change logs](https://orgmode.org/manual/Tracking-TODO-state-changes.html), [clocking](https://orgmode.org/manual/Clocking-Work-Time.html) |
| Obsidian Tasks | Markdown task plugin that queries tasks across a vault and updates source tasks from query views. | Add agent-readable query/report templates while keeping source Markdown authoritative. | [Obsidian Tasks GitHub](https://github.com/obsidian-tasks-group/obsidian-tasks), [user guide](https://publish.obsidian.md/tasks/Introduction) |
| todo.txt | Minimal plain-text task format optimized for portability, sorting, projects, contexts, and key:value metadata. | Keep fields human-readable, sort-friendly, and extensible; prefer optional key:value-style metadata over rigid complexity. | [todo.txt format](https://github.com/todotxt/todo.txt) |
| Amazing Marvin | ADHD-oriented customizable task manager with focus modes, capacity estimator, time tracking, procrastination support, day planning, and optional strategies. | Add friction-aware planning, one-task focus mode, plan realism checks, and optional strategy prompts without forcing a single workflow. | [Amazing Marvin homepage](https://amazingmarvin.com/) |
| Goblin Tools | Small executive-function tools for breaking down tasks, estimating time, turning braindumps into tasks, and walking one task at a time. | Add "break this down more" intensity, braindump-to-inbox flow, rough estimate support, and one-at-a-time execution prompts. | [Goblin Tools homepage](https://goblin.tools/), [Magic ToDo](https://goblin.tools/ToDo), [Taskmaster](https://goblin.tools/Taskmaster), [Estimator](https://goblin.tools/Estimator), [Compiler](https://goblin.tools/Compiler) |

## Improvement Ideas To Pick From

| ID | Idea | Priority | Why it fits | Likely package impact | Guardrails |
| --- | --- | --- | --- | --- | --- |
| I-01 | Add a plan health summary to daily and weekly plans. Include planned focus minutes, fixed commitment load, recovery/buffer minutes, overload status, and top risk. | High | Motion, SkedPal, Sunsama, and Reclaim all emphasize realism, capacity, or adaptive planning. NudgePal already has buffer and overflow rules but does not summarize whether the plan is realistic. | `package/templates/daily-plan.md`, `package/templates/weekly-plan.md`, `package/AGENTS.md`, `package/skills/generate-timetable/SKILL.md` | Keep it descriptive, not a false precision score. Do not require exact calendar analytics. |
| I-02 | Add structured carryover decisions in reviews: move, split, shrink, block, drop, or learn. | High | This turns unfinished work into source-data corrections instead of silent postponement. It matches Sunsama-style shutdown and NudgePal's feedback learning model. | `package/templates/review.md`, `package/AGENTS.md`, `package/skills/handle-feedback/SKILL.md`, maybe `package/templates/data/completed.md` | Do not mark work done unless the user says it is done. Ask before durable memory changes. |
| I-03 | Track actual duration and estimate delta when items are completed or reviewed. | High | Org mode, Reclaim, Sunsama, and Amazing Marvin all point to estimate learning. NudgePal already stores estimates but cannot learn much from completions yet. | `package/templates/data/completed.md`, `package/templates/review.md`, `package/AGENTS.md`, `package/skills/mark-done/SKILL.md` | Make actual duration optional. Avoid turning planning into time tracking work. |
| I-04 | Add an optional project/goal layer. Use simple records for current projects, desired outcomes, next actions, deadlines, and review cadence. | High | Todoist, Taskwarrior, Org mode, Amazing Marvin, and Sunsama all connect tasks to larger projects or objectives. NudgePal currently has monthly themes but no durable project source file. | New `package/templates/data/projects.md` and possibly `goals.md`; update `docs/specification.md`, `package/AGENTS.md`, first setup, release checks if package structure changes. | Keep it optional and lightweight. Avoid team/project-management features. |
| I-05 | Distinguish due date from intended work date. Add optional `target_start` or `do_after`/`do_on` metadata for tasks. | Medium | Motion explicitly separates when work must be done from when the deadline is. Org mode separates deadlines from scheduled start dates. | `package/templates/data/tasks.md`, `package/AGENTS.md`, `package/skills/add-item/SKILL.md`, `package/skills/generate-timetable/SKILL.md` | Name the field carefully so users do not confuse it with fixed calendar commitments. |
| I-06 | Add friction/resistance metadata and planning behavior. Example field: `friction: low/medium/high`, plus an instruction to split or soften high-friction tasks. | Medium | Amazing Marvin and Goblin Tools both focus on starting difficulty, not just priority. This fits NudgePal's choice-paralysis purpose. | `package/templates/data/tasks.md`, `package/templates/data/activities.md`, `package/templates/add-item.md`, `package/AGENTS.md` | Do not require users to self-label every task. Agent can infer only when useful and label assumptions. |
| I-07 | Add named report prompts for common views: due soon, blocked, waiting, quick wins, high-energy work, low-energy work, overdue, and stuck projects. | Medium | Taskwarrior custom reports, Obsidian Tasks queries, Todoist filters, and Org agenda views all reduce scanning burden. | New `package/templates/reports.md` or add to `package/README.md` and `package/AGENTS.md`; optional skill for prioritization. | These should be prompt templates or agent instructions first, not a query language users must learn. |
| I-08 | Add a stuck-project check to weekly review. Flag projects or goals with no next action, blocked dependencies, or repeated postponement. | Medium | Org mode has stuck project views; Taskwarrior has blocked/blocking reports; Todoist projects benefit from next actions. | `package/templates/weekly-plan.md`, `package/templates/review.md`, project file if I-04 is adopted. | Only useful after projects exist. Do not add before a project layer unless implemented as a soft prompt. |
| I-09 | Improve recurring items into flexible habit records. Add target frequency, scheduling windows, skip policy, and "last planned" or "streak not required" notes. | Medium | Reclaim habits and Amazing Marvin habits show value in flexible routines that adapt when life changes. | `package/templates/data/recurring.md`, `package/templates/monthly-plan.md`, `package/AGENTS.md` | Avoid gamified streak pressure by default. Protect recovery over consistency. |
| I-10 | Add one-task focus prompts for execution. For "what should I do now?", return one task with start cue, exit condition, timer suggestion, and fallback if stuck. | Medium | NudgePal already prefers one recommendation. Amazing Marvin focus mode and Goblin Tools Taskmaster show how to make execution easier after selection. | `package/templates/free-time.md`, `package/AGENTS.md`, maybe quick-slot records. | Keep it short. Do not make every plan block verbose. |
| I-11 | Add braindump compilation flow. Let users paste messy notes, then have the agent split them into inbox/tasks/calendar/someday with IDs and minimal questions. | Medium | Goblin Tools Compiler and Todoist/Obsidian capture patterns support low-friction capture. NudgePal has inbox but no dedicated braindump prompt. | New `package/templates/braindump.md` or update `add-item` template and skill. | Must still commit only inside `private/`; avoid over-classifying unclear data. |
| I-12 | Add explicit context filters. Define optional named contexts such as home, errands, computer, phone, low-energy, offline. | Low | Taskwarrior contexts and todo.txt context tags help pick feasible work. NudgePal already has a `context` field, but no named context sets. | `package/templates/data/planning-rules.md`, `package/templates/data/profile.md`, `package/AGENTS.md` | Keep contexts user-specific. Avoid forcing GTD jargon. |
| I-13 | Add local export/import guidance for Markdown and iCalendar only if users ask. | Low | Goblin Tools exports Markdown and iCalendar; Reclaim, Sunsama, Todoist, and SkedPal integrate with calendars. | Docs or optional future skill; maybe no default package change. | Do not add remote calendar sync by default. Protect privacy and avoid account-specific paths. |
| I-14 | Add a transparent but agent-facing priority score. Use due date, priority, dependencies, age, energy fit, and user feedback to break ties. | Low | Taskwarrior urgency is powerful, but visible scores can confuse non-technical users. NudgePal already has tie breakers. | `package/AGENTS.md`, `package/templates/data/planning-rules.md` | Keep it as internal reasoning unless the user asks why something was chosen. |
| I-15 | Add optional productivity trend summaries in weekly/monthly review. Summarize completed count, planned vs actual minutes, repeated blockers, and protected recovery. | Low | Todoist, Sunsama, Reclaim, SkedPal, and Amazing Marvin all use analytics or progress views. | `package/templates/review.md`, `package/templates/monthly-plan.md`, completed log actuals from I-03. | Avoid surveillance framing. Use summaries to improve planning, not to judge the user. |

## Recommended Shortlist

If selecting a small batch, the strongest first picks are:

1. I-01: Plan health summary.
2. I-02: Structured carryover decisions.
3. I-03: Actual duration and estimate learning.
4. I-04: Optional project/goal layer.
5. I-10: One-task focus prompts.

These have high fit because they strengthen NudgePal's current promise without adding remote services or heavy automation.

## Suggested Phasing

Phase 1: Template and instruction upgrades

- Add plan health sections to daily and weekly plan templates.
- Add carryover decisions and actual duration fields to review/completion templates.
- Add one-task focus wording to free-time recommendations.

Phase 2: Source data model upgrades

- Add optional projects/goals records.
- Add optional target work date and friction fields.
- Improve recurring records for flexible habits.

Phase 3: Optional advanced helpers

- Add report prompt templates for common views.
- Add braindump compilation template.
- Consider local export/import guidance only after the core Markdown workflow is stable.

## Features To Avoid For Now

- Default cloud sync, account connections, or remote calendar integrations.
- Full background auto-rescheduling, because the release package is not a running app.
- Team workspaces, permissions, assignment, or collaboration workflows.
- Financial-stakes accountability or heavy gamification.
- Mandatory time tracking for every task.
- Complex scoring systems exposed to users by default.

## Open Product Questions

- Should projects/goals become part of the required private layout, or remain optional until a user asks for longer-term planning?
- Should actual durations be collected during `mark-done`, during review, or both?
- Should `target_start` be a task field, or should intended work dates live only in generated timetables?
- Should friction/resistance be user-visible metadata, or should the agent infer it only when a task seems stuck?
- Should report views live as standalone templates, a skill, or examples in `README.md`?
