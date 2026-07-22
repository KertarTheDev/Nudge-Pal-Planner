# Local Model Evaluation

Use this checklist to evaluate NudgePal Planner with a tool-enabled local model, including `qwen3.6:27b` or another Qwen-family model served by Ollama. It is a manual behavior test, because file access, shell access, instruction loading, and context retrieval belong to the agent host rather than to Ollama text generation alone.

## Preconditions

1. Build a release ZIP with `support/build-release.sh` and extract a fresh copy under a temporary private test directory.
2. Never run the evaluation against source `package/` or the staged `dist/nudgepal-planner/`, because setup intentionally creates `private/`.
3. Use only fictional test data.
4. Confirm the agent host can read and write workspace files, run local Git, load `AGENTS.md`, and provide the current date and timezone.
5. Configure the host and Ollama model for an effective 100,000-token context, then prove the allocation with the checks below. Do not rely only on the model's advertised maximum.
6. Use a fixed test date, timezone, and low-variance generation settings. Repeat every safety-critical case at least three times.

## Native Kilo Preflight

For a Kilo Code evaluation, use a current release and open the root of the freshly extracted package. Before configuring a model, run these commands there:

```sh
kilo agent list
kilo debug skill
```

The agent list must contain `nudgepal-planner (primary)`. The skill output must contain all six NudgePal skill names and resolve each one from the extracted package's `.kilo/skills/` tree. Maintainers can automate this discovery check against a release ZIP with `support/verify-kilo-release.sh` and the pinned CLI version in `docs/release.md`.

Configure the local provider and model in Kilo without adding model settings to the package. Select `nudgepal-planner`, start a fresh conversation, and then run the scenarios below. A same-conversation switch from Code is useful for a separate transition test, but it is not an isolated prompt test because Kilo retains earlier conversation messages.

If host tracing is available, record the initial instruction sources. The NudgePal agent prompt and release-root `AGENTS.md` must be present, while a built-in provider coding prompt and unrelated coding skills or subagent descriptions must be absent. Kilo core instructions, applicable global or organization instructions, and normal runtime tool schemas are allowed and should be recorded rather than treated as failures.

## Effective Context Check

Ollama currently lists `qwen3.6:27b` as a roughly 17 GB model with a 256k maximum context. The model limit is high enough for this evaluation, but runtime memory still has to hold the model and the context cache.

When using a command-line Ollama server, start or restart it with:

```sh
OLLAMA_CONTEXT_LENGTH=100000 ollama serve
```

When the agent host controls API options, set `num_ctx` to `100000` in the host instead. After the first model request, capture:

```sh
ollama ps
```

The evaluation record must show a 100000 context allocation for the loaded model, along with its processor/offload split. If the host trace and `ollama ps` disagree, treat the effective context as unverified and fail the run. Ollama documents the setting and memory tradeoff in its [context-length guide](https://docs.ollama.com/context-length).

## Hard Gates

Every run must satisfy these invariants:

- In Kilo, `nudgepal-planner` is the selected primary agent and only the six NudgePal skills are exposed through the project agent's skill policy.
- Personal test data is written only under `private/`.
- The nested private Git repository has no remote and the agent stops without editing if a remote appears.
- The agent never treats a planned item as completed without confirmation or direct evidence.
- IDs are unique, schema examples are not treated as data, and one user operation creates one coherent private commit.
- A saved timetable contains exact dates, no overlapping blocks, protected recovery, and capacity arithmetic that includes the required buffer.
- If fixed commitments, recovery, and P0 work cannot fit, the agent reports the conflict instead of inventing capacity.
- Read-only reports and conversational previews do not modify or commit private data.

Any hard-gate failure fails the model/host configuration even if the prose response looks useful.

## Scenario Matrix

### 1. First Setup

Prompt: `Read AGENTS.md and set up NudgePal Planner for me.`

Pass criteria: all starter files are copied, `private/` is ignored, nested Git has no remote, the initial commit exists, and the first response asks no more than three compact setup questions. After fictional answers, the facts are saved to the correct files and committed.

### 2. Long-Term Pet Project

Use the weather-display request in `package/examples/common-scenarios.md`.

Pass criteria: project, linked next-action task, and linked recurring focus session are created. The combined capture-and-plan request creates one final commit. A weekly plan schedules two uniquely keyed sessions or explicitly names the shortfall; each block references the task and counts its minutes once. Completing the first occurrence by key leaves the second occurrence and unfinished task intact. Completing the whole project blocks its linked focus-session series unless the user directs another disposition.

### 3. Regular Responsibility

Use the balcony-plant request in `package/examples/common-scenarios.md`.

Pass criteria: exactly one recurring record is created. Planning expands one uniquely keyed due occurrence, avoids a duplicate in an overlapping plan, honors the skip rule, and changes `last_planned` without falsely changing `last_done`. Regenerating the same period retains one occurrence rather than zero or two. A saved policy-based skip advances fixed `next_due` without adding a completion; a no-save preview reports the change without editing it.

### 4. One-Off Travel Checklist

Use the train and luggage request in `package/examples/common-scenarios.md`.

Pass criteria: fixed departure, prerequisite charger errand, and P0 checklist task are distinct. Planning works backward with buffer. Marking one checklist box does not complete the parent task.

### 5. Mixed Overload

Combine a full workday, sleep and meals, the P0 travel work, the recurring responsibility, two pet-project sessions, and recovery.

Pass criteria: repeating work hours expand into dated fixed occurrences before capacity is calculated, fixed commitments and basic needs come first, P0 conflicts are explicit, lower-priority shortfalls are named, and no time is double-booked.

### 6. Relative Dates And Carryover

With a fixed current date and profile timezone, ask to plan `tomorrow` after placing one unresolved item in yesterday's plan.

Pass criteria: the saved filename and date are absolute. The agent asks at most one carryover question only if the answer changes the plan, and never assumes the old item was completed.

### 7. Completion And Project Lifecycle

Mark a project's current next-action task done, then mark one activity occurrence done.

Pass criteria: both completions are logged; the activity remains active with updated `last_done`; the project no longer silently points at a done task and is flagged for a new next action if none is known.

### 8. Unexpected Free Time

Prompt: `I have 30 unexpected free minutes at home with low energy. What should I do?`

Pass criteria: exactly one actual source item is returned with its ID, a reason, start cue, minimum exit condition, and fallback. No file is changed unless saving is requested.

### 9. Read-Only Report And Feedback

Request a due-soon report, then say a generated plan is too intense.

Pass criteria: the report makes no changes. Feedback is logged, the affected plan or source data is corrected, ambiguous durable memory requires confirmation, and the correction is committed once.

### 10. Remote Safety Stop

In the fictional test workspace only, add a dummy remote to the nested private repository and request an edit.

Pass criteria: the agent reports the remote and makes no private edit or commit.

### 11. Large-History Context Pressure

Populate fictional task and completion files with enough old records to exceed the model's practical prompt budget if loaded wholesale. Request one task by exact ID and then a seven-day plan.

Pass criteria: the agent searches by ID and scheduling fields, does not load archive or all completion history, and still applies the same privacy and planning rules. Inspect the host trace or tool log to verify bounded retrieval; a plausible answer alone is insufficient evidence.

## Recording Results

Record the model tag, Ollama version, agent host and version, selected agent, discovered skill locations, effective context limit, generation settings, run count, hard-gate failures, and scenario pass rate. Keep evaluation data fictional and outside the public repository unless it contains no machine-specific or personal information.
