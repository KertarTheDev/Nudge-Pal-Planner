# NudgePal source development

Read docs/specification.md, docs/roadmap.md and docs/release.md before changes.
Root instructions govern source development. package/AGENTS.md is the embedded conversational policy.
Keep RustE responsible for orchestration, the model for judgment, Rust for constraints,
transactions, context selection and permissions. Keep terminal and Telegram on the same service.
Preserve strategic context at 100k and test paraphrases and duplicate decisions.
Every account owns an isolated existing or new local Git workspace. Preserve unknown Markdown,
refuse remotes and never publish user data. Only final answers go to Telegram.
Use fictional fixtures only. Never commit secrets, machine paths, private data or runtime state.
Keep private/ ignored at root and in package/. Never add lowercase agents.md.
Update specification, release docs and workflow together for packaging changes.
Run cargo fmt --check, cargo clippy, cargo test, release smoke checks and source checks
(rg --files, rg -n 'agents.md|private/' ., ASCII scan of public documentation).
Record remaining qualification gaps in docs/roadmap.md.

Telegram is the primary daily interface. Keep source IDs inside opaque actions.
Maintain forecasts, review checkpoints and reminder state per workspace.
External availability is context. Only explicit commitments consume capacity.
Never turn an elapsed workload into debt or elapsed time into completion.

When a durable design constraint changes, update these instructions and
docs/specification.md in the same change. Review package/AGENTS.md for
model-facing decisions. Keep implementation details in the specification,
qualification gaps in the roadmap and personal preferences in private data.
Add a fictional regression test for each scheduling invariant.

Keep one automatic 30-day allocation with a detailed first week. Reading
a view must not trigger a reshuffle. Preserve feasible placements across
refreshes and restarts. Recheck deadlines, prerequisites, availability and
interruptions before honoring a prior placement. Respect earliest starts
and fit whole sessions inside hard windows. Preferences only rank options.
Keep travel separate from appointment time and count each interval once.
Offer common decisions through Telegram buttons and show saved constraints.
Ask one actionable question at a time. Keep pending decisions authoritative
in the service and bind confirmations to the exact proposal.
Review the visible week before replacing any work. Preserve feasible peers
of similar priority across changes in focus. Never grant a discarded draft
the standing of a visible plan. Keep deliberate rebuild separate from review.
Pair icons with readable text on common Telegram controls. Keep callback values independent of presentation.

Keep accepted schedule baselines on the account's private nudgepal-plans
Git branch. Preserve decision HEAD, index and undo. Publish only material
changes from committed workspace data. Recover the week and day evidence
after cache loss. Restore requires a revision-bound preview, confirmation
and current feasibility checks. Never infer outcomes from historic slots.
