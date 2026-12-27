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

Each body is read once for the check. Its IR is dropped, unless its crate is a program. Who needs one for code reads it (`dep_body`), and then it stays. Fns with hidden types (`impl Trait`) are read exactly once and stay, as such a type may have a closure in it whose number must be the same for all.

## Machine code

`instances::reach` starts at the roots of a program and makes what they lead to. An instance that another program has made is there (`G::made`, `pbatch`). A thread fills a buffer and seals it, after 256 KB or when it runs out of work; from then on others may read it.

Shared code must be right for every program:
- **A call of what is only declared stays that**, through a slot. The linker of each program knows whether there is a definition, and makes it a direct call (`G::dep_fn`, `elf.rs`).
- Lines for `-g` are noted if any program of the build wants them, and written by those that do (`G::debug`).

## When something is found too late

A file that a body names, or an error in a declaration, makes a crate be read again. Each crate has windows for `GOES` goes. The rows of an earlier go stay as garbage that nobody sees.

## What is missing

- `#[global_allocator]`: such a program needs other code behind `__rust_alloc` than the rest of the build.
- Programs with different `-C opt-level`, panic strategy or the like in one build: each kind needs a code table of its own.
- Crates with very many impls or trait items of one name: the sorted lists of `crowd.rs` are switched off.
- If the *check* of a library asks for a file, the build fails instead of reading it again.
- `extern crate test` and tests; a project on macOS and Windows was not tried.
