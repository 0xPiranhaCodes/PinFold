# What the core keeps after many launches and API calls (#476, #502)

The core reads about 1 MB more after #476's 64 agent launches than with its 8 agent panes alone,
and about 0.25 MB more after 1,000 API calls (#502, after ADR-0053). This spike asks whether
that memory is live (a leak, or state kept for closed panes) or pages the allocator keeps after
a free. It backs [ADR-0054](../../adr/0054-core-runs-with-space-efficient-malloc-on-macos.md).

## Answer

**The allocator keeps it, on macOS: live heap is unchanged.** Panes, tabs, run records and API
calls free what they allocate. libmalloc keeps the freed pages in the footprint and hands them
back late and in part, and `malloc_zone_pressure_relief` hands back none. With
`MallocSpaceEfficient=1` most of the gap goes.

## Scripts

- `measure.sh [runs]` (macOS, from the workspace root, after `cargo xtask mem-gate` has built
  `target/release-core`): writes the inputs of three rows, runs each `runs` times (3 by
  default) with the default allocator and with `MallocSpaceEfficient=1`, and prints the median
  `phys_footprint` (`footprint -p`, as the gate reads it) and the live heap `heap -s` counts.
  Then the median time `pinfold-core --replay` takes to drain the 26.8 MB truecolor corpus.
  - `idle`: 8 panes that sleep, read after 5 s.
  - `launch`: #476's row with `[rewind]` off, as `write_rewind_inputs` writes "off": 8 agent
    panes each launch 8 agents in tabs one at a time, then take and list checkpoints on all 64
    runs over `pinfold mcp`; read after 90 s, as `REWIND_SETTLE`.
  - `api`: #502's row, as `write_api_inputs`: one pane makes 1,000 `pinfold ctl list` calls;
    read 3 s after the last one.
- `free.c`: 4,000 blocks of 2 KiB allocated, written and all freed, then
  `malloc_zone_pressure_relief(NULL, 0)`, then a wait. Build and run as its header says.

## Results

Apple M1 Pro, 8 cores, macOS 27.0.1, 2026-11-28, `main` at 6acdce4. The host was loaded:
another session was building in parallel.

`docs/spikes/allocator-high-water/measure.sh 3`:

| Row | Allocator | Footprint, MB | Live heap, bytes |
| --- | --- | --- | --- |
| idle | default | 2.80 | 17778496 |
| launch | default | 3.93 | 17855696 |
| api | default | 3.06 | 17844016 |
| idle | space-efficient | 2.56 | 17778496 |
| launch | space-efficient | 2.90 | 17855696 |
| api | space-efficient | 2.61 | 17844016 |

```
replay, default: 0.378 s
replay, space-efficient: 0.364 s
```

- Over idle, the launches add 1.13 MB of footprint with the default allocator and 0.34 MB with
  the space-efficient one. Live heap grows by 77,200 bytes either way: 65,536 of it is the
  audit ring (ADR-0053), which the launches' API calls fill and the idle row never makes; the
  other 11,664 bytes were not traced further. `vmmap -summary` puts the footprint gap in the
  *Malloc Small* region, which holds blocks of about 1 KiB and up, such as the 2 KiB grid rows
  every pane allocates and frees when it closes.
- Over idle, 1,000 API calls add 0.26 MB with the default allocator and 0.05 MB with the
  space-efficient one, against 65,520 bytes of live heap, the audit ring. 1,000 more calls add
  nothing, so it is a high-water mark, not growth.
- The space-efficient allocator also lowers the idle core by 0.24 MB.
- The replay is no slower with it, within noise.

`free.c`, run with `5`, then with `MallocSpaceEfficient=1`:

```
start                1120 KiB          start                1024 KiB
allocated            9184 KiB          allocated            9088 KiB
freed                9184 KiB          freed                1088 KiB
pressure relief      9184 KiB (0)      pressure relief      1088 KiB (0)
after  5 s           2064 KiB          after  5 s           1088 KiB
```

The default allocator keeps all 8 MB after the free, returns none to pressure relief, and still
keeps about 1 MB 5 s later. In the core the freed blocks share pages with live ones, so after
90 s about 1 MB is still kept. The same program signed ad hoc with the hardened runtime
(`codesign -s - -o runtime`) still honours `MallocSpaceEfficient` (`freed 1088 KiB`). A
Developer ID build was not tried (#212).

## How it was found

`heap -s <pid>`, which `measure.sh` reads, and `vmmap -summary <pid>` on a running core
compared the `idle` and `launch` rows: almost the same allocations by size, and the
*Malloc Small* region's dirty and compressed pages larger by about the footprint gap. A build
whose `pinfold_sys::trim` called `malloc_zone_pressure_relief` released 0 bytes once the
launches ended. Do not use `MallocStackLogging` here: the variable reaches every pane's shell,
whose warnings then fill the panes' scrollback and change what is measured.
