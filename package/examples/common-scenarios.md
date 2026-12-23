# Common Scenario Examples

These records are fictional. They show canonical representation and expected planning behavior; they are not user data.

## Long-Term Pet Project With Protected Time

User request:

```text
I want steady time for a tiny weather-display project. Protect two 45-minute sessions per week. My next milestone is to sketch and annotate the first screen across those two sessions.
```

Expected records:

```md
### PRJ-20260710-001 - Tiny weather display

- status: active
- priority: P2
- desired_outcome: Build a small working weather display for the desk.
- focus_window:
- deadline:
- current_focus: Decide what the first screen should show.
- next_action_id: T-20260710-001
- blocked_by:
- review_cadence: weekly
- notes: Personal project; protect a modest sustainable rhythm.

### T-20260710-001 - Draft and annotate the weather display screen

- status: active
- priority: P2
- project: PRJ-20260710-001
- due:
- work_date:
- estimate_min: 90
- energy: medium
- context: home
- friction: low
- depends_on:
- minimum_viable_progress: Draw one rough screen.
- notes: Plan as two 45-minute stages: sketch first, then annotate and revise.

### R-20260710-001 - Weather display focus session
- session_type: focus

- status: active
- priority: P2
- project: PRJ-20260710-001
- cadence:
- target_frequency: 2 times per week
- preferred_windows: Tuesday evening or Saturday morning
- skip_policy: If only one session fits, keep one and show the shortfall in plan risks.
- estimate_min: 45
- energy: medium
- context: home
- last_done:
- last_planned:
- next_due:
- notes: Work on the project's current active next action.
```

Expected behavior: the weekly plan schedules two linked sessions against different concrete stages, or explicitly states how many did not fit and why. Each block references its recurring occurrence key and `T-20260710-001`, and the 90 task minutes are counted once across the two blocks. It never adds the task again as a third block or fills a block with only the vague project title.

## Regular Responsibility

User request:

```text
Water the balcony plants every Sunday before lunch. Skip it if it was done in the previous two days.
```

Expected record:

```md
### R-20260710-002 - Water balcony plants

- status: active
- priority: P2
- project:
- cadence: every Sunday
- target_frequency:
- preferred_windows: Sunday before lunch
- skip_policy: Skip if completed in the previous 2 days.
- estimate_min: 20
- energy: low
- context: home
- last_done:
- last_planned:
- next_due: 2026-07-12
- notes:
```

Expected behavior: a plan containing 2026-07-12 includes one uniquely keyed occurrence unless the skip policy applies or the occurrence is already in an overlapping saved plan. Saving the plan updates `last_planned`; only completion updates `last_done`. Completion or a policy-based skip advances a fixed `next_due`, but a skip never creates a completion entry.

## One-Off Travel Must-Do With Checklist

User request:

```text
My train leaves on 2026-10-18 at 08:00. I must pack the night before: passport, charger, medication, warm layer, and ticket. I need to buy the charger first.
```

Expected records:

```md
### C-20260710-001 - Train departure

- status: active
- date: 2026-10-18
- start: 08:00
- end:
- location/context: station
- repeats: no
- repeat_until:
- flexibility: fixed
- notes: Departure time; arrive early according to the user's travel constraints.

### T-20260710-002 - Buy travel charger

- status: active
- priority: P0
- project:
- due: 2026-10-16
- work_date:
- estimate_min: 45
- energy: medium
- context: errands
- friction: low
- depends_on:
- minimum_viable_progress: Identify a compatible charger and one shop that has it.
- notes: Must happen before final packing. The 2026-10-16 due date is a planning assumption.

### T-20260710-003 - Gather and pack luggage

- status: active
- priority: P0
- project:
- due: 2026-10-17
- work_date: 2026-10-17
- estimate_min: 45
- energy: medium
- context: home
- friction: medium
- depends_on: T-20260710-002
- minimum_viable_progress: Gather every essential item in one place.
- notes: Finish with buffer before the 2026-10-18 departure.
- checklist:
  - [ ] passport
  - [ ] charger
  - [ ] medication
  - [ ] warm layer
  - [ ] ticket
```

Expected behavior: planning works backward, puts the errand before the packing block, keeps buffer before departure, and reports a conflict immediately if the must-do work cannot fit. Checking one luggage box never marks the whole packing task done.

## Mixed Overload

When fixed commitments, recovery, P0 travel work, a regular responsibility, and pet-project sessions compete, the order is:

1. Fixed commitments and protected basic needs.
2. P0 work and deadline prerequisites.
3. Required recurring work by priority and due date.
4. Explicitly protected project rhythm and activities when capacity remains.
5. Lower-priority flexible work.

The result preserves the required buffer. If fixed commitments, protected basic needs, P0 work, and that buffer cannot all fit, it labels the plan `overloaded` and names the conflict instead of double-booking time or silently spending the buffer.
