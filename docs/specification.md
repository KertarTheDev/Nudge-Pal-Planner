# NudgePal application contract

NudgePal is a Linux Rust application. The terminal and independent Telegram bot share
the planner service. TelegramHelper has no access. Each approved account has a private
Markdown repository, derived search data, local preferences and conversation.
A shared RustE v0.1.1 model evaluates goals and semantic intent. Only planner operations
are registered. The host validates changes and performs all Git work.

The product retains the planning semantics and fictional scenarios described in
[the historical reference](planning-contract.md). The following rules supersede legacy
host procedures. See [roadmap](roadmap.md) for implementation gaps.

- Use the embedded package/AGENTS.md for dialogue. Rust owns operational workflows.
- Include goals and the active inventory on each conversational request. Use lexical
  and optional local semantic retrieval for detail. Target 100k effective context.
- Preserve existing Markdown, identifiers, history and unknown fields. Open compatible
  repositories directly. Refuse remotes. Stage discussion separately from final decisions.
  Each saved decision is one private commit. Undo creates compensating history.
- Profiles accept IANA names and legacy whole-hour GMT or UTC offsets. Use exact dates, unique occurrences, one dated schedule,
  capacity based on the union of unavailable intervals, configurable buffer, protected
  recovery, explicit conflicts and honest completion. Prefer one feasible next action.
- Telegram authorization precedes planner access. Never share context between accounts.
  Send requested results and decision questions only. Keep credentials and runtime
  state outside repositories. Require local administrative approval for access.
- Ship the compiled binary, quick start, fictional examples, licenses and service example.
  Root instructions, development state and private workspaces never ship.

Release binaries target x86_64 and aarch64 Linux. On a 64-bit Pi the model runs
on a separate approved server. Local commands and reminders must survive model outages.

## Deployment and context

A configurable context window (100000 default, 256000 recommended when supported)
reserves room for the answer and tools. Put goals, project links, near-term plans and
matching records ahead of background inventory. Preserve structured estimates in
the inventory. On overflow an optional read-only model call may select candidate IDs
from omitted titles using the same approved endpoint. No tools, session or other
accounts enter that call. Validate every returned ID and ask before saving additions
with incomplete coverage.

Keep Telegram updates and replies in local SQLite queues. Run one job per account at a
time, with a bounded total worker count. Bind inline confirmations to a proposal and
account revision. The offline path must handle refused connections and failed inference
after a staged change without saving or replaying the decision. Reconnect on demand.
Include a temporary-workspace Git benchmark and a systemd user unit with both builds.

## Project membership and time constraints

A project link groups work. Only recurring focus sessions use the project's
next action and consume its estimate. Independent routines retain their own
duration, title and occurrence history. Completing a project blocks its focus
sessions while leaving independent routines alone. A member must fit both
its own available_windows and its project's available_windows. Preferences
rank feasible slots and cannot override those limits.

## Profile interpretation

Use the same explicit time ranges for /now and scheduling. Read the source
profile on each request, without copying reservations into the calendar.
Partial deadlines do not establish a start or duration. /constraints lists
recognized profile reservations locally. /constraints review uses an approved
model call without tools. It can ask one question and suggest an existing
profile daypart for an active project. Validate the response and stage soft
preferences for confirmation. Never let this review create a hard window.
Ordinary conversational updates still use guarded tools and confirmation.

## Rolling planning

Treat expired deadlines as recovery work. Protect overdue P0/P1 items and
prerequisites before discretionary work, preserve original deadlines and
explain outstanding items. Fixed commitments, locks and confirmed windows
remain binding. A decision about one day never silently saves other days.

With approval, use separate read-only RustE calls for strategic judgment and
review of the draft week against the profile, inventory, prior feedback and
30-day workload. Validate advice as transient choices over known IDs.
Rust computes times and rechecks feasibility. Confirm durable participant and
environment rules separately. Background forecasts are disposable per-account
data, never decisions. Keep offline planning available with explicit provenance.

Keep the model API limited to read, add, edit, done and plan. Preserve the
terminal command surface separately. Reuse the record validator for edits and
additions. Never accept an unrecognized field as evidence of a scheduling rule.
Use matching participants and environment labels on M rules and items or their
project. Apply each matching availability rule as an additional intersection.

Cache the rolling allocation in memory and local SQLite by workspace,
input revision and start date for up to one hour. Check current approval
before contacting the model.
Automatic Telegram background review is part of the approval manifest. Poll
after startup and every minute after each pass independently of reminders.
Disabling unattended inference leaves rolling allocation active. Never commit a background draft to Git.

## One rolling plan

Anchor allocations to the current local day. Every live view including now,
the hour, today, tomorrow and monthly workload uses the same 30-day simulation.
The detailed week and rough monthly projection are views. They require no
activation. An explicit save only snapshots the requested days. Expiring
interruptions, low energy and postponements are decisions. Recompute displaced
work without assuming completion. Preserve locks and expose impossible deadlines,
unallocated important work and neglected optional items. Keep the five-tool API.

