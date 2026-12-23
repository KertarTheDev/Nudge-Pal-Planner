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
