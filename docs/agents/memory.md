# Memory and performance

## Measuring
- Measure the process tree's proportional set size from `/proc/<pid>/smaps_rollup`; do not use
  RSS. `tools/mem` and `tools/bench.py` were specific to the removed Qt build.
- Use a real profile copy or the deterministic demo for comparisons. Never measure against the
  production profile.
- Record process start time, first frame, warm toggle, hide and quit latency on a release build
  for the final evidence. A debug build is not a performance result.
- The first run of a build compiles GPU shaders and uses more memory. Measure a warm run, one
  change at a time, twice.

## Known limits
- The toolkit-free core keeps domain state and the SQLite store separate from the Rune view tree.
- Avoid retaining large HTML bodies or images in hidden view state. Clear per-window render state
  when a window closes.
- Long store, network and file operations run on the service worker runtime, not the UI thread.
- Future numbers and baselines belong in `docs/bench/README.md`; old Qt numbers are historical.
