---
name: generate-timetable
description: Generate a daily, weekly, monthly, or immediate free-time NudgePal Planner plan from private data.
---

# Generate Timetable Skill

Use this when the user asks for a plan, timetable, schedule, or immediate next action.

1. Run private Git safety checks.
2. Load only the route-specific context from `AGENTS.md`. Never load all history or archive by default. For large files, scan scheduling fields first and open only viable records.
3. Convert relative dates to absolute dates.
4. For daily or weekly plans, expand repeating fixed commitments, then block fixed time, recovery, and the required buffer. For monthly plans, summarize fixed-load dates rather than making exact blocks.
5. For daily or weekly plans, expand recurrence rules with unique occurrence keys. Count completions and overlapping saved plans before filling flexible recurring or activity targets, excluding the same-period target file being replaced. Monthly plans show rhythms without creating occurrences.
6. Treat prior planned items as unfinished unless the user explicitly marked them done or completion is directly evident. Ask one compact carryover question only if it materially changes the plan.
7. For daily or weekly plans, schedule P0 work and prerequisites backward from hard deadlines or fixed events. For monthly plans, list them as hard deadlines and weekly milestones. Report an impossible P0 conflict rather than hiding it.
8. Add P1 work by energy, context, deadline fit, active project next action, intended work date, and protected project rhythm. A linked project focus session contains its concrete task; reference both IDs and count its minutes once. Do not schedule it without an active project and action.
9. In daily or weekly plans, add P2 and P3 work only when it fits without crowding recovery. In every horizon, name missed important or protected targets as risks.
10. For exact plans, shrink or split hard-to-start and repeated-carryover work. Keep one task when blocks advance the same outcome; use checklist items only for quick same-context components.
11. Include plan health in daily and weekly plans. Monthly plans use themes, focus projects, deadlines, weekly milestones, rhythms, and open decisions instead.
12. For daily and weekly plans, verify there are no overlaps and the capacity arithmetic fits. For monthly plans, verify dates, dependencies, milestones, and risks without pretending rhythms are scheduled occurrences.
13. Save explicit daily, weekly, and monthly plans unless the user says not to. Do not save reports, previews, or immediate recommendations by default.
14. Only when a daily or weekly plan with exact occurrences is saved, update `last_planned`. Monthly rhythms do not update it. Commit all request changes once after every routed action is complete. Conversational-only planning makes no plan change or commit, but separately requested source-data changes still follow their normal workflow.

Daily plans must include Date, Assumptions, Plan Health, Timeline, Must Do, and Overflow. Weekly plans must include Date Range, Plan Health, Focus Project Check, Day-By-Day Plan, Catch-Up Block, and Overflow And Risks. Monthly plans must include Month, Themes, Focus Projects, Hard Deadlines, Weekly Milestones, and Open Decisions.

For unexpected free time, pick exactly one recommendation unless the user asks for choices. Include a start cue, minimum exit condition, and fallback if stuck.
