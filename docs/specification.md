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
- Profiles use IANA timezones. Use exact dates, unique occurrences, one dated schedule,
  capacity based on the union of unavailable intervals, configurable buffer, protected
  recovery, explicit conflicts and honest completion. Prefer one feasible next action.
- Telegram authorization precedes planner access. Never share context between accounts.
  Send requested results and decision questions only. Keep credentials and runtime
  state outside repositories. Require local administrative approval for access.
- Ship the compiled binary, quick start, fictional examples, licenses and service example.
  Root instructions, development state and private workspaces never ship.

Release binaries target x86_64 and aarch64 Linux. On a 64-bit Pi the model runs
on a separate approved server. Local commands and reminders must survive model outages.
