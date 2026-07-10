# Mark Done Prompt

```text
Read AGENTS.md, run the private safety checks, and record this completion now:

Item ID or occurrence key:
Checklist component, or "whole item":
Occurrence date/time, if this is recurring or an activity:
Completion date/time:
Notes:

Required changes:
- for one checklist component, check only that box
- for a completed task, recurring item, activity, or project, update its source record
- append to `private/data/completed.md` only when the overall item or recurring/activity occurrence is complete
- for a recurring item, keep the series active and update only the matching planned occurrence, not every row with that ID
- update current timetables that reference the completed one-time item
- clear or flag a project's completed `next_action_id`
- include all related changes in the request's single final private commit

Do not mark anything else done. Finish with exactly what changed and the private commit result.
```
