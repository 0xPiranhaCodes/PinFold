# Agent hooks: ◆ needs you from Claude Code and Codex

A pane shows ◆ needs you when its agent says so with `pane.status`. Agent CLIs don't call the
API themselves, but both run a command on events, and `pinfold ctl status <state>` reports the
state of the pane it runs in. PinFold knows the pane by its terminal, so the hook needs no ID
or token. Outside a PinFold pane the command fails and changes nothing.

A pane launched from an agent profile also reads codex-cli's own OSC 7501 states, without a
hook ([ADR-0046](../adr/0046-agent-panes-read-needs-you-from-output.md)). PinFold never reads
terminal titles, so Claude Code needs the hook in any pane. A reported state outranks what the
pane's output says until the agent reports another.

## Set up with one command

```sh
pinfold setup claude   # ~/.claude/settings.json, or $CLAUDE_CONFIG_DIR/settings.json
pinfold setup codex    # ~/.codex/config.toml, or $CODEX_HOME/config.toml
```

Each shows the change and asks first (`--yes` skips the question), keeps the old file beside
it as `<file>.pinfold-backup-<seconds>` and replaces it atomically; a symlinked file's target
is what changes. Running it again adds nothing: an event that already runs a `pinfold ctl
status` hook is left as it is. PinFold's entries go after your own, which stay in their order.
The JSON is rewritten with two-space indents and its keys sorted, which Claude Code does not
mind; the diff shows that too. A file that does not parse is refused and left alone. Codex runs one `notify`
program, so if yours is not PinFold's, `pinfold setup codex` says what to add to it and exits
1 without writing.

Each command ends in `>/dev/null 2>&1 || true`, so outside PinFold, or without `pinfold` on
`PATH`, the hook stays quiet and never fails the agent's turn.

## Claude Code

Or by hand: merge [`claude-code.json`](claude-code.json) into `~/.claude/settings.json`, or a project's
`.claude/settings.json`:

```json
{
  "hooks": {
    "Notification": [
      { "hooks": [{ "type": "command", "command": "pinfold ctl status needs-you >/dev/null 2>&1 || true" }] }
    ],
    "UserPromptSubmit": [
      { "hooks": [{ "type": "command", "command": "pinfold ctl status running >/dev/null 2>&1 || true" }] }
    ],
    "PostToolUse": [
      { "matcher": "*", "hooks": [{ "type": "command", "command": "pinfold ctl status running >/dev/null 2>&1 || true" }] }
    ],
    "Stop": [
      { "hooks": [{ "type": "command", "command": "pinfold ctl status done >/dev/null 2>&1 || true" }] }
    ]
  }
}
```

`Notification` fires when Claude Code asks for permission or waits for your input, so the
pane needs you. A tool that ran after you approved it, or a new prompt, makes it running again,
and the end of a turn makes it done.

## Codex

Or by hand: add [`codex.toml`](codex.toml)'s line to `~/.codex/config.toml`:

```toml
notify = ["sh", "-c", "pinfold ctl status done >/dev/null 2>&1 || true", "pinfold-notify"]
```

Codex runs `notify` when a turn completes, with a JSON argument appended. Under `sh -c` that
argument becomes `$1`, which the command ignores, so it never becomes the message. codex-cli
0.166.0 calls `notify` only at the end of a turn, so in a plain shell pane this shows done;
needs you at its approval prompt comes from its OSC 7501 states in an agent profile's pane.

## Tested

`the_documented_agent_hooks_set_their_panes_status` (`crates/pinfold-cli/tests/session.rs`)
reads both files, runs each command the way its CLI would, in a real core's pane, and expects
`needs-you, running, done, running, done`, each with `source: "reported"`.
