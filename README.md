# NudgePal Planner

NudgePal Planner is a local, agent-led timetable planner. It helps turn a messy pool of tasks, routines, hobbies, obligations, and ideas into a concrete daily plan, weekly plan, monthly focus, or one next action.

It is for people who already know there are many useful things they could do, but do not want to spend their limited energy choosing, re-sorting, and rebuilding plans by hand.

## What It Does

NudgePal Planner gives an AI agent a simple file-based planning workspace:

- `AGENTS.md` tells the agent exactly how to behave.
- `.kilo/agent/nudgepal-planner.md` makes the planner selectable as a native Kilo primary agent without a built-in coding prompt.
- `templates/` contains starter files for tasks, calendar commitments, recurring routines, activities, projects, reviews, and generated timetables.
- `private/` is created on the user's machine during setup and stores personal planning data.
- Local Git inside `private/` keeps a private history of planning changes.
- Explicit workflows cover long-term project rhythms, recurring responsibilities, one-off must-do checklists, travel preparation, and ordinary daily planning.

The planner is designed for local-first use. There is no service, account, database, or cloud sync requirement.

Smaller local models are supported through bounded, request-specific context loading and deterministic Markdown workflows. An Ollama model still needs a tool-enabled agent host with workspace file access and local Git; plain `ollama run` chat cannot operate the planner files by itself.

The release README includes explicit setup and verification for a 100,000-token Ollama context. Maintainers can use `docs/local-model-evaluation.md` for the repeatable behavior test matrix.

## Download And Use

End users should use a GitHub Release ZIP, not a source checkout.

1. Open the GitHub Releases page for this repository.
2. Download the latest `nudgepal-planner-*.zip`.
3. Extract it into a private folder on your computer.
4. In current Kilo Code, open the extracted `nudgepal-planner/` folder, reload Kilo if needed, and select the `nudgepal-planner` agent.
5. Start a fresh conversation and ask:

```text
Set up NudgePal Planner for me.
```

When using another agentic tool, ask instead:

```text
Read AGENTS.md and set up NudgePal Planner for me.
```

Switching to the planner inside an existing Kilo conversation changes the active agent instructions but keeps earlier messages. Use a fresh conversation when old coding context should be absent.

After setup, add tasks and commitments in plain language:

```text
Add "renew passport before August" to NudgePal Planner.
```

Ask for plans:

```text
Plan tomorrow.
Plan next week.
I have 30 unexpected free minutes. What should I do?
Show me quick wins for low energy.
```

Mark work done explicitly:

```text
Mark T-20260705-001 done.
```

## Privacy Model

Personal planning data belongs only in `private/` inside the extracted release package.

The agent is instructed to:

- create `private/` on first setup
- keep `private/` ignored by Git
- initialize a separate local Git repository inside `private/`
- never add a remote to that private repository
- stop and ask if a remote ever appears

Do not put real personal planning data in this public source repository. The examples here are fictional.

## Best Practices

- Add fixed commitments first: appointments, work hours, classes, deadlines, sleep, meals, and travel.
- Keep task descriptions plain and concrete.
- Split anything that feels large or vague.
- Mark items done when they are actually done; otherwise the planner treats them as unfinished.
- Tell the agent when a plan was too intense, too vague, or scheduled at the wrong time.
- Use the inbox for rough notes instead of forcing every idea into a perfect category.
- Keep secrets, account details, medical details, and highly sensitive notes out of public issues and source files.

## Source Repository

This repository is the public source project. The end-user package lives under `package/` and is published through GitHub Releases.

Important source files:

- `package/AGENTS.md`: canonical instructions for end-user planning agents.
- `package/.kilo/agent/nudgepal-planner.md`: native Kilo agent definition.
- `package/README.md`: quick start shown to users in the release ZIP.
- `docs/specification.md`: product and privacy contract.
- `docs/release.md`: release process.
- `docs/local-model-evaluation.md`: manual small-model and Ollama behavior test matrix.
- `.github/workflows/release.yml`: release ZIP builder.

## Maintainer Checks

Before releasing, run:

```sh
bash support/verify-source.sh
VERSION=0.1.0 bash support/build-release.sh
npm install --global @kilocode/cli@7.4.11
bash support/verify-kilo-release.sh dist/nudgepal-planner-v0.1.0.zip
```

The release ZIP should be directly usable after extraction. It must not contain root development docs, `.git/`, `private/`, secrets, local paths, or real user planning data.
