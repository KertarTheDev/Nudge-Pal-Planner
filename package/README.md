# NudgePal Planner for Linux ARM64 and x86-64

Alpha software. Test on fictional data or a backup first. Git must be installed.
Protect the workspace and application state with a private OS account. Keep them outside
public repositories and synced folders. Markdown and history are readable by the host administrator.

## First use

```sh
umask 077
export XDG_STATE_HOME="$HOME/.local/state/nudgepal"
mkdir -p "$XDG_STATE_HOME"
./nudgepal init "$HOME/.local/share/nudgepal/private"
```

For an existing release use `./nudgepal open /path/to/extracted-folder`.
The program recognizes its private Git repository. Commit manual edits separately before saving.
Set your timezone first. Dates default to UTC. Try these commands one line at a time.

```text
/profile Timezone=Europe/London
/profile Typical wake time=08:00
/profile Typical sleep time=22:00
/profile Meals=12:00-13:00,18:00-19:00
/add C Work | repeats=weekdays | start=09:00 | end=17:00
/add T Draft portfolio outline | priority=P1 | estimate_min=25 | energy=low
/inbox Consider a photography class
/now 30 low
/preview tomorrow
/plan week
/list
/help
```

Use /done followed by the task ID and optionally actual minutes. For recurring items use
the dated occurrence key from the schedule. Use /undo then /confirm to revert the latest
commit. /cancel discards the current proposal. Finish pending decisions before exiting.
Direct commands save immediately except for dropping an item and undo.
A simple "Add task Buy stamps" can save automatically when the model returns
that exact task without extra decisions and no likely duplicate is found.
For other model edits inspect the proposed fields before confirming.
Review pending proposals in the same session. Restarting discards them.

## Conversations

