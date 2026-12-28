# One process for a whole build

How derust compiles a project with all its crates, macros and build scripts in one process: `project.rs`, `shared.rs`, and parts of `par.rs`, `instances.rs`, `bodies.rs` and `ids.rs`. **[M]** measured. The reasons, and what was measured before, are in `database_design.md` in the main worktree.

`DERUST_WORLD=PLAN derust x.rs -jN` builds a plan of calls; its form is described at the top of `project.rs`. `DERUST_TREE` does the same for one program and the libraries below it. A compilation without these is as it always was.

## What crates share

All crates lie in one set of tables. There are four ways to keep them apart:

| | How numbers are given out | Whose is it? |
|---|---|---|
| **Items**: modules, fns, types' definitions, impls, consts .. | Each crate has a *window*, the same range in all these tables. Windows are given out in the order of the plan, so that all a crate needs is below its own | `ROWS`, by the upper bits of the number |
| **Tokens** of files and of expansions | in pieces of 4096, on demand | `PIECES`, by the upper bits of the position |
| **Types, lists of types, symbols** | one by one, equal ones once | nobody's |
| **Closures, instances, constants' values, objects, IR, machine code** | one by one, made by whoever needs them first | nobody's |

Windows are why most of the compiler did not have to change: `g.base.fns..g.fns.len()` are still the own fns, and what is below `base` is still of others. **What is new is that there are holes**: never go over a whole table by number, but with `G::all`, and never make a list as long as one (`util::Pages`).

A crate sees the windows of the crates below it and no others: `G::sees_item`, `Sees`. rustc has the same rule, and an impl that is visible by accident hides errors.

**Names** are in a table for each crate. `Names::older` asks the one crate that the owner of the name belongs to (`Route`).

**Impls by trait and type, and trait items by name**, are lists that all crates add to (`Lists`). They are kept in the order of the numbers, so they don't depend on who was first. Whoever reads one skips what it cannot see. `G::impls_of` has all impls of a trait.

## What a crate leaves

`project::finish` publishes it once the signatures are known: its table of names, and `Left`, the small lists that others have to merge (exports, macro scopes, files ..). From then on its rows do not change, but for memoised answers that are the same whoever writes them.

What belongs to one program must never go into a shared row. Today that is `G::numbers` (imports), places in the file, and `Order`.

## The order of work

One pool of threads, `par::pool`, takes in this order:
1. **front ends**, of the crates whose dependencies have theirs, and programs. First the one with the most text on the way behind it;
2. **help** for somebody who waits: `par` within a crate invites whoever is idle;
3. **checks of bodies**, of the libraries that have been read.

A thread begins each piece of work with `par::fresh`: what it notes for itself (`show`, `AWAY`, `GENERIC`) was for another crate.

## Bodies

Each body is read once, *as its own crate*, with the borrow check: by the check of that crate, or before it by a program that needs its code (`dep_body`). It must never be read on behalf of another crate: then nobody checks it, and whether a wrong program is accepted depends on which thread was first. Its IR stays for whoever makes code of it.

An error in a body is told by the check of its crate alone. Who else needs that body fails with `Stop::Elsewhere`, which says nothing and does not stop that check.

### Where the bodies are kept

A body is made once, by whoever needs it first, read very often, and replaced only between builds. **[M]** `experiments/shared_slots`, on leaf (Ryzen, 16 cores) with nothing else running, 27 December 2026: ns per read of one of 100,000 bodies at random, least of 7; "same few" is one of 64 with 8 threads.

| | 1 thread | 8 | 16 | same few | bytes a place |
|---|---|---|---|---|---|
| raw pointers | 7.2 | 4.9 | 7.9 | 1.3 | 8 |
| **`OnceLock` in a flat table, with who makes it** | 6.4 | 6.7 | 8.4 | 0.4 | 24 |
| the same in pages of 1,024, old versions chained | 12.9 | 15.0 | 15.0 | 3.2 | 40 |
| `slotmap`, filled before and not changed | 14.4 | 22.2 | 7.8 | 1.2 | |
| versions in the key as in `slotmap`, flat | 27.9 | 30.6 | 61.4 | 3.6 | 24 |
| `arc-swap`, borrowed | 40.5 | 44.2 | 23.7 | 8.5 | |
| `parking_lot::RwLock` for each | 11.5 | 20.8 | 36.6 | 166 | |
| 64 mutexes with maps of `Arc` | 53.3 | 83.7 | 142 | 61 | |
| `slotmap` behind one `RwLock` | 24.2 | 199 | 582 | 187 | |

A few ns are noise. What follows: the slot owns the body and all others borrow it. No lock, no counted reference and no version in the key for what is read this often; that nobody reads a body while it is replaced is for `&mut` to prove.

## Machine code

`instances::reach` starts at the roots of a program and makes what they lead to. An instance that another program has made is there (`G::made`, `pbatch`). A thread fills a buffer and seals it, after 256 KB or when it runs out of work; from then on others may read it.

