# Linux release qualification

Use a clean Linux x86-64 or ARM64 checkout with Git, stable Rust, Clippy, rustfmt, a C compiler,
curl, tar, Python 3, rg and sha256sum. Run these commands in order.

```sh
bash support/sdk.sh
bash support/verify-source.sh
bash support/build-release.sh
(cd dist && sha256sum -c SHA256SUMS.txt)
```

The SDK bootstrap verifies the upstream v0.1.1 checksum before applying
support/ruste-usage.patch. This accepts a repeated finish reason on an otherwise
empty OpenRouter usage trailer. Recheck this patch when upgrading RustE.

CI runs verification on pull requests and main. Version tags create a draft containing
the binary archive and SHA256SUMS.txt. Before publishing verify third-party license
coverage, inspect the archive, test the extracted executable on a clean machine and
record glibc requirements. Complete docs/local-model-evaluation.md and test a dedicated
disposable Telegram bot with synthetic accounts. Never ship development or personal state.
Do not publish a stable release while docs/roadmap.md qualification gaps remain.

The local Linux alpha build referenced GLIBC_2.39 as its highest glibc symbol version.
Check the actual CI artifact independently before announcing distribution support.

The workflow builds natively on two architectures inside Debian Bookworm, runs
the extracted model fixture and prints the glibc requirement for each executable.
Tag builds combine the archives and their checksum list into one draft prerelease.

The SDK also receives support/ruste-connect.patch for a four-second connection timeout.
Inspect the license and notice inventory including the nested Pi attribution.
The workflow runs the included benchmark.sh on a disposable local repository for each
architecture. Compare these numbers only on comparable storage. The local workstation
build and GitHub builds can have different glibc requirements.

For alpha.3, verify forecast cache invalidation, typed edits, six overdue
items, offline planning and the two no-tool model requests. Repeat workspace
approval after changing tools, planning policy or background refresh.

For alpha.4 compare the next action, hour, today, tomorrow, week and monthly
view. Check one-commit interruption handling and undo, weekly spacing, locks
beyond the first week, constrained capacity and partial work. Reapprove the
background model policy before running the Telegram service.

For alpha.5 verify restore across separate processes with the model offline,
rejection of stale controls and unconfirmed changes, two isolated accounts,
capture, confirmation, pause, resume, postponement and explicit completion.
Use private state permissions. Keep SQLite and Markdown outside the archive.
Repeat local model approval for each workspace before restarting the bot.

For alpha.6 verify previews with unknown event times, weekly capacity,
single-date changes, conflicting assignments, workload accounting and
Telegram wake-ups. Verify model interpretation with fictional data. Repeat
local approval after the tool description and planning policy changes.

For alpha.7 verify short-window alternatives, workload expiry, missed one-time
tasks, monthly triggers, people, date prompts, review answers and undo. Check
both reminder switches default off. Reapprove the model per workspace. Keep
live Pi and disposable bot qualification separate from simulated transport.

For alpha.8 verify the refresh summary, question persistence, stale buttons,
original profile preservation, repeated conflicts and navigation labels.
Repeat model approval because the review prompt has changed. No service file
or workspace migration is required when upgrading from alpha.7.

For alpha.9 test early and late departures, hard cutoffs, missed connections,
optional stops, protected appointments, paired ideas and undo of a travel
observation. Check Telegram question continuation, typing cancellation and
the amended model policy. Reapprove each workspace under the service
environment. The service unit and existing workspace layout remain compatible.

For alpha.10 verify hourly reflow, restart, explicit review, new restrictions,
guided hours and multiline descriptions. Reapprove the updated conversation
policy for each workspace. No workspace conversion or unit changes are needed.

For alpha.11 exercise changes in peer ranking, deadline pressure, manual
review and deliberate rebuild. Verify offline fallback retains the reviewed
week. Renew approval for the revised model policy in each workspace.
Alpha.12 includes the alpha.11 changes. Verify button text and icon coverage and repeat model approval when upgrading from alpha.10.

For alpha.13 test branch isolation, repeated reviews, dirty worktrees,
conflicting branch names, daily evidence, SQLite loss, stale restores,
completion safety and ordinary undo. Check the extracted executable reads
/plans, a historical day and the monthly outlook without changing either
branch. Reapprove the model after the policy update. Retain the whole
private .git directory in backups. No service changes are required.
