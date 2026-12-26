<img src="docs/nudgepal.jpg" width="96" height="96" alt="NudgePal smiling calendar">

# NudgePal Planner

Choose your next action, plan a realistic day and review the week. NudgePal runs in
a Linux terminal or as a self-hosted Telegram bot. Your plans are editable Markdown
in local Git. The Rust application embeds RustE and works without Kilo.

**Linux alpha** for 64-bit Raspberry Pi OS (ARM64) and x86-64 PCs.
[Releases](https://github.com/KertarTheDev/Nudge-Pal-Planner/releases) |
[Install and configure](package/README.md) |
[Known limits](docs/roadmap.md) |
[Tests](docs/local-model-evaluation.md)

This guide covers **1.0.0-alpha.13**. Older ZIP releases use Kilo.
When upgrading an existing Linux installation, repeat /approve-model for each
workspace after selecting your model and background settings. See the
[upgrade guide](package/README.md#upgrade-from-alpha1).

## Schedule history

Open **Planning > Schedule history** to inspect earlier weeks, compare
revisions and see reported outcomes. Restore previews the slots that still
fit. Confirmation keeps current commitments, completed work and limits.
NudgePal keeps seven detailed days and a monthly outlook on the private
`nudgepal-plans` branch. Back up the complete private repository, including
`.git`. See [schedule history](package/README.md#schedule-history).

## Planning around travel

Choose **My tasks > Calendar**, open a timed appointment and tap **Plan journey**.
Describe preparation, a departure window, drive estimates and an optional stop.
NudgePal protects the appointment and estimates when to skip the stop. **Ready
to leave** updates one occurrence. Review actual driving minutes the next day.
See [journeys and compatible activities](package/README.md#journeys-and-compatible-activities)
for timing policies, limits and offline examples.

## Reviewing a plan in Telegram

**Settings > Diagnostics > Refresh review** returns a short summary. Use
**Today** for time blocks, **Questions** for one decision at a time and
**Conflicts** for grouped scheduling issues. **Planning > Questions** also
works without inference. See the [question guide](package/README.md#planning-questions).

## Planning with other people

A visitor in town creates a chance to meet. A confirmed meeting reserves time.
Use **People** to record availability and **Planning > Daily queues** to compare
alternatives around appointments. Try **5 minutes**, **30 minutes** or **Low
energy** for something you can start now. **Move task** defers work without
changing its deadline. Unfinished weekday hours no longer create weekend debt.

Under **Reminders**, enable **Morning review** to check yesterday one item at
a time. Enable **Smart reminders** separately for birthdays, closing task
windows and upcoming appointments. Both are off by default. See the
[examples and limits](package/README.md#daily-queues-and-reminders).

## Using Telegram

Send `/start` after approval. Tap **What now?** to start, pause, finish or
postpone an action. Use **Adjust** when your energy, location or free time
changes. **My tasks** lets you select an item by title. **Planning** shows
the next hour through the next 30 days. See the [menu guide](package/README.md#telegram-menus).

The rolling plan survives restarts in a private local SQLite file per workspace.
It contains readable task information. Keep application state protected alongside
your private Git history. [Activity tracking](package/README.md#optional-activity-tracking)
is optional. A timer never completes work automatically.

## Calendar entries without a fixed start

An incomplete calendar entry no longer blocks the entire forecast. The
planner flags missing hours and can suggest a pattern from the original
description. Confirm it under **My tasks > Calendar**. Flexible work can
move around appointments. When someone else assigns a weekly slot, the
planner leaves capacity free until you know the time. See the
[calendar guide](package/README.md#flexible-calendar-entries).

## Planning a realistic week

Planning is automatic. Ask for `/now 5`, `/hour` or `/today`. Each shows a
different part of the same rolling plan. The planner allocates work across
30 days, checks deadlines and prerequisites, and rotates flexible activities.
Use `/horizon` for seven days of detail or `/outlook` for monthly load and risks.

If something comes up, say how long it will take or enter `/adjust busy 60`.
For a low-energy hour use `/adjust low 60`. The planner moves flexible work,
keeps confirmed commitments and reports conflicts. Undo is available.

The Telegram service keeps the plan current even when nobody is chatting.
After local approval, the model can receive context in the background. See
[rolling plans and privacy settings](package/README.md#rolling-forecasts).
The local scheduler continues when the model is unavailable.

## Choose a setup

| Where you run it | What you need |
| --- | --- |
| Raspberry Pi 4B, 2 GB | 64-bit OS, Git and the aarch64 archive. Run Qwen on a separate LAN server |
| Linux PC | x86_64 archive and Git. Use local inference or an approved remote endpoint |
| Terminal without a model | The same binary. Use slash commands for capture, plans, reminders and reviews |

The Pi runs the planner, Telegram poller and private repositories. It does not
load the model. [Set up a 24/7 Pi service](package/README.md#raspberry-pi-and-lan-qwen)
or run the same service on a PC. Use one poller per bot token.

## Try a day offline

Download your archive and SHA256SUMS.txt into an empty directory. Install Git first.

```sh
sha256sum --ignore-missing -c SHA256SUMS.txt &&
  tar -xzf nudgepal-planner-v*-linux-$(uname -m).tar.gz &&
  cd nudgepal-planner-v*-linux-$(uname -m) &&
  ./nudgepal init "$HOME/.local/share/nudgepal-demo/private"
```

Enter one line at a time.

```text
/profile Timezone=Europe/London
/add G Finish the portfolio
/add T Sketch the opening page | priority=P1 | estimate_min=25 | energy=low
/add R Walk | target_frequency=2/day | estimate_min=15
/now 30 low
/preview tomorrow
/plan tomorrow
/review
```

Preview leaves the decision branch untouched. Saving with /plan creates a decision commit. Lock a block
before replanning or use /undo to review and reverse the last decision.

## When the model is available

Ask "I have 25 minutes. What will help most with my goal?" or "Do I already have
a task for replacing my travel document?" The model considers goals, commitments,
relevant history and active tasks. Rust checks constraints, permissions and commits.
The context window is configurable. An optional isolated request can check titles
that did not fit. It has no tools or authority to save changes. Start with
`NUDGEPAL_DELEGATE=no` on the Pi. In a [paired test](docs/local-model-evaluation.md#context-and-availability-follow-up-2026-12-23)
both modes found the duplicate and the extra request took longer.

If the model server goes offline, chat reports the outage. Commands such as
/inbox, /now, /today, /preview and /review keep working. Reminders continue while
the bot has Telegram access. The next chat request tries the model again.

## Privacy and upgrades

- Approve Telegram users locally. Each has a separate repository, session and history.
- Only final replies, decision prompts and requested notifications go to Telegram.
  Cloud chats and model replies can contain personal information.
- The approved model endpoint receives planner context. There is no cloud fallback.
- Keep backups. Open an existing standalone private Git workspace in place.
  NudgePal refuses Git remotes. [Upgrade guide](package/README.md#existing-workspaces).
- Use fictional data first. Physical Pi and sustained multi-account testing remain open.

## Build from source

Install Git, stable Rust with Clippy and rustfmt, a C compiler, curl, tar, ripgrep and Python 3.

```sh
bash support/sdk.sh
bash support/verify-source.sh
bash support/build-release.sh
```

The bootstrap checks the pinned RustE SDK and applies two small compatibility
patches. Cargo.lock pins the dependency graph. Tests use fictional workspaces.

[Specification](docs/specification.md) | [Release procedure](docs/release.md)
