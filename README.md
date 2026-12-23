# NudgePal Planner

NudgePal turns goals, routines and appointments into a daily plan or one useful next
action. Run it in a Linux terminal or on your own machine as a private Telegram bot.

**1.0 alpha for Linux x86-64.** This version embeds RustE and runs without a coding
assistant. Try it with fictional tasks first. See the [qualification roadmap](docs/roadmap.md)
for limits on recurrence, scheduling and Telegram delivery.

[Releases](https://github.com/KertarTheDev/Nudge-Pal-Planner/releases) |
[Setup and Telegram guide](package/README.md) |
[Evaluation scenarios](docs/local-model-evaluation.md)

## Try it without a model

For a Linux alpha release, download the tar.gz and SHA256SUMS.txt into an empty folder.
With Git installed, run the following from that folder.

```sh
sha256sum -c SHA256SUMS.txt &&
  tar -xzf nudgepal-planner-v*-linux-x86_64.tar.gz &&
  cd nudgepal-planner-v*-linux-x86_64 &&
  ./nudgepal init "$HOME/.local/share/nudgepal-demo/private"
```

At the NudgePal prompt, enter one line at a time.

```text
/add T Sketch the first screen | estimate_min=25 | energy=low
/now 30 low
/preview tomorrow
/list
```

Use `/help` to see the commands. A preview leaves the workspace unchanged.
Connect a tool-capable model for conversation. The model can propose changes for
you to review with `/confirm` or discard with `/cancel`.

## Where your data goes

- Each account uses a separate local Git repository of editable Markdown files.
  NudgePal refuses workspaces with Git remotes. The files are unencrypted.
- Local planning commands work offline. A configured inference provider receives
  planning context and tool results. The default inference address is loopback.
- The optional Telegram bot sends final replies and configured reminders through
  Telegram cloud chats. Keep sensitive requests in the local terminal.

Back up existing workspaces before opening them with the alpha. Older instruction-only
releases have their own setup instructions in the ZIP.

## Build from source

Install Git, stable Rust, a C compiler, curl, tar, ripgrep and Python 3.
Run these commands from the repository root.

```sh
bash support/sdk.sh
bash support/verify-source.sh
bash support/build-release.sh
```

The bootstrap verifies the RustE v0.1.1 SDK and extracts it into the ignored
`.sdk/` directory. Cargo.lock pins the dependency graph. The test suite uses a
temporary loopback inference server and fictional Git repositories.

[Specification](docs/specification.md) | [Release procedure](docs/release.md)
