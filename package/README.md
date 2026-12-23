# NudgePal Planner for Linux x86-64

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

Create a dedicated bot with BotFather and disable group joining. Supply TELEGRAM_BOT_TOKEN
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

Ask a question locally to approve inference for that workspace before bot conversations.
Alternatively bind an existing private repository with `./nudgepal accounts bind ID PATH`.
Revoke using `./nudgepal accounts revoke ID`. This keeps the files. Run a single poller.
The optional systemd example assumes the binary is installed in ~/.local/bin and a mode-600
environment file is provided. Use an absolute NUDGEPAL_HOME in that file.

Telegram stores messages and answers in cloud chats. Requested results can include actual
titles, schedules and other private information. Use the terminal for sensitive requests.
The bot does not stream tool traces. Notifications are opt-in via a record field such as
`remind=2030-05-01 14:00` in local time. Delivery is limited to 08:00-22:00 and expires
after five minutes. Do not rely on this alpha for essential reminders.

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
An estimate defaults to 30 minutes. The scheduler assumes 09:00-21:00 when availability
is missing. Enter meals, recovery and commuting as explicit HH:MM-HH:MM ranges.
Avoid overnight blocks and unsupported free-form calendar rules. The offline scheduler
uses heuristics. Review its assumptions before relying on a deadline.