## Persistent planning and optional tracking

Persist derived forecasts, previous candidate slots, assessment and risks in
per-workspace SQLite outside Git. Revalidate after edits and interruptions.
Protect the current action and near-term slots most strongly, then today,
then the week. Confirmed facts and deadlines override continuity. Never
persist an unconfirmed proposal as the live forecast. Keep explicit tracking,
postponement and completion decisions in Markdown. Time alone is never proof
of completion. Use the same service for text and buttons. Bind action buttons
to account, revision, item and workspace version. Refresh expired menus.

## Untimed commitments

Keep previews available with unresolved start times. Flag incomplete or
malformed hours. Absent a usable rule, do not invent a reservation. Accept
validated provisional model advice for active untimed calendar entries.
Persist confirmed patterns and dated exceptions via the existing edit tool.
Allocate movable minutes per eligible date, subject to availability and
capacity. Hold one contiguous opening per pending calendar week, with no
invented start or notification. Replace that allowance with the confirmed
interval for the week. Count flexible effort and pending capacity separately.
Wake Telegram request and delivery workers after durable queue writes.

## Telegram-first planning

Use a shared calendar for fixed commitments, movable workload and pending
allowances. External events affect matching people only. Distinguish bounded
periods and conditional obligations from one-time backlog and optional work.
Build contextual choices from feasible candidates across the rolling horizon.
Keep per-day evidence for restartable morning review. Record answers in Git.
Offer opt-in local reminders and review, respecting quiet hours and notice
lead times. Hide identifiers in Telegram results and keep actions bound to
the account, revision and applicable item.

## Telegram reviews

Keep terminal evidence local. Present a compact refresh result, navigable
days and grouped conflicts. Derive individual clarification prompts from
current records, eligible dates and validated planning advice. Model advice
can prioritize questions but cannot create a reservation. Save additional
profile blocks separately from source prose. Scope answers to the current
workspace revision. Explicit postponements last until the next local date.

## Journeys and timing policies

Resolve timed appointments and locks before same-day journey chains. Use
explicit preparation windows and departure bands. Reserve each feasible
approach once before flexible work. Keep appointment times intact and
surface infeasible journeys. Prefer early arrival and make stops conditional.
Hard arrivals use the slow bound. Soft arrivals allow an explicit delay.
Separate one-date readiness overrides and actual drive evidence from the
recurring pattern. Never infer completion from elapsed travel. Learn only
from earlier reported observations for that journey and departure band.
Only explicitly compatible activities may receive optional companions.
Reserve no extra time for them and allow only passive audio during drives.
Default one-time deadlines retain overdue recovery. Explicit hard cutoffs
limit new allocations. Keep account-scoped Telegram typing feedback free
of planner content and stop it when processing ends or approval changes.

## Schedule continuity

Refresh elapsed capacity hourly on demand. Reuse the assessment while the
local day and strategic inputs match. Show the original assessment age.
Explicit review requests a fresh assessment without erasing the prior
allocation. Prefer still feasible times throughout the detailed week.
Recheck confirmed windows, earliest dates, deadlines and interruptions on
reflow. Minimum duration alone implies no cutoff. Show saved timing fields
in Telegram and offer a validated whole-session hours edit. Accept multiline
model descriptions while keeping structured command fields single-line.

## Review and rebuild

Show the existing detailed week to the strategy pass. Use only the live
allocation for continuity. Prefer previous independent tasks among peers
before using new focus rankings. Preserve dependency order, deadlines and
hard eligibility. Explicit /reconsider requests fresh judgment about the
current week. /rebuild starts without derived placement preferences.
Retain saved constraints, history and locks. Keep the prior plan during
inference and on failure. Compare the resulting week with the prior week
and show up to three task or routine changes in the manual review result.
Use an icon alongside the readable text on common Telegram buttons. Keep opaque actions independent of the displayed label.

## Private working plan history

Publish the first working plan, each new local day and material changes from
committed inputs or completed reviews on refs/heads/nudgepal-plans. Each
revision includes week.md for seven days, month.md for 30-day totals and
milestones, plus local recovery metadata and the decision commit ID.
Use Git objects and a conditional ref update. Keep the worktree, index and
decision branch untouched. Reject a conflicting branch and dirty worktree.
Never include raw model responses, prompts, retrieval, conversations or
credentials. Repeated navigation, draft edits and identical reviews are
not revisions. Preserve the live SQLite cache and explicit /plan workflow.

On cache loss reconstruct placements from the latest baseline, recheck
the current clock and records, and recover daily evidence for review.
Protect unaffected peers before replacing a displaced activity. The
scheduler still validates the whole horizon. Show changes between adjacent
revisions and join each day's plan with explicit outcomes. Use completed
durations matched to the same day's plan over the preceding seven days
as capacity evidence. Require a confirmed, still matching proposal before
restoring slots on overlapping dates. Never roll back records or locks.
