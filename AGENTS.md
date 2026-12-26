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
