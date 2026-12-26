# The rules

All of them, for the supervisor and for every agent. (user) marks what the user decided; the rest is ours and may be changed when it is in the way.
A rule that is not here does not count. A task says only what is special about it.

## What we build
- **All of Rust, as rustc has it** (user), in the version that `tools/rustversion.py` prints; call it as `rustc +VERSION`. Valid programs compile and behave the
  same, invalid ones are rejected. A new version: `tools/newrust.py VERSION`.
- **The borrow checker never lets something through that it cannot answer** (user). That is an error, and the bug behind it gets mended. Only `-C borrowck=no`
  turns it off. The verdicts are Polonius's, those of nightly rustc; `-C borrowck=nll` has those of the stable one.
- Unstable features need a reason: std or compiling rustc (user). Otherwise they are errors, as in rustc.
- The real library, always optimised (user). One binary makes programs for all targets (user). Each optimisation has a switch (user).
- A clean build has the same bytes for every `-j` and host, as that finds bugs. An incremental one only has to behave the same.

## Order
1. Silent wrong code. 2. Valid programs that are rejected or crash the compiler. 3. Invalid programs that are accepted; those that people write every day first.

Progress is told by two numbers: tests of rustc that pass, and real programs that build and behave as with rustc (`tools/apps.py`).

## Speed
- It should feel as fast as gcc or better, on an absolute scale (user). Effort within reason; no percentages as targets (user).
- Features cost only those who use them (user). It need not be exactly zero, but it adds up, so it is measured at each landing.
- The borrow checker is on in all timings (user). Up to 29 % for it is accepted (user).
- Compile speed goes before file size (user).
- More than 5 % is measured with one pair of builds, 1 to 5 % with 8 layouts a side, less only in instructions. Do not hold up work for precise timings (user).

## Handing over
Commit, merge `main` if it has moved, then start this ONCE in the background as the last thing you do:

    python3 /Users/seph/src/derust/tools/ready.py check NAME "TEXT OF THE MERGE"

It runs quick.py and rustc's tests/ui, and puts the commit on the list for the next batch. What is not on that list is a draft and gets into no batch.
NAME stays the same for your line of work. The report needs only what the list does not say: what was won, left out, and what you are unsure of.
A batch gets the full check once, without quick.py before it.

## Tests
- Every bug that rustc's tests do not catch gets a small test of our own that fails without the fix (user), also if a fuzzer found it. Slow compilation gets one with a limit.
- All test tools set `DERUST_STRICT`: a crash of the compiler then ends it with code 70, also one that it would catch and hide. Set it to 1 when you start the compiler by hand.
  If it touches memory that is not there, it says where (`derust+0x..`, core/src/crash.rs) and which fn that is. Such a fault often shows only now and then: `tests/asserts.sh` builds a compiler that checks each index into a table.
- One target is enough for most work; the others at landings and in fuzzers (user). Fuzz only what is newest (user).
- After each landing all fuzzers run for 5 minutes with new seeds, `landing.py` does that; after changes in an area also its fuzzer by hand. None without end (user, 2026-12-26: loud, and it found little): `tools/fuzzloop.sh` only for a night when the user wants it.
- `ulimit -c 0` makes core dumps on Linux with systemd rather than preventing them. `busy` and `quiet` see to it, scripts do not touch that limit.
- Each run of rustc's tests is logged (user); the tools do that.

## Waiting
Never look again and again whether something is done (user). Start a long job once with `run_in_background` and end your turn; its end wakes you.
Put what belongs together into one job: each end of a job costs a turn. If something can only be polled, a loop within one background command does it, or a Haiku agent (user).

## Machines
- `leaf` for tests, fuzzers and timings. `simbox` belongs to the research on many crates alone until the user says otherwise (user, 2026-12-26): start nothing there; there everything goes through `busy` or `quiet` (tools/host.sh).
- Only inside `~/src/derust` there, never read the user's home; `cd DIR || exit 1` in every remote script. No sudo, no installs (user).
- The FreeBSD machine is a live web server: only our test programs, little disk, never its name in the repository (user).
- On the Mac heavy commands go through the slot, with `ulimit -t 20` for test programs and tools/memguard.py running. A program that hangs is looked at in one copy.
- Old builds on the Mac are removed after 12 hours (tools/macspace.py): keep nothing below a cargo target folder.

## Code and tools
- Readable, scripts and compiler alike (user): Python for scripts, small functions, one statement per line, normal line lengths. The compiler is formatted by `tools/format.py`, which is rustfmt and what that leaves alone; `quick.py` checks it. A branch from before that takes in main with `tools/formatmerge.py`.
  Simple, clear, idiomatic; where beauty clashes with performance or correctness, these two win (user).
- No `rm -rf` on a path from a variable that may be empty.
- If something goes wrong in our setup, mend the tool instead of promising care (user).
- Text of crates, benchmark suites and gccrs that are not ours is not copied into the repository.

## Style of the compiler's code
Taken from the user's diamond-types (`src/listmerge/merge.rs`, `src/ost/index_tree.rs`, `src/causalgraph/graph/tools.rs` there), as a direction and not to be matched closely.
What counts is that somebody who does not know the code can follow it.
- **Names are words**: `scan_cursor`, `split_point`, `is_last`. Short ones only for what is close by. An index into a table has a type of its own (`LeafIdx`), a number with a meaning a named constant, flags an enum or named bits.
- **A comment says why**: why this way and not the obvious one, why a case cannot happen, what a fast path saves and how often it is taken, what holds from here on. In the middle of complex code, right where it
  is needed, in plain sentences. Not what the next line does.
- **On top of a file** what it is for; on a type or field what it stands for, with its special values ("`usize::MAX` if unused"); on a fn that is not plain what it does, step by step if there are steps, with a table or a small drawing where that helps.
- **A long fn is fine** if it does one thing whose parts are never used alone. Then blank lines and comments part it into its steps. Split where a part has a clear name and meaning of its own, not to reach a number of lines.
- Leave early (`if .. { return; }`, `let .. else`) rather than nest. One statement per line.
- `debug_assert!` for what must hold, so that it can be read and is checked.
- Remarks like "this could be cached, but it runs rarely" are welcome: they save the next one the thought. Old code that is commented out is not.