Shared code must be right for every program:
- **A call of what is only declared stays that**, through a slot. The linker of each program knows whether there is a definition, and makes it a direct call (`G::dep_fn`, `elf.rs`).
- Lines for `-g` are noted if any program of the build wants them, and written by those that do (`G::debug`).

**Shared code must be a function of the project alone**, not of who asks first. Three things broke this and showed only as other bytes with other numbers of threads: a hint table shared by all crates (`patsym`, see `no_const`), limits of the inliner that differed for own fns, and lists of all programs that the linker went over. Test with `tests/engine/w.py` at several `-j` and compare the programs.

## Edits

`DERUST_STAY=1`: after the build the process reads lines from its input. `build` builds what has changed and answers `built EXIT MS`. If the plan has another text than at the beginning the exit code is 75, too.

A file has changed if its time or length has, and then its text. For each crate with such files there are two ways:

**By crate** (always right): it and all that need it get new windows and are compiled again. The old rows stay as garbage. When the tables are full the exit code is 75, and a new process has to begin from nothing.

**By body** (`edits.rs`), for a library that no macro or build script uses, if the tokens outside of bodies of plain fns are the same:
1. The changed fns get the new tokens, of their heads too. All others keep the old ones.
2. An old stretch of source knows where its tokens are now (`Cut::is_now`, `G::newest`), so that lines are right.
3. Only the changed bodies are checked. One that was wrong is checked each time until it is right.
4. Their IR is forgotten, and the code of all that had taken it in: `shared::Taken` has who read whose body.
5. Code knows its lines. If a fn has moved, its code is made again, also that of its closures, and that of fns which macros of the file have made.
6. The programs are linked again.

Not plain are: `const fn`, `async fn`, those with `impl Trait` in the result, with items in the body, and what macros or derives make.

**When a table is full** the exit code is 75 as well, or 1 if it was the first build: `limits.rs` has the ends of all that crates take from together. No search and no wait goes on because of it. Whoever finds a table full raises an error, and notes it for the whole process, since many ask with `guard` whether something holds. Take care not to add rows under a `Mutex`: an error breaks it for the others (`VArr::has_room`). The window of one crate is another matter: it gets a larger one, `Stop::Room`. `DERUST_TABLES=types=1000` makes a table small; `tests/full_tables.py` fills each of them.

**After a build that failed** the next one is as good as the first. What was not made is as if nobody had begun (`shared::Making`), errors of constants go with the instance that had them, and what the inliner gave up is forgotten before the next build (`edits::forget_failed`). `tests/after_errors.py` compares each step with a new process.

**The oracle** is a clean build of the same sources: `tests/engine/ed.py` and `rnd.py` want the same bytes. `tools/projectfuzz.py --only-edits` makes rows of right and wrong edits in random projects, and compares exit code, programs, errors and warnings; its `KNOWN` lists what is still wrong after an edit. The oracle has found each mistake here so far, most of them as seven stale line numbers among tens of thousands. `DERUST_BY_CRATE=1` switches the second way off, to find out which one is wrong.

## When something is found too late

A file that a body names, or an error in a declaration, makes a crate be read again. Each crate has windows for `GOES` goes. The rows of an earlier go stay as garbage that nobody sees.

## What the infrastructure costs

The same generated code compiled three ways, 8 threads [M], `tests/engine/ovh.py`. "Plain" is one crate without a project: no windows, no read log, no pool, nothing kept.

| Lines | Plain, one crate | Engine, one crate | Engine, cut into crates |
|---|---|---|---|
| 524,000 | 121 ms | 149 ms | 152 ms, 60 crates |
| 175,000 | 45 ms | 57 ms | 79 ms, 100 crates |
| 244,000 | 59 ms | 72 ms | 142 ms, 300 crates |

- The tables, windows and logs cost about 25% of the time at most: engine with one crate.
- **A crate costs 1 to 2 ms of processor time**, whatever is in it: its own small tables, the names of all others, its own readers of bodies. That is some 4% of bigtree.
- Never go over what all crates below have, once for each crate. Six places did that. Each crate notes the few things that others look for (`Left`).

## What is missing

- `#[global_allocator]`: such a program needs other code behind `__rust_alloc` than the rest of the build.
- Programs with different `-C opt-level`, panic strategy or the like in one build: each kind needs a code table of its own.
- Crates with very many impls or trait items of one name: the sorted lists of `crowd.rs` are switched off.
- If the *check* of a library asks for a file, the build fails instead of reading it again.
- `extern crate test` and tests; a project on macOS and Windows was not tried.
- One row of the line table of `-g` differs with the number of threads: for a fn with a hidden type (`clap_builder`, `styled_str.rs`).
- Warnings of libraries are not told.
- The body of a `const fn` that was ever run for a constant (`cbodies`) counts as a changed item: its value may be anywhere. One that was not is a body like any other.
- An edit that adds or changes an item compiles all crates above again, even if none of them uses it. For that rows need keys, and front ends a read log.
- Memory grows with each edit, by 18 MB for a body in a library of bigtree and 38 MB for one in the program [M].
- A new file that takes precedence over one that was read (`a.rs` beside `a/mod.rs`) is not noticed, nor are changed variables of the environment.