Set NUDGEPAL_MODEL to the name of a tool-capable model served by your inference server.
Set NUDGEPAL_URL to its OpenAI-compatible base URL (default http://127.0.0.1:11434/v1).
NUDGEPAL_CONTEXT defaults to 100000. Configure the same effective context on the server.
Optional NUDGEPAL_EMBED_MODEL enables similarity ranking on local Ollama.
Use NUDGEPAL_KEY for credentials. Keep secrets out of shell history and Git.

A non-loopback server requires NUDGEPAL_REMOTE=yes. Public endpoints require HTTPS.
The selected provider sees planning context, conversation and tool results. Review the
destination with each user before enabling it. Never enter personal secrets in records.

For an optional OpenRouter test with fictional data and an already exported OPENROUTER_KEY,
use these settings in a temporary shell.

```sh
export NUDGEPAL_MODEL=qwen/qwen4-35b-a3b
export NUDGEPAL_URL=https://openrouter.ai/api/v1
export NUDGEPAL_REMOTE=yes
export NUDGEPAL_KEY="$OPENROUTER_KEY"
```

Start the interactive terminal and ask "What should I do next?" Review the permissions
before approving. The model may propose edits. Review them and use /confirm or /cancel.
No decisions persist from discussion alone. Conversation history is kept in process memory.

## Telegram

Create a dedicated bot with BotFather and disable group joining. Supply PLANNER_BOT_KEY (TELEGRAM_BOT_TOKEN also works)
through a protected environment. Use the same service user and state settings for these commands.

```sh
export NUDGEPAL_HOME="$HOME/.local/share/nudgepal-bot"
./nudgepal telegram start
```

Send /start in a private chat. In another terminal with the same NUDGEPAL_HOME,
run `./nudgepal accounts list`. Verify the numeric ID independently. An entry marked requested means
a request, not approval. Substitute that number for ID below.

```sh
./nudgepal accounts approve ID
./nudgepal open "$NUDGEPAL_HOME/user-ID/private"
```

Run /approve-model locally to approve the exact endpoint and model for that workspace.
Approval does not need a running model server. Repeat after changing the policy or settings.
Alternatively bind an existing private repository with `./nudgepal accounts bind ID PATH`.
Revoke using `./nudgepal accounts revoke ID`. This keeps the files. Run a single poller.
The optional systemd example assumes the binary is installed in ~/.local/bin and a mode-600
environment file is provided. Use an absolute NUDGEPAL_HOME in that file.

Telegram stores messages and answers in cloud chats. Requested results can include actual
titles, schedules and other private information. Use the terminal for sensitive requests.
The bot does not stream tool traces. Notifications are opt-in via a record field such as
`remind=2030-05-01 14:00` in local time. Delivery is limited to 08:00-22:00 and expires
after five minutes. Do not rely on this alpha for essential reminders.

## Telegram menus

Send /start or /menu after approval. Most replies carry a keyboard. Select
Menu to return. Buttons are one-use, account-specific and expire in ten
minutes. Tapping an expired button opens a fresh menu. If the workspace
changed, select the item again. You can also type a request at any time
outside a guided input. Tap Menu to leave an input first.

| Button | Use |
| --- | --- |
| What now? | See the current action. Choose a timer, Done, Something else, Postpone or Limited time. |
| Today | See the full day and the first planning warning. |
| Capture | Enter a note, task, project, goal, event, routine, reminder, preference or someday idea. Describe to model accepts free text. |
| Adjust | Set low or high energy, an interruption, a delay or a new location. Add a commitment, clear adjustments or undo. |
| Planning | See the hour, today, tomorrow, calendar weeks, next seven days, 30 days, deadlines and conflicts. Reconsider plan requests fresh model judgment. |
| My tasks | Search titles and browse by urgency, status or type. Tap a title to change priority, record progress or select another available action. |
| Review | Check the week, current month, overdue work, conflicts and constraints. Ask model requests a review of constraints. |
| Settings | Change timezone, toggle block alerts, browse preferences, undo or open help. |

For example, choose Capture, Task and send a title. Check the proposal and
any duplicate warning before tapping Confirm. Quick note saves directly.
To replace an impractical action choose Something else to defer it for 30
minutes, or Postpone to select a duration. Unknown holds the next 24 hours.
Free earlier clears **all** temporary adjustments. Until uses local time.
Messages and requested results, including button titles, are visible to
Telegram. The model runs on the configured endpoint. Retrieved context,
tool transcripts and drafts stay out of chat.

## Flexible calendar entries

Select **My tasks > Calendar** and tap an untimed event. A missing start no
longer prevents planning. When a record lacks enough information, the planner
flags it and continues without reserving recurring time for that record.
Check **Planning > Conflicts** for the full list before relying on free time.

An approved model can suggest patterns from recurrence text and notes.
Provisional suggestions affect the forecast and can expire. Use **Review
estimate** if offered, then Confirm to save a matching pattern. Otherwise
select the timing type and enter the days and minutes.

| Button | Example input | Effect |
| --- | --- | --- |
| Flexible work | weekdays 180 | Fit three hours on each weekday around commitments and urgent recovery. Split across openings if needed. |
| Awaiting time | weekends 75 | Keep one 75-minute opening free per Monday-Sunday week on a possible day. No fixed appointment until confirmed. |
| Set one date | 2030-05-04 10:00-11:15 | Replace that week's pending allowance with an actual interval including travel. |
| Set one date | 2030-05-06 45 | Change remaining flexible work to 45 minutes for this date only. |

Use daily, weekdays, weekends or slash-separated days such as Mon/Wed.
An externally assigned appointment can still conflict with other commitments.
Check the revised plan. A date followed by 0 skips the flexible day or pending
week. To change the assigned day, enter the old date followed by clear, then
set the new date. These edits leave the original recurrence prose intact.
Elapsed time alone never reduces a flexible work estimate. Set remaining
minutes explicitly after working. Check any overlap with profile reservations.

Terminal examples use the existing calendar ID in place of ID.

```text
/edit ID allocation flex weekdays 180
/edit ID occurrence 2030-05-06 45
```

For a different entry where the organizer chooses the weekly time, use

```text
/edit ID allocation pending weekends 75
/edit ID occurrence 2030-05-04 10:00-11:15
/edit ID occurrence 2030-05-04 clear
```

## Optional activity tracking

Choose Start on an item. Pause stops its clock. Resume continues it.
Only one activity runs at a time. An interruption pauses the current
timer. Postponing a running item also pauses it. Timers continue across
restarts until stopped. Use Done only when the item is actually finished.

Terminal equivalents use the task or dated occurrence ID from the plan.

```text
/track start ID
/track pause ID
/track resume ID
/track extend ID
/done ID
```

Extend adds 15 minutes to the planned effort. Paused time spent working
reduces estimated effort unless you set remaining_min explicitly. Use
/done ID MINUTES to override the tracked duration. Tracking, postponements
and saved schedule slots are decisions recorded in data/activity-log.md in
the private Git workspace. Review reports postponements, saved slots and
time since recorded progress. Untracked work can still be marked done.

## Journeys and compatible activities

Open My tasks > Calendar, select an appointment with a fixed start and tap
Plan journey. Describe the trip to the approved model. For example, "I want
to arrive ten minutes early. Lateness is acceptable. I need ten minutes to
pack and five minutes waiting at the desk. I can drive between 11:05 and
11:45. Allow 15/20/25 minutes before 11:30 or 25/35/45 later. Stop for
coffee for 15 minutes if there is time." Provide the time windows for the
preparatory steps when asked. Check the proposed change before confirming.
Telegram refreshes its typing indicator while processing a chat request.
This is best effort and depends on connectivity.

Use the actual appointment hours. Remove any travel padding included in
those hours before adding a separate journey. Avoid a second profile
reservation for the same minutes. Here is the equivalent offline format.

```text
/add C Gallery briefing | date=2030-03-12 | start=12:00 | end=13:00 | repeats=weekly
/edit EVENT_ID journey soft 10; step 10 10:30-12:00 Pack; wait 5 11:00-11:45 Check in; drive 11:05-11:45 11:05 15/20/25,11:30 25/35/45; stop 15 Coffee
/preview 2030-03-12
/depart EVENT_ID 2030-03-12 11:34
/depart EVENT_ID 2030-03-12 clear
```

Replace EVENT_ID with the calendar ID. Enter one line at a time in the
planner, not the shell. The first number specifies preferred minutes early.
Hard arrivals must fit even with the slow estimate. Soft arrivals use the
typical time and flag possible delays. The appointment stays at its fixed
time. If arrival is late, the driving block ends visually at the appointment
boundary and the ETA shows the expected delay. When no complete approach
fits, check Conflicts. No journey time is held for an infeasible approach.

Use up to eight contiguous step or wait clauses with a duration in minutes
and a window containing that entire step. They lead into one drive. Enter
fast/typical/slow minutes for each departure band. Start the first band at
the earliest departure. The planner favors the arrival target, then a
possible stop, lower delay risk and a later departure. The stop is optional
and must fit before the target. The arrival buffer absorbs traffic delays.

Ready to leave overrides one day's departure, omitting preparation for
that date. Enter the date and time while stationary. Use clear to restore
the usual approach. No location tracking or live traffic service is used.
Only same-day journeys to timed appointments are supported.

After parking, use Log actual drive or Review > Yesterday. If departure
differed from the plan choose Other time. Skip records no driving sample.
For example, after the trip use `/travel EVENT_ID 2030-03-12 11:12 25`.
One observation per event date is saved in data/travel.md. After three
samples the median of up to 15 most recently recorded prior drives in the
same departure band and journey supplies the typical time. Observations
can widen the fast and slow estimates. Editing the journey starts a new
sample group. Undo reverses the last decision.

Capture > Hands-free audio or While waiting creates an optional idea. Enter
minimum useful minutes and a title. Mark another activity using Compatible
activities to allow a matching suggestion. Choose only preselected passive
audio for driving. Never interact with a device while driving. Waiting
ideas assume you are free to pause and read. Compatibility labels are your
decision. Suggestions take no additional time and never create debt.

```text
/add S Music history podcast | alongside=audio 10
/add S Review flashcards | alongside=waiting 5
/edit TASK_ID allows audio
/edit TASK_ID deadline_policy hard
```

Hard cutoff prevents new allocations beyond a one-time task's due date or
time. Missed tasks remain visible for review. Allow recovery restores the
default soft policy. Existing locks must be reviewed separately.

## Planning questions

Under Settings > Diagnostics, Refresh review asks the approved model to
reconsider the allocation. Look for the reviewed or local status, today's
block and overdue counts, pending questions and grouped 30-day issues.
Select Today for time blocks or open This week and choose a day. Routine
postponements and parser diagnostics stay out of the Telegram plan.

Open Questions under Planning or Review. The planner rebuilds the queue
from the current records and forecast. Answer one prompt or choose Tomorrow
to defer it until the next local day. Each saved answer is a Git decision.
Review a proposed calendar pattern before accepting it. For a pending
weekly assignment choose how many days ahead you expect to know the time.
The specific time prompt waits for that interval.

Set hours adds blocked times to the profile, e.g. weekdays 08:00-08:30.
No extra time preserves existing explicit hours and original notes.
The additional rule is stored as Reserved followed by the profile field
name. For an unclear task preference, choose a daypart to replace the
preference or Any time for an unrestricted soft preference. Use Undo to
reverse the last saved choice. Automatic model advice can temporarily
resolve preferences or reduce the profile questions shown. Local fallback
may show additional questions until the next review. Conflicts are separate
and can be browsed individually.

## Daily queues and reminders

Open Planning > Daily queues. Choose a filter and browse days. Capacity is
the time available after hard constraints, before flexible work and buffers.
The first ten matching alternatives share this capacity. They may compete for
the same slot. Today's short and low energy lists check the current time.
Select a task and use Move task to set the earliest work date through the
following week. Its original deadline still counts.

Use People to record a visitor, a birthday or unavailable hours. Match
participants or environment labels on the task or its project. Unavailability
blocks only linked activities. Opportunities influence placement without
reserving your own time. Record a fixed appointment separately once agreed.
Example terminal entries with fictional dates follow.

```text
/add P Visitor in town | participants=Rowan | effect=opportunity | date=2030-05-02 | start=13:00 | end=16:00
/add T Tour exhibit | participants=Rowan | kind=optional | estimate_min=45
/add P Rowan | date=2000-05-04 | effect=birthday
/add C Studio shift | allocation=flex weekdays 180
/add C Workshop | allocation=pending weekends 75 | notice_days=2
/add R Submit reading | period_days=20-31 | estimate_min=10
/add R File statement | period_days=1-15 | trigger=deposit received | estimate_min=25
```

Use When will I know? on a pending event to choose when to ask for a time.
Set one date confirms a specific occurrence. Flexible shifts expire each day.
An unfinished one-time task stays active. Use kind=optional for a personal
idea that need not appear in yesterday's review. Monthly windows are inclusive
and clamp to the last day in short months. Press Condition met when the
trigger happens. A monthly release resets next month. There is no automatic
monitoring of external accounts.

Under Reminders turn on Morning review and Smart reminders independently.
Both default to off. The local worker can send item titles and final questions
to your private Telegram cloud chat without a model. It checks birthdays,
opportunities, upcoming appointments within 30 minutes, unresolved dates,
task deadlines and monthly windows. Set the timezone first. Defaults allow
delivery from 08:00 until 22:00 local time. For an earlier review try

```text
/profile notify_from=7
/profile review_hour=7
/profile daily_review=yes
/profile smart_alerts=yes
```

Review > Yesterday uses the previous day's local forecast history or a saved
schedule. A new installation may have no history yet. Answer one item at a
time. Partial work can retain remaining minutes. Explicitly carry unfinished
shift work as a separate task. Answers update Git and the rolling allocation.
The bot keeps up to a month of local schedule history. Missed notifications
can expire during an outage or after a schedule change. Check the plan directly
for critical deadlines.

## Optional review and notifications

Use /month 2030-05 to see a strategic outline and /review to find blocked projects,
unclear captures and activities whose duration repeatedly differs from expectations.
Use /snooze ID 15 for a reminder in 15 minutes. The profile commands below enable optional
morning, evening, Sunday and block-start notifications. Empty values disable them.
The hour fields override the default delivery window in local time.

```text
/profile notify_from=8
/profile notify_until=22
/profile morning=08:30
/profile evening=20:00
/profile weekly=18:00
/profile notify_blocks=yes
```

Use simple time windows and weekly targets. Review saved plans after editing source tasks.
Explicit estimates take precedence. Without one, the median of at least three
same-title actual durations is used, falling back to 30 minutes. The scheduler assumes 09:00-21:00 when availability
is missing. Enter meals, recovery and commuting as explicit HH:MM-HH:MM ranges.
An event ending earlier than it starts continues into the next day. The offline scheduler
uses heuristics. Review its assumptions before relying on a deadline.

## Raspberry Pi and LAN Qwen

Use a 64-bit Raspberry Pi OS installation. Check that `uname -m` reports
`aarch64` and use the matching archive. The same procedure works on a Linux
PC with the x86_64 archive. Use Bookworm or newer with Git, CA certificates,
Bash and systemd. Install the prebuilt executable to avoid compiling on a 2 GB Pi.

From the extracted archive, as the user who will run the bot, run the following.

```sh
sudo apt-get update
sudo apt-get install git ca-certificates
umask 077
mkdir -p "$HOME/.local/bin" "$HOME/.config/systemd/user" "$HOME/.config/nudgepal"
install -m 755 nudgepal "$HOME/.local/bin/nudgepal"
install -m 644 nudgepal.service "$HOME/.config/systemd/user/nudgepal.service"
bash benchmark.sh ./nudgepal "$HOME"
```

The benchmark creates a temporary repository on the specified filesystem, times
ten commits and one week of planning, and cleans up. Measure the actual SD card
or USB SSD. The Pi does no inference. Keep Git local to the bot and use one host
at a time. A backup should include the entire private repository including .git.

Configure the inference server on your LAN for OpenAI-compatible streaming chat
and tool calls. Use the model name the server actually exposes. Allow the Pi
to reach the server and keep the endpoint off the public Internet. Plain HTTP
on a trusted LAN exposes requests to anyone able to inspect that traffic. Use
HTTPS for sensitive data. Never forward a port to this bot.

Create the following file once in Bash, replacing the example server and model.
The token is read silently. If service.env already exists, edit it instead.

```bash
umask 077
config="$HOME/.config/nudgepal/service.env"
if [ ! -e "$config" ]; then
  read -rsp 'Telegram bot token: ' token
  echo
  cat >"$config" <<SETTINGS
NUDGEPAL_HOME=$HOME/.local/share/nudgepal-bot
XDG_STATE_HOME=$HOME/.local/state/nudgepal
PLANNER_BOT_KEY=$token
NUDGEPAL_URL=http://192.168.1.20:11434/v1
NUDGEPAL_MODEL=qwen4:35b
NUDGEPAL_REMOTE=yes
NUDGEPAL_CONTEXT=256000
NUDGEPAL_TIMEOUT=180
NUDGEPAL_WORKERS=2
NUDGEPAL_DELEGATE=no
SETTINGS
  unset token
fi
chmod 600 "$config"
```

Add NUDGEPAL_KEY if the inference server requires authentication. Use simple
KEY=value settings in this file. Keep it private and outside Git. The bot and
terminal must use the same OS user, state directory and inference settings.

```sh
systemctl --user daemon-reload
systemctl --user enable --now nudgepal.service
sudo loginctl enable-linger "$(id -un)"
systemctl --user status nudgepal.service
```

Send /start privately. Load your own protected settings in a local terminal.
Confirm the numeric Telegram ID with the user independently before approving.
A request alone does not prove identity.

```sh
set -a
. "$HOME/.config/nudgepal/service.env"
set +a
bin="$HOME/.local/bin/nudgepal"
"$bin" accounts list
read -rp 'Verified Telegram user ID: ' id
"$bin" accounts approve "$id"
"$bin" open "$NUDGEPAL_HOME/user-$id/private" /approve-model
```

Set /profile Timezone=Europe/London or your own IANA timezone. To use an existing
repository, use accounts bind instead of approve and run /approve-model on the
bound path. Each person has a separate approval. Use accounts revoke ID to stop
access. The service keeps the repository. Restart the service after changing the
environment file. For troubleshooting use `journalctl --user -u nudgepal.service -n 50`.

### Outages and operations

- If Qwen is powered down, chat reports unavailability. No background replay or
  fallback provider receives the request. The next request retries automatically.
  Connection attempts have a four-second connect limit. An unresponsive connected
  model can take up to NUDGEPAL_TIMEOUT seconds per exchange (5 to 600, default 120).
- /inbox, /review and reminder delivery remain local. With automatic background
  review enabled, ordinary Telegram planning buttons use the local allocation
  immediately. Terminal requests and Reconsider plan can contact the model.
  Telegram itself needs Internet access. A down Pi cannot send an outage notice.
- Two workers are enabled by default (range 1 to 8). Each account runs in order.
  Reminders and outgoing delivery run separately. Most commands expire after 15
  minutes in the queue. Inbox capture is exempt. Buttons expire after ten minutes.
- Rate limits and selected retryable failures receive up to five delivery attempts.
  Run `nudgepal accounts deliveries` to inspect outstanding IDs without message text.
  For an uncertain delivery check the chat first. Use `nudgepal accounts retry UID`
  if missing or `nudgepal accounts dismiss UID` if received. Retry can repeat a
  message if Telegram accepted it before a connection failed. Reminders expire.
- To switch hosts stop the old service first. Transfer the protected bot home and
  private Git directories securely. Rebind any changed absolute paths and repeat
  model approval locally. Never run two pollers for the same token.

### Context and delegation

Match NUDGEPAL_CONTEXT to the server's effective per-request window. The default
is 100000. The example uses 256000. Larger windows preserve more inventory and
detail. Compact entries keep status, priority, remaining effort, due date and
project. Goals, near-term plans and relevant matches have reserved space.
Set NUDGEPAL_USAGE=yes to show reported last-turn token counts in the terminal.
The estimate is approximate and depends on language and tokenizer.

NUDGEPAL_DELEGATE=yes enables one extra, isolated title-selection request only
when inventory overflows and sufficient context is available. It sends the current
request and a bounded batch of omitted IDs and titles to the same approved model.
The server must support non-streaming JSON chat in addition to streaming chat.
No history, tools or Git permissions are supplied. Rust accepts only known IDs.
The main conversation judges duplicates and goals. Coverage can be incomplete.
Leave delegation unset to avoid the extra model call. Approval covers this setting.

## Existing workspaces

Back up the complete folder while the old planner is stopped. Verify that
`git -C PATH remote` is empty and that manual edits are committed. Open the
existing private repository or its parent with `./nudgepal open PATH`.
No separate importer is needed. Compatible fields and aliases are read in place.
Unknown fields remain in records. Review /list and /preview tomorrow before
saving. Back up custom schedule files before regenerating a date. /undo followed
by /confirm reverts the latest commit, which can include manual work.

## Adjust a day

```text
/profile Morning=high
/profile Afternoon=low
/profile Transition minutes=15
/add T Draft article | energy=high | estimate_min=45 | preferred_windows=09:00-11:30
/add R Stretch | target_frequency=2/day | estimate_min=10
/add R Water plants | cadence=daily | except=2030-05-07 | postpone=2030-05-10>2030-05-11
/add C Night shift | date=2030-05-02 | start=22:00 | end=06:00
/preview today
/plan today
```

Use /lock YYYY-MM-DD HH:MM for the start of a saved flexible block and /unlock
to release it. If you finished part of an interrupted task, record /edit ID remaining_min 20.
The live plan updates automatically. Completed and locked blocks remain. Elapsed unconfirmed work can
move forward. Time passing never marks a task done. Energy windows are preferences.
Enter a completion as /done ID 25 or /done ID@YYYY-MM-DD-02 10 for a second daily
occurrence. The last number is actual minutes. Missed routines expire by default. Use skip_policy=catch up to request recovery.
Workload hours expire even with this setting. Review exceptions manually
when postponing onto an already occupied recurrence date.

### Shared availability and project routines

A routine can belong to a project without using the project's next action.
Use session_type=routine for independent recurring work or session_type=focus
to reserve time for the next action. For older records without session_type,
the titles "Focus", "Focus session" and titles ending in " focus session"
identify focus sessions. Review legacy titles when upgrading.

Use /edit PROJECT_ID available_windows weekdays 17:00-21:00, weekends 10:00-18:00
to record confirmed participant availability. Replace PROJECT_ID and the sample
hours. Each block must fit entirely inside an allowed interval. A task can
narrow its project's hours with the same field. Omitted days have no available
slots. /now also checks availability.

The preferred_windows field ranks times within those limits. It accepts time
ranges, morning, afternoon, evening and "evening before bed". The last phrase
prefers the last two hours before the profile sleep time, starting no earlier
than 17:00. Use explicit available_windows for another person's actual hours.

## Rolling forecasts

There is no activation command. A rolling allocation starts today and covers
30 local dates. Overdue and deadline-bound tasks get priority with their
prerequisites. Flexible activities rotate according to recent service and
project load. The scheduler tries to space multiple weekly sessions. If work
cannot fit, the outlook identifies unfinished, late or unplaced items.

| Request | Result |
| --- | --- |
| /now 5 | A starting cue for the current block, limited to five minutes |
| /hour | Blocks overlapping the next hour |
| /today | Today's live allocation, even before saving any schedule |
| /preview tomorrow | Tomorrow's slice of the same allocation |
| /horizon | Seven days of detail |
| /outlook | Monthly workload, projected shortfalls, focus and milestones |

For temporary changes, say what happened and how long it affects you. Check
the proposed change and confirm. These direct commands also work offline.

```text
/adjust busy 60
/adjust low 90
/adjust high 45
/adjust place 120 office
/adjust defer 45 TASK_ID
/adjust clear
```

Replace TASK_ID with an active task, activity or routine ID. Each direct
adjustment is one decision in Git. Busy reserves time starting now. Low
delays demanding and unknown-energy work. Defer postpones a specific item.
A new duration replaces the previous one of the same kind. Adjustments last
1 to 1440 minutes and expire automatically. Clear removes all of them.
Use /undo to revert the last decision. Use /now 30 low to try a temporary
scenario without saving. For future appointments use calendar entries.

Allocation is provisional. Use /plan to snapshot a chosen span on the decision branch, for example
/plan tomorrow or /plan today 7. /plan week starts next Monday. The live plan
can move unlocked work as circumstances change. Locks and completions are
preserved. Explicit spans outside the 30 days use separate date-range planning.
The scheduler is greedy. Check risks and adjust estimates when needed.

The Telegram worker checks active repositories on startup and every minute
after each pass. The terminal computes on demand. A matching plan can be
restored for up to an hour on the same local date. Inbox-only changes reuse
the allocation. Tracking and temporary changes recheck feasibility with
recent advice. Strategic changes trigger a new review. /reconsider requests a fresh
assessment of the current week. Near-term slots receive
stronger preference than later dates. New constraints can move them.

The SQLite files in `$XDG_STATE_HOME/nudgepal-forecasts` (default under
`~/.local/state`) contain unencrypted titles, times, recent model advice,
candidate slots and warnings. Protect this directory like your workspace.
These files can be removed with the service stopped. The next request
rechecks the latest Git baseline against current conditions.
A missing or unwritable cache can reduce planning continuity.
The worker uses the same allocation for enabled reminders. A background
review can update the private schedule branch without sending a message.

Once approved, the configured model can receive
context without a chat request. Two read-only calls assess priorities and
review the week against 30-day workload. To disable unattended inference
set `NUDGEPAL_BACKGROUND=no` before /approve-model and use the same settings at
service startup. Local rolling allocation continues in either case. On-demand
planning still uses the approved endpoint. With no approval or unavailable
review the scheduler shows a labelled local estimate. Direct /plan still
saves that result. Use an OpenAI-compatible server supporting JSON object output.

- Confirmed participant and environment availability can apply across
  projects. Use identical comma-separated labels on items or projects and
  on active preference records. All matching rules must fit. A day omitted
  from a hard availability rule is unavailable. Include unrestricted days
  explicitly. Keep observations for future reviews with /add F.

Example for a shared rehearsal room:

```text
/add M Room hours | environment=studio | available_windows=weekdays 16:00-21:00, weekends 10:00-19:00
/add T Rehearse duet | environment=studio | participants=duo | estimate_min=45
/add F Short rehearsals are more useful before dinner
/preview tomorrow
```

Existing custom Markdown fields survive edits. Unknown fields in new record
commands are rejected. A model's suggested hours apply only to a forecast.
Confirm lasting preferences and participant labels through conversation or
write them explicitly in Markdown. Overdue high-priority work can override
a model suggestion with a warning. Confirmed windows always apply.

## Upgrade from alpha.1

The same steps apply to alpha.2 through alpha.13 upgrades. Use a new download directory. Check the checksum and extract only the archive
for your machine. Stop the service and back up your data and configuration
before installing. Run these commands from the new extracted directory
under the original service user. Keep any existing proxy settings.

```sh
systemctl --user stop nudgepal.service
install -m 755 nudgepal "$HOME/.local/bin/nudgepal"
install -m 644 nudgepal.service "$HOME/.config/systemd/user/nudgepal.service"
systemctl --user daemon-reload
set -a
. "$HOME/.config/nudgepal/service.env"
set +a
"$HOME/.local/bin/nudgepal" accounts list
```

For each approved repository run `~/.local/bin/nudgepal open PATH /approve-model`
in the terminal with its actual path. The approval changes because the tool
schema and policy have changed. Restart with `systemctl --user start nudgepal.service`.
Avoid restarts with pending proposals. Saved schedules stay unchanged until
you explicitly regenerate them. Check /preview tomorrow first.

Whole-hour GMT and UTC offsets in legacy profiles are read directly. A plus sign
means east of UTC. The IANA names under Etc/GMT retain their opposite sign.
Use a region/city timezone for fractional offsets and seasonal clock changes.
If a timezone is invalid, /list and /profile still work.

## Profile constraints

Run /constraints to see the time blocks Rust recognizes in your profile.
This works offline without changing files. It summarizes profile hours only.
Calendar entries and individual project availability apply separately.

- A complete range like `Tue/Thu 16-17` in a scheduled activity under
  "People who affect scheduling" reserves that time. Verify the result because
  a participant's activity may not require you. The parser recognizes common
  English weekday abbreviations, weekdays, weekends and daily. It cannot reliably
  interpret every sentence or exception.
- For explicit busy windows, use `/profile Busy=Tue/Thu 16:00-17:00, weekends 10:00-11:00`.
  This replaces the entire Busy field. Keep earlier windows when adding more.
  Meals, work hours, travel, no-go times and recovery accept ranges too.
- Deadlines without start and end times do not block an invented interval.
  Use /constraints review to ask the approved model for the next clarification
  and possible project preferences. It needs non-streaming chat completions.
  This review can only propose morning, afternoon or evening for active projects
  without an existing preference. Use /confirm or /cancel before answering.
  Confirmed preferences survive a restart. A follow-up in ordinary chat can
  propose exact availability or busy windows. Check the proposed change.
- Energy and preferences rank feasible times. They never block a slot. For
  hard limits on shared work use available_windows on the project or item.
  Item preferences take priority over inherited project preferences.

### Schedule continuity in alpha.10

Open a task, routine or project and choose Allowed hours to replace its
hard limits. Include all eligible days. For example, 08:00-20:00 requires
the whole session to finish by 20:00. Preferred hours are flexible.
The planner reuses the day's assessment across hourly recalculations while
strategic inputs match. Refresh review asks for new judgment and retains
earlier slots as preferences. New facts and changed advice can move work.
Journey and model capture descriptions can span several lines.

### Review and rebuild in alpha.11

Choose **Refresh review** in Diagnostics to reassess the existing week.
The model sees the current week and the scheduler favors keeping feasible
tasks over similarly ranked alternatives. The result includes up to three
examples of changed task or routine times. **Rebuild schedule** asks for
confirmation before starting a fresh allocation without the previous
forecast's slot preferences. Both actions retain saved locks and constraints.
If inference fails the current plan stays available. Terminal equivalents
are /reconsider and /rebuild. Renew local model approval after upgrading.

Alpha.12 includes the review changes above and adds icons alongside text
on common Telegram buttons. Icons do not change the actions.

## Schedule history

Open **Planning > Schedule history** or **Review > Schedule history**.
The latest revision appears first. Choose Older and Newer to navigate.
Compare revisions shows up to 16 block differences from the preceding
revision on shared dates. Plan & actuals shows one historical day with
recorded completions, actual minutes or review answers where available.
Use Next day for later dates. Month shows the rough 30-day outlook.

On an older revision that still overlaps this week, choose Restore schedule.
Review how many slots still fit and some examples of changes. Confirm or
cancel. NudgePal checks the current time, locks, commitments, availability
and completion status again. If the proposal expires, open it again.
Restoring never reverts your task records. To reverse a restore, select
another schedule revision. Ordinary /undo still targets a user decision.

Terminal equivalents use 1 for the latest revision and 2 for its predecessor.

```text
/plans
/plans 1 compare
/plans 2 day 1
/plans 2 month
/restore-plan 2
/confirm
```

The private nudgepal-plans branch is automatic. Do not check it out in
the running workspace. It stores week.md, month.md and nudgepal-v1.json
for recovery, including validated scheduling advice and daily evidence.
The first working plan and each new local day create a revision. A changed
decision or review can create another when the schedule materially changes.
Routine views and identical reviews do not produce a stream of commits.
The active day may change with elapsed time between revisions.

Back up the complete repository with .git and the separate service state.
A copy of just the checked-out Markdown omits schedule history. Keep both
branches local. If Diagnostics reports a Git problem, check for uncommitted
manual edits or an existing unrelated nudgepal-plans branch before retrying.
No old forecast revisions are invented during upgrade. A fresh installation
needs at least two revisions before Compare revisions becomes available.
