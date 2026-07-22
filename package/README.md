# NudgePal Planner

NudgePal Planner is a local planning workspace for an AI agent. It helps choose what to do next when tasks, routines, hobbies, responsibilities, and ideas are competing for attention.

## Quick Start

### Kilo Code

1. Install or update to a current Kilo Code extension or CLI release.
2. Extract the release ZIP and open the extracted `nudgepal-planner/` folder as the workspace. Do not open the parent download folder.
3. If Kilo was already open when you extracted the package, reload it so project agents are rediscovered.
4. Open the agent selector that normally shows agents such as Code and select `nudgepal-planner`.
5. For the cleanest planning context, start a fresh conversation and ask:

```text
Set up NudgePal Planner for me.
```

6. Let the agent create `private/`.
7. Answer only the setup questions that matter: timezone, sleep/wake times, fixed commitments, must-do tasks, and activities worth protecting.

You can switch from Code or another agent to `nudgepal-planner` in an existing conversation. Kilo changes the active agent instructions, but earlier conversation messages remain. Start a fresh conversation when old coding discussion should not be part of the planner's context.

The native agent uses a short planning prompt, loads this folder's authoritative `AGENTS.md`, disables task/subagent delegation, and exposes only the bundled NudgePal skills. It does not choose or pin your model. Kilo's core instructions, applicable global or organization instructions, and ordinary tool schemas still apply.

### Other Agentic Tools

1. Open this folder in your preferred agentic tool.
2. Ask:

```text
Read AGENTS.md and set up NudgePal Planner for me.
```

3. Let the agent create `private/`.
4. Answer only the setup questions that matter: timezone, sleep/wake times, fixed commitments, must-do tasks, and activities worth protecting.

## Local Model Compatibility

NudgePal works with a local model such as one served by Ollama only when the model runs inside a tool-enabled agent host. The host must be able to load `AGENTS.md`, read and write this workspace, run local Git commands, and provide the current date and timezone. Running `ollama run` as plain chat does not provide those file and Git tools by itself.

In Kilo Code, configure the local provider and model normally, then select `nudgepal-planner`. The package deliberately leaves the model choice to the user.

For a smaller model, keep one workspace conversation but let it load only the route-specific files named in `AGENTS.md`. A 100,000-token context is a safety margin, not a target to fill with every old plan or completion.

For `qwen3.6:27b`, Ollama currently lists a roughly 17 GB model artifact and a 256k maximum context. A 100k context therefore fits the model limit, but it also increases runtime memory use. Make sure the machine has room for both the model and its context cache.

To set 100k when serving Ollama from the command line, restart the server with:

```sh
OLLAMA_CONTEXT_LENGTH=100000 ollama serve
```

If the agent host sets request options directly, use `num_ctx: 100000` instead. After the host has sent a request and the model is loaded, run:

```sh
ollama ps
```

Confirm that the running model reports a 100000 context allocation and inspect whether it is using GPU, CPU, or a split. Do not assume that a model's maximum context or the host's setting is the effective allocation. See the official [Ollama context documentation](https://docs.ollama.com/context-length) and [qwen3.6 model page](https://ollama.com/library/qwen3.6).

## First 10 Minutes

Use plain language. The agent should create records for you.

```text
Add my work hours: Monday to Friday, 09:00 to 17:00.
```

```text
Add "finish tax paperwork by April 10" as a must-do task.
```

```text
Add guitar practice as a hobby I want to protect 3 times per week.
```

```text
Plan tomorrow.
```

## Common Scenarios

Find and protect time for a long-term pet project:

```text
Add "build a tiny weather display" as a long-term pet project. The next milestone is to sketch and annotate the first screen for 90 minutes across two stages. Protect two 45-minute sessions each week, preferably Tuesday or Saturday. Then plan next week.
```

Add a regular responsibility:

```text
Add watering the balcony plants as a recurring task every Sunday, 20 minutes, preferably before lunch. If I watered them within the previous two days, skip that occurrence.
```

Create a one-off travel checklist and plan it before departure:

```text
My train leaves on 2026-10-18 at 08:00. Add that fixed commitment. Add "gather and pack luggage" as a P0 task due the evening before with this checklist: passport, charger, medication, warm layer, and ticket. The charger must be bought first, so make that a separate errand task. Plan the final three days before the trip with buffer.
```

The planner should represent the first case as a project, next-action task, and linked recurring focus session; the second as one recurring record; and the third as a calendar commitment, prerequisite task, and checklist task.

## Daily Use

Ask for one clear plan:

```text
Plan tomorrow.
```

Ask for a broader view:

```text
Plan next week.
Plan August 2026.
```

Ask what to do right now:

```text
I have 30 unexpected free minutes. What should I do?
```

Ask for a simple report:

```text
Show me quick wins for low energy.
Show me blocked items.
Show me what is due soon.
```

Capture messy notes:

```text
Process this braindump into NudgePal Planner:

- book dentist
- maybe learn Spanish someday
- rent due on the first
- clean desk when low energy
```

Mark work done explicitly:

```text
Mark T-20260705-001 done.
```

## Privacy

Your personal data belongs in `private/`. This folder is ignored by Git and has its own local Git history so your planning data can be versioned without being published.

The agent should never add a remote to `private/`. If a remote appears, it should stop and ask you what to do.

## Best Practices

- Put real personal data only in `private/`.
- Add fixed commitments before asking for a packed schedule.
- Tell the agent when a plan is too intense, too vague, or unrealistic.
- Mark items done only when they are actually done.
- If an item is vague, let the agent put it in inbox first.
- If you feel overloaded, ask for the minimum useful next action.

## Troubleshooting

If `nudgepal-planner` does not appear in Kilo's agent selector:

1. Confirm the open workspace is the extracted `nudgepal-planner/` folder containing both `AGENTS.md` and `.kilo/agent/nudgepal-planner.md`.
2. Reload Kilo or reopen the workspace after extraction.
3. Update Kilo Code if the project-local agent is still not discovered.

Kilo CLI users can check discovery from the extracted folder with:

```sh
kilo agent list
kilo debug skill
```

The first command should show `nudgepal-planner (primary)`. The skill output should list the six NudgePal skills from this release's `.kilo/skills/` directory.

If `private/` is missing, ask:

```text
Read AGENTS.md and set up NudgePal Planner for me.
```

If the agent wants to save personal data outside `private/`, stop it and ask it to reread `AGENTS.md`.

If the agent finds a remote inside `private/`, do not continue until you understand why. The default safe state is no remote.

If the plan is too full, say:

```text
This is too intense. Keep only must-do items and recovery.
```

If the agent asks too many questions, say:

```text
Use reasonable assumptions and list them.
```

## Optional Skills

Some agent tools can load task-specific skills. NudgePal Planner includes the canonical skills under `skills/`. Release ZIPs also contain native Kilo copies under `.kilo/skills/` and Claude Code-compatible copies under `.claude/skills/`.

You do not need to understand or use skills manually. `AGENTS.md` contains the full required workflow.
