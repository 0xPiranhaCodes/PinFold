# ADR-0054: The core runs with libmalloc's space-efficient mode on macOS

- **Status:** Accepted (2026-11-29). It lowers resident memory at no cost to the default path.
- **Date:** 2026-11-28

## Context

`cargo xtask mem-gate` reads the core about 1 MB higher after 64 agent launches than with its 8
agent panes alone, with `[rewind]` on or off
([#476](https://github.com/0xPiranhaCodes/pinfold.sh/issues/476)). Those rows, and ADR-0052's
timeline rows, have their own 5.00 MB ceiling, `LAUNCH_LIMIT`, until #476 is fixed. After
ADR-0053, 1,000 API calls still leave the core about 0.25 MB over idle, of which the audit ring
is 64 KiB (#502).

The spike in [`docs/spikes/allocator-high-water`](../spikes/allocator-high-water/README.md)
finds no leak. On a running core the live heap after the launches is 77,200 bytes over idle,
65,536 of them the audit ring. The footprint is 1.11 to 1.13 MB over idle. The rest is pages that
libmalloc keeps after their blocks are freed, all in its small-block region. The likeliest
source, not traced block by block, is the grid rows of the 64 launched panes, about 2 KiB each,
freed when each pane closes. The 1,000 API calls are the same: 65,520 bytes
live, 0.26 to 0.29 MB of footprint, and no more after another 1,000 calls.

The core cannot ask for those pages back at run time. `pinfold_sys::trim` does nothing on macOS
because it assumed libmalloc returns free pages itself. It does, but late and only in part: a
program that frees 8 MB of 2 KiB blocks still has about 1 MB of them 5 s later, and in the core
about 1 MB after 90 s. `malloc_zone_pressure_relief(NULL, 0)` returned 0 bytes in both. macOS
has no public call like glibc's `malloc_trim`.

libmalloc reads `MallocSpaceEfficient` from the environment when a process starts. With it set,
freed small pages go back at once. In the spike (medians of 3, M1 Pro, macOS 27.0.1, two runs
of `measure.sh`, a loaded host):

| Row | Default, MB | `MallocSpaceEfficient=1`, MB |
| --- | --- | --- |
| Core, 8 idle panes | 2.80, 2.82 | 2.56, 2.38 |
| After 64 agent launches | 3.93, 3.93 | 2.90, 2.88 |
| After 1,000 API calls | 3.06, 3.11 | 2.61, 2.61 |
| `--replay`, 26.8 MB of truecolor output | 0.378, 0.458 s | 0.364, 0.451 s |

## Decision

1. On macOS, `pinfold-core` runs with `MallocSpaceEfficient=1`. Unless its environment holds
   exactly `1`, `main` re-executes the same binary with the same arguments and the variable set
   to `1`, before it opens a socket, a PTY or a thread. It also sets a private marker holding
   the caller's value, or saying there was none. That cost is one `execve` at start.
2. The re-executed core restores the caller's environment before it starts any thread or child:
   it removes the marker, and sets the variable back to the caller's value or removes it. So
   shells, agents, tools, `git` and `curl` start with the allocator setting the user chose. A
   caller who already set `1` gets no re-execution and keeps it. The environment changes and
   the `execve` live in `pinfold-sys`, with `// SAFETY:` comments, as `env::set_var`,
   `env::remove_var` and `execve` are `unsafe` in edition 2024.
3. A test checks that a pane's environment holds the caller's value, or no variable, and never
   the marker, as `strip_secrets` is checked.
4. When #476 is closed this way, `LAUNCH_LIMIT` goes back to `CORE_LIMIT` (4.00 MB). The
   ADR-0052 timeline rows that share it are measured again first: they read 4.15 and 4.44 MB
   on `main` today, and the spike did not measure them.
5. Linux is unchanged: it already trims with `malloc_trim` (#490) and keeps one arena.

## Alternatives

- **Keep the 5.00 MB ceiling and call the memory high water.** Nothing changes. The core reads
  about 1 MB more after a day of launches than when it started, though nothing leaks.
- **Call `malloc_zone_pressure_relief` in `trim`.** Measured: it returns nothing on macOS 27.
- **Have the window and `pinfold` set the variable when they start the core.** It does not
  re-execute, but a core started another way, by `cargo xtask mem-gate` or by hand, runs
  without it, and each launcher has to remove it from the core's children.
- **A pure-Rust global allocator in the core.** A new dependency on every hot path, with its
  own `unsafe` and its own high-water behaviour to measure.
- **mimalloc or jemalloc.** C libraries: a stop-and-ask dependency under the contributor rules.
- **Reuse grids across panes.** The rows are allocated inside the vendored
  `alacritty_terminal`, and API calls would still leave their high water.

## Consequences

- The launch row reads about 1 MB lower and the API row about 0.5 MB lower. The idle core
  reads 0.24 to 0.44 MB lower.
- After the launches 0.34 to 0.50 MB stays over idle with the variable set, of which 77 KB is
  live. That leaves the row 1.1 MB under `CORE_LIMIT` in the spike, but the gap is not zero.
- The core starts through one more `execve`, which the cold-start budget has to absorb.
- Free costs more system calls. The replay showed no slowdown; a slower host, or a workload
  that frees much more often, may.
- The variable is honoured by an ad hoc signature with the hardened runtime. A Developer ID
  build is not yet tested (#212). If libmalloc ignores it there, this ADR has no effect on
  release builds, and the gate, which runs unsigned builds, would not show it.
- Revisit if Apple adds a supported way to return free pages, or if libmalloc changes what
  `MallocSpaceEfficient` does.
