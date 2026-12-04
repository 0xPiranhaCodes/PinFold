# Roadmap

Pinfold has no dates, because no schedule has been measured. The order comes from the
[M0 report](spikes/m0-report.md) and [ADR-0024](adr/0024-tools-in-v0-2.md).

| Milestone | Scope | Release |
| --- | --- | --- |
| Phase 0 | Repository, CI, decisions | Done |
| M0 | Risk spike on four bets | Done |
| M1 Daily driver | VT, CPU renderer on Linux, Metal renderer on macOS, fonts, IME, selection, search, OSC 133 and 7, config, escape-sequence hardening, tiered scrollback with a byte cap, `mem-gate` | Done |
| M2 Multiplexer | Core daemon, tabs, splits, prefix keys, detach and attach, reconnecting window, core hardening, reflow of cold scrollback | Done |
| M3 Agent API | Protocol, `hello` handshake, `pinfold ctl`, `pinfold mcp`, scopes, approvals, protected panes, redaction, audit log, sandbox, status engine and alerts, in the order of [ADR-0032](adr/0032-api-thread-and-m3-order.md) | Done |
| M5 Sessions | Snapshots, restore rules, workspace trust, `pinfold up`, packaging, signed releases, in the order of [ADR-0034](adr/0034-m5-sessions-plan.md) | Done |
| M4 Built-in tools | Markdown reader, file manager, diff viewer, each with its sanitizing and hardened git invocation ([ADR-0045](adr/0045-tools-are-programs-in-their-own-pane.md)) | Done |
| Agent workflow | Rewind an agent's changes ([ADR-0050](adr/0050-rewind-an-agents-changes.md)), the "needs you" inbox and alerts ([ADR-0051](adr/0051-needs-you-inbox-and-alerts.md)), session replay ([ADR-0052](adr/0052-session-replay-a-timeline-per-agent-run.md)) | Done |
| 1.0.0 | First stable release, macOS only ([ADR-0056](adr/0056-1.0-ships-before-the-external-penetration-test.md)) | Shipped 2026-12-04 |

[1.0.0](https://github.com/Rabbit-Creators/PinFold/releases/tag/v1.0.0) shipped on 2026-12-04 for macOS only, after five betas and two
release candidates. The manual Mac checks in [#213](https://github.com/Rabbit-Creators/PinFold/issues/213) passed on Apple Silicon. The
sandbox gap in [#331](https://github.com/Rabbit-Creators/PinFold/issues/331) is documented, not fixed
([ADR-0047](adr/0047-macos-sandbox-reads-other-processes-environment.md)).

**Next: [1.0.1](https://github.com/Rabbit-Creators/PinFold/milestone/11).** A patch release for macOS: terminal-conformance fixes and
test gaps found by the VT conformance matrix, the cargo-vet exemptions review
([#297](https://github.com/Rabbit-Creators/PinFold/issues/297), [#302](https://github.com/Rabbit-Creators/PinFold/issues/302)), and the manual checks on an Intel Mac
([#574](https://github.com/Rabbit-Creators/PinFold/issues/574)).

**Then: [1.1.0](https://github.com/Rabbit-Creators/PinFold/milestone/10).** Linux tarballs and a Homebrew formula, once input is checked
on real X11 and Wayland desktops ([#47](https://github.com/Rabbit-Creators/PinFold/issues/47)), and a penetration test before it ships
([ADR-0056](adr/0056-1.0-ships-before-the-external-penetration-test.md)).
