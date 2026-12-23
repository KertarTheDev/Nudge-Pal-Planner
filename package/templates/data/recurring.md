# Recurring Items

Use this for repeated routines, habits, chores, reviews, and maintenance.

Use `cadence` for the recurrence rule. Use `target_frequency` only for a flexible count and `preferred_windows` only for placement preferences. For a fixed cadence, set `next_due` to its first occurrence or interval anchor when known. A saved exact plan updates `last_planned`. Only completion updates `last_done` or adds a completion entry; completion or a policy-based skip may advance fixed `next_due`.

## Record Schema

```md
### R-YYYYMMDD-001 - Routine title

- status: active
- priority: P2
- project:
- session_type:
- available_windows:
- cadence:
- target_frequency:
- preferred_windows:
- skip_policy:
- estimate_min:
- energy:
- context:
- last_done:
- last_planned:
- next_due:
- notes:
```

## Records

<!-- APPEND REAL RECORDS BELOW. Do not edit the schema above. -->
