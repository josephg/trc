# Working on derust

What the user decided, and how the tools and machines work. Everything else is left to judgement.

## What we build
- All of stable Rust as rustc has it, in the version that `tools/rustversion.py` prints. `tools/newrust.py VERSION` moves to a new one.
- The borrow checker is off by default since 28 December 2026, while it is written anew (user): so derust accepts programs that rustc rejects. `-C borrowck=yes` or `DERUST_BORROWCK=yes` turns it on; tests that need it say `NOT RUN` without that. It never lets something through that it cannot answer. `-C borrowck=nll` gives the verdicts of stable rustc, `-C borrowck=full` takes no quick path (`tools/fullcheck.py` compares).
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

## Data in the compiler
A number that says nothing of what it is has been behind many of our bugs. So, in new code and where you change old code:
- **A token** is taken apart with `t.kind()` and `t.payload()`, not with `& 63` and `>> 6`.
- **A number that may be of several tables** is an enum, as `Asked`, `Callable`, `Linked`, `Giver` and `Home` in keys.rs. A table with a type of key, as `traits` with `TraitId`, `consts` with `ConstId` and `fns` with `FnId`, is indexed by nothing else; `expect_trait` only where the fn has asked before, else `as_trait` or `match`. If its size matters, the packed form is private to that file. No new flags in numbers, no new "+ 1, or 0", no new mark such as `NONE`: `Option` says it.
- **Looking back among tokens** goes by `G::back` (back.rs), which ends at the beginning of a file or an expansion.
- **What belongs to one body, statement or trial** goes into a struct that is made and dropped with it, not into a field that somebody has to reset.
- **Prefer the plain form**: a `Vec` in a struct with named fields, ranges and slices, and one fn that checks what must hold. `unsafe` only where a safe form was measured and is slower, or in a small structure with tests of its own.

`python3 tools/idiom.py` counts the old forms.

## Useful to know
- A crash of the compiler is never silent: it ends with code 70 and says the place, also where somebody catches panics, and beside errors of the program one line more tells of it (core/src/internal.rs).
- `DERUST_DROPPED=1` says what was left out of the words of an error, where in the compiler and why; `DERUST_DROPPED=PATH` adds that to a file, to count it over many programs.
- `DERUST_STRICT=1` turns on checks of the compiler's own state that cost time; `DERUST_STRICT=PATH` also adds each crash with its command to that file.
- `tests/asserts.sh` builds a compiler that checks each index into a table.
- `tools/format.py` formats the compiler; `quick.py` checks that.
