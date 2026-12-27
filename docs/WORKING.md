# Working on derust

What the user decided, and how the tools and machines work. Everything else is left to judgement.

## What we build
- All of stable Rust as rustc has it, in the version that `tools/rustversion.py` prints. `tools/newrust.py VERSION` moves to a new one.
- The borrow checker never lets something through that it cannot answer. `-C borrowck=no` turns it off, `-C borrowck=nll` gives the verdicts of stable rustc, `-C borrowck=full` takes no quick path (`tools/fullcheck.py` compares).
- Unstable features only with a reason, such as std or compiling rustc.
- The real library, always optimised. One binary makes programs for all targets. Each optimisation has a switch.
- Compile speed is the point: it should feel as fast as gcc or better.

## Landing
`python3 tools/ready.py check NAME "TEXT OF THE MERGE"` checks a branch and puts it on the list for the next batch. `tools/landing.py` lands a batch.

## Machines
- `leaf` is for tests, fuzzers and builds, `simbox` for timings. `tools/host.sh` explains `quiet` (timings, alone) and `busy` (shared).
- Only inside `~/src/derust` there, never read the user's home, and `cd DIR || exit 1` in every remote script. No sudo or installs on `leaf`.
- The FreeBSD machine is a live web server: only our test programs, little disk, never its name in the repository.
- On the Mac: `tools/memguard.py` running, `ulimit -t` for test programs, few heavy jobs at once. `tools/macspace.py` removes old builds below cargo target folders after 12 hours.
- No `rm -rf` on a path from a variable that may be empty.

## Useful to know
- `DERUST_STRICT=1` makes a crash of the compiler end it with code 70 instead of being caught.
- `tests/asserts.sh` builds a compiler that checks each index into a table.
- `tools/format.py` formats the compiler; `quick.py` checks that.
