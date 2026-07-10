---
name: handle-feedback
description: Log user feedback, update plans or source data, and preserve durable NudgePal Planner lessons only when appropriate.
---

# Handle Feedback Skill

Use this when the user corrects, rejects, or adjusts a plan.

1. Run private Git safety checks.
2. Allocate a collision-free `F-YYYYMMDD-###` ID with the canonical timezone/suffix rule and log raw feedback in `private/reviews/feedback-log.md`.
3. Classify the feedback as timing, workload, energy, priority, estimate, context, recovery, carryover, project focus, wording, or preference.
4. Update affected plan or source data when the correction is clear.
5. Ask before promoting ambiguous feedback into durable memory.
6. Add confirmed stable preferences to `private/memory/preferences.md`.
7. Add confirmed "do not repeat" lessons to `private/memory/lessons.md`.
8. Commit all related changes once after every routed action in the request is complete.

Do not silently turn one bad day into a permanent rule unless the user clearly says it should be remembered.

For unresolved planned items, use carryover decisions: move, split, shrink, block, overflow, drop, or learn. Ask before dropping unless the user clearly says to drop the item.
