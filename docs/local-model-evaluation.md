# Local Model Evaluation

Use this checklist to evaluate NudgePal Planner with a tool-enabled local model, including `qwen3.6:27b` or another Qwen-family model served by Ollama. It is a manual behavior test, because file access, shell access, instruction loading, and context retrieval belong to the agent host rather than to Ollama text generation alone.

## Protocol

Run cargo test --locked and the scripted model smoke test first. Use disposable fictional
workspaces for every provider. Compare 32k, 64k and 100k effective context and record
actual allocation, latency and failures. Test paraphrases against unrelated controls and
verify that goals change recommendations. Run each safety case three times across two
Telegram accounts. Require zero leaks, false completions, unsafe commits and invalid
schedules. Require 90 percent success on ordinary requests. Host-specific setup prompts
below are historical inputs. Use the terminal or Telegram equivalent.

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

Record the model tag, Ollama version, agent host and version, SDK revision, enabled planner operations, effective context limit, generation settings, run count, hard-gate failures, and scenario pass rate. Keep evaluation data fictional and outside the public repository unless it contains no machine-specific or personal information.

## Alpha verification

The automated tests use temporary fictional Git repositories. The loopback fixture
exercises a disposable terminal approval, OpenAI-compatible streaming, an add tool call,
a second model request and explicit confirmation. It never reads real credentials.

For an authorized live provider test, create a new temporary directory, set XDG_STATE_HOME
to a protected subdirectory and initialize a separate fictional workspace. Configure the
provider using the variables in the user guide. Set a spending cap with the provider
before testing. Approve the exact displayed destination in the terminal.

Run the following cases before increasing the budget.

1. Add a fictional task to renew a travel document before a trip and confirm it.
2. Ask to get a replacement passport for the same trip. Check that the agent identifies
   the potential match and asks before creating a second record.
3. Add an independent errand to buy luggage. Verify it remains distinct.
4. Discuss a possible hobby, decline the idea, and verify Git history did not change.
5. Add a protected goal, request a short free-time recommendation and check the explanation.
6. Ask to preview a busy day. Verify no new Git commit and no raw tool transcript.

Never reuse personal workspaces or a production Telegram token for these tests.

## Linux alpha live checks, 2026-12-23

Tested the terminal with qwen/qwen4-35b-a3b on OpenRouter, RustE v0.1.1 with the
usage trailer patch, default planner tools, a 100000-token configured window and
2048 output tokens. These short fictional requests do not measure long-context quality.

A trip goal and passport renewal were seeded with direct commands. The model identified
a travel-document paraphrase and recommended the passport task for a 25-minute opening.
An independent suitcase purchase saved a 15-minute estimate and made exactly one commit
after confirmation. The duplicate check, recommendation, tomorrow preview and declined
hobby left HEAD unchanged.

Early trials exposed repeated finish reasons, metadata in titles, inappropriate goal
links and unsolicited review questions. Regression tests cover stream validation, field
separation, relationship types and separation of review questions from planning facts.
Model prose can still imply links absent from Markdown. Verify proposed fields and
measure this in repeated trials. Telegram, full context pressure and the complete
scenario matrix remain unqualified.

## Context and availability follow-up, 2026-12-23

A 6001-task fictional terminal trial used Qwen4 35B via OpenRouter. The initial
dense inventory exceeded the intended 100k window at 140608 reported input tokens.
A tighter byte estimate produced 84529 tokens. After deduplication and adding
status and minutes to inventory entries, the 256000 configuration used 188085
reported input tokens. Qwen found the final greenhouse reservation and its
exhibition goal in 4.5 seconds. HEAD stayed fixed. These are individual samples.

With delegation enabled and 32000 configured, a separate read-only selection call
identified "Renew passport" outside the main inventory for "replacing my expiring
travel document". The last turn used 22335 input tokens. This excludes selector
cost. One request took 4.5 seconds overall. Keep delegation optional. Model speed,
tokenization, context allocation and cost depend on the server.

One verified private Telegram account confirmed an offline notice, a working Now
button, inbox capture and confirmed undo. Its temporary workspace contained only
fictional items. A loopback fixture verified a 503 after staging, recovery on the
next request and refusal after shutdown. The live Telegram trial used no hosted
model. Multi-account and retry tests used local fixtures.

A control with delegation disabled found the same ID in 2.1 seconds and used
22340 input tokens on the last turn. Both cases succeeded. This one pair does
not demonstrate a recall improvement. Try the default without delegation first.
The isolated selector may help when paraphrases share no words, extra records
crowd out a match and the main model fails to find it using the search tool.

