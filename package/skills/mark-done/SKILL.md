---
name: mark-done
description: Record completion of a task, checklist component, recurring occurrence, activity occurrence, or project outcome in NudgePal Planner.
---

# Mark Done Skill

Use this when the user says an item is completed.

1. Run private Git safety checks.
2. Find the source item by ID. If given an occurrence key, parse its base ID and match that exact plan occurrence.
3. If the user completed one checklist component, check only that box. Do not append an overall completion yet.
4. For a completed one-time task, set status to `done`.
5. For a recurring item, record exactly one occurrence, keep the series active, and update only the matching planned occurrence. Ask which date or time if several could match. Update `last_done`; for a fixed cadence, calculate `next_due` from the occurrence's scheduled due date unless the rule explicitly measures from completion. A flexible frequency target is counted from completion entries and does not require `next_due`. For an activity, record one occurrence key, update `last_done`, and leave it active.
6. For a completed project outcome, set the project to `done`, change linked tasks only as the user directs, and block linked focus-session series with reason `project complete` unless the user directs another disposition.
7. Append an overall or occurrence completion to `private/data/completed.md`.
8. Update current timetables that reference the completed item. If a task was a project's `next_action_id`, clear it or flag that a new next action is needed; do not invent one.
9. Re-read the affected records and commit the request once.

Do not mark an item done without user confirmation or direct evidence. Do not mark any other item done. A checklist parent is done only when all required boxes and the overall outcome are complete.
