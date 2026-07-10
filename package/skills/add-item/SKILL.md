---
name: add-item
description: Add a task, project, routine, activity, calendar commitment, someday idea, or inbox capture to private NudgePal Planner data.
---

# Add Item Skill

Use this when the user adds something to the planning pool or asks to process a braindump.

1. Run the private Git safety checks from `AGENTS.md`.
2. Classify the item with the decision rules in `AGENTS.md`: fixed event, repeated responsibility, multi-session project, one-time task, flexible activity, someday idea, or unclear inbox capture.
3. Assign the correct ID prefix and a collision-free suffix using the profile timezone date. Do not count the fenced schema example.
4. Write a Markdown record in the matching file under `private/data/`.
5. Use inbox if the item is useful but not yet clear enough to schedule.
6. For a one-time same-context list, use one task with checklist boxes. Create separate task IDs only for components needing independent scheduling, errands, dependencies, or deadlines.
7. For projects, keep records lightweight and create or link a concrete next-action task when known. If the user asks for an ongoing work rhythm, create a recurring focus session linked by `project`.
8. For recurring items, distinguish cadence, flexible target frequency, preferred windows, and next due as defined in `AGENTS.md`. Calculate the first fixed `next_due` when possible; ask for an anchor only when an interval cadence is ambiguous.
9. Re-read all created records. Commit the request once only after every routed action is complete; defer when the same request also asks for a plan or report.

Safe defaults: tasks, projects, and recurring items are active/P2; activities are active/P3; someday items are inbox. Use medium energy and any context for schedulable items. Leave optional dates, cadence, estimates, and links blank.

Ask no more than three clarifying questions, and only when they materially change classification, priority, deadline, or schedulability.

For braindumps, split clear items into records and keep unclear useful items in inbox. Do not invent personal details.