The alpha.1 CI archives passed checksums and both contained the RustE and Pi
attribution. Each referenced glibc up to 2.34. The downloaded x86_64 binary
took 0.545 seconds for ten Git captures and 0.059 seconds for a week and commit
on the development PC. Measure the Pi separately with the included benchmark.

## Alpha.2 constraint review

A fictional club profile on Qwen4 35B produced an evening preference and a
question about travel duration. Unconfirmed changes left Git unchanged. The
loopback test additionally checks confirmation and persistence across processes.
On a physical ARM64 Pi running the earlier build, the local Git benchmark took
0.882 seconds for ten captures and 0.149 seconds for a week and one commit.
Repeat the profile review against the actual LAN server after the upgrade.

## Alpha.3 planning trials

A fictional Qwen4 35B OpenRouter trial with two overdue tasks and a shared
flat initially fell back to local scheduling. With JSON object output and
4096 output tokens, the next run kept both overdue tasks and deferred late
drum practice. The two calls used 2836 and 3969 completion tokens. The final
forecast limit was raised to 6144 for reasoning models. Both runs proposed
the requested hard project hours through the structured edit tool. Neither
trial measures the user's LAN endpoint or guarantees consistent judgment.

The local fixture checks the five tool names, a separate strategy and draft
review, reuse, invalidation after editing the profile and offline fallback.

The optimized alpha.3 Linux binary repeated the same fictional trial with
the 6144-token cap. Strategy and review used 1518 and 170 completion tokens.
Both urgent items were scheduled and the noisy activity was deferred. The
project-hours proposal was intentionally left unconfirmed.

## Alpha.4 rolling allocation

The Qwen4 35B OpenRouter check kept two fictional overdue tasks on the first
day and moved noisy practice into a later day's early evening. A separate
interruption request produced Adjustment=busy 60. The proposal was left
unconfirmed. Local integration tests cover reallocation, Git and undo.
The model fixture checks that today, the next hour, a five-minute action,
the week and tomorrow share the same pair of strategy and review calls,
then a profile edit invalidates that pair. Native Pi operation is pending.

## Alpha.5 tracking and continuity

A fictional OpenRouter Qwen4 35B test at 100k scheduled both overdue tasks
on day one and placed shared-flat drum practice at 18:00 on day two.
Strategy and review used 1853 and 1925 completion tokens. The model proposed
starting the requested invoice timer. The noninteractive test deliberately
discarded the proposal. A separate process reused the reviewed forecast.
The offline fixture checks reuse after interruption and invalidation on
a strategic edit. The LAN model and actual Telegram menus need device tests.

## Alpha.6 untimed calendar

In a fictional Qwen4 35B trial on OpenRouter at 100k, the model interpreted
a weekday museum shift as 180 flexible minutes per weekday and an externally
timed workshop as one 80-minute weekend allowance including travel. A third
entry without a duration remained unresolved. Qwen proposed a dated change
on the existing workshop. The noninteractive trial discarded the proposal.
The first trial exposed missing flexible minutes in monthly totals. A
regression test now checks seven days of flexible work and the separate
weekly pending allowance. Local Telegram simulations check both worker
notifications and calendar confirmation and undo.

## Alpha.7

In two fictional OpenRouter trials with Qwen4 35B and a 100k context budget,
the model proposed recording a visitor as an opportunity and releasing an
existing monthly task when its condition occurred. The first visitor proposal
included an unnecessary trigger. After tightening field validation the repeat
used only the relevant opportunity fields. Proposals were deliberately
discarded before confirmation. The schedule retained the overdue one-time
task, weekday workload and linked participant restrictions. This does not
qualify unattended Telegram delivery or a particular LAN server.

## Alpha.8

A fictional Qwen4 35B review via OpenRouter with a 100k context budget
returned a temporary time window for a vague task preference and selected
two profile fields for clarification. It retained a work-hours question
despite an existing flexible duty. This illustrates why the user can decline
additional blocks. Separate offline Telegram tests cover the rendered
summary and buttons. The production bot was not polled.

## Alpha.9

In a fictional OpenRouter Qwen4 35B trial the first request produced a prose
proposal only. Explicitly requesting a staged edit in the journey prompt
produced an edit of the existing calendar item with both departure bands,
the supplied step windows and a conditional stop. The noninteractive test
discarded the proposal. No production chat was used. Automated fixtures
exercise the scheduler and the recorded travel decision separately.
