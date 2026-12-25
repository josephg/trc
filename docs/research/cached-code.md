# Keeping the compiled code of dependencies between builds

Question of the user: would what we do for std (compile it once, map it) also make rebuilds faster for programs with much generic code of other crates, or of their own?

## The answer
**For the code of dependencies: it still helps, but by half of what was first measured.** On Linux a rebuild after an edit is faster by 9 to 44 ms, of 24 to 68 ms, in the seven small programs with dependencies ("Newest series" below). At first it was 13 to 87 of 78 to 127 ms: the difference was work done twice or on one thread, which is mended for everybody. The Mac was not measured again (then 10 to 95 ms, of 65 to 200 ms). It costs 0.06 to 0.3 s once per set of dependencies, which can be done in the background, and 5 to 27 MB in `target/`. The code is the same byte for byte as without it, in debug builds. With `-O` it is not yet, so it is for debug builds first.
**For generic code of the program itself: not now.** The bound is about 15 % of a rebuild for the best case we have (derust itself), it needs a much more careful key, and a mistake there is wrong code.
**It pays by how much code of dependencies a program reaches**, not by its own size. A program without dependencies gains nothing (n100: 108 and 110 ms). `json` gains 10 to 13 ms, as most of its time is macros.

The search also found work done twice. Mending that is worth as much for some programs, and is done: see "Found on the way".

## What was measured
Eight real programs with crates from the registry: `json`, `cli`, `grep`, `serve` (HTTP), `synt` (highlighter), `wasm` (interpreter), `md` (Markdown), `dt` (diamond-types), and derust itself. `n100` is 100,000 lines without dependencies, `k100` a smaller one.
"Last call" is the compiler's call for the binary after one line of it was changed: `-g`, all threads, borrow checker on. Linux: 8 cores, x86-64, compiler built with PGO. Mac: arm64, compiler without PGO.
**Three series.** *Newest*: Linux, on branch `rebuild81`, when linking, the end of the process and the code for instances had been mended as well (below). *New*: with the first mends. *Old*: before the mends of second goes and constants. The new series was not finished on Linux when this was written: old numbers are marked, and must not be compared with new ones.

### Newest series: what a rebuild gains
Last call as cargo makes it, without `-j`, ms, medians of 15 runs, Linux. "Bodies" and "link" are phases of it.

| | first series, without | now, without | with | gain | bodies, without and with | link, the same | layer made in, ms | on disk, MB |
|---|---|---|---|---|---|---|---|---|
| json | 81.8 | 66.3 | 57.3 | **9** | 23.7, 15.4 | 3.8 | 63 | 4.9 |
| cli | 96.9 | 53.8 | 41.7 | **12** | 23.1, 12.6 | 5.8, 5.5 | 130 | 8.5 |
| grep | 101.0 | 54.3 | 22.1 | **32** | 35.8, 5.4 | 7.3, 7.0 | 196 | 14.4 |
| serve | 99.5 | 52.2 | 34.2 | **18** | 27.5, 11.6 | 7.2, 6.9 | 150 | 10.0 |
| synt | 77.5 | 42.6 | 26.0 | **17** | 28.0, 12.8 | 4.5, 4.3 | 109 | 8.7 |
| wasm | 126.9 | 67.9 | 24.0 | **44** | 42.1, 1.4 | 9.4, 9.3 | 280 | 27.3 |
| md | | 24.4 | 11.4 | **13** | 13.2, 1.0 | 3.8, 4.0 | 58 | 6.1 |
| dt | | 171 (153 to 187) | 142 (119 to 169) | about 30 | 45.7, 13.2 | 10.1, 9.2 | 297 | 15.7 |
| n100 | | 95.0 | 94.0 | 0 | 48.7, 46.8 | 12.3, 12.6 | 30 | 3.1 |

- **Linking gains nothing any more.** The first series had it on one thread when the program was small; the layer only made it cheaper by chance.
- The whole gain is now in *bodies*: code for instances, on 8 threads. With `-j 1`, or while cargo builds other crates, it is several times as large (`cli` 89 of 103 ms of one thread, `wasm` 210 of 211).
- **What a layer leaves** in `cli`: macros 13 ms, own code and instances for own types 12, linking 5.5, writing 3, the end 3. In `json` macros are 29 of 57 ms, in `dt` 63 of 142: there macros are the larger prize.
- With `-g` all sections were the same with and without a layer in the four programs compared (`cli`, `grep`, `serve`, `wasm`), but for `.debug_info` (same length) and `.debug_line`: step 2 below is still needed.

What was mended between the series, for every program: the link takes 8 threads when there is much code; memory goes back to the system on all threads at the end (15 ms on one); an `Fx` with its tables was made anew for thousands of small questions; lints read in all files of the library to find those of the program; all threads begin with instances after half a millisecond, not after 64 are waiting.

### What a rebuild gains, series before
Last call, ms, medians (Linux 15 runs, Mac 9). The *layer* is the kept code.

| | Linux, without | with | gain | Mac, without | with | gain | layer made in, ms | on disk, MB |
|---|---|---|---|---|---|---|---|---|
| json | 81.8 | 68.4 | **13** | 74.2 | 63.7 | **10** | 67 | 4.9 |
| cli | 96.9 | 53.3 | **44** | 65.0 | 49.9 | **15** | 139 | 8.5 |
| grep | 101.0 | 32.0 | **69** | 73.8 | 27.4 | **46** | 206 | 14.5 |
| serve | 99.5 | 54.4 | **45** | 66.3 | 46.5 | **20** | 156 | 10.1 |
| synt | 77.5 | 33.8 | **44** | | | | 115 | 8.8 |
| wasm | 126.9 | 39.5 | **87** | 88.5 | 33.9 | **55** | 297 | 27.5 |
| md | 39.9 old | 15.8 old | 24 old | | | | 60 old | 6.2 old |
| dt | see below | 153.3 old | | 200.2 | 105.4 | **95** | 581 old; Mac 232 | 15.9 old |
| n100 | 108.4 old | 109.9 old | 0 | | | | 31 old | 3.1 old |
| derust itself | 488.5 old | 471.0 old | 17 old | | | | 195 old | 9.1 old |

- `dt` without a layer took 472 ms on Linux in the old series, but went through the whole compilation twice. That is mended, so the difference to 153 is not the layer's gain. The Mac's row is with the mend.
- The gain is in two places. *Bodies*: grep 45.8 to 5.3 ms on Linux. *Linking*: 35.6 to 14.2 ms, nearly all of it copying the program's code and data into the output. Why code out of a layer is that much cheaper to place was not looked into. If the linker gets faster by itself, that part of the gain shrinks; on the Mac it is smaller already.
- Macros stay: `json` spends 30 of 68 ms and `dt` (Mac) 55 of 105 ms running them.

### Against rustc 1.100.1, incremental
All old. `cargo build` / last call, ms, without a layer; one kind of edit each (a: a small change in a body of the program). Cargo with nothing to do takes 11 to 36 ms of it.

| | derust | rustc | first build, rustc, s |
|---|---|---|---|
| json | 119 / 99 | 141 / 118 | not noted |
| cli | 133 / 113 | 144 / 116 | 2.6 |
| grep | 140 / 130 | **128 / 105** | 2.5 |
| serve | 143 / 115 | 173 / 145 | 4.5 |
| md | 76 / 55 | 91 / 70 | 1.1 |
| dt | 543 / 491 (two goes) | **343 / 299** | 7.6 |
| n100 | 144 / 128 | 1949 / 1935 | 9.8 |
| derust itself | 540 / 486 | 2814 / 2677 | 19.4 |

For edits that change more (types, generic fns, other crates) rustc is slower: json up to 236 ms, serve 390, dt 777; ours hardly change, but for dt, where cargo builds a second crate (up to 1196). So on small programs rustc's incremental build is about as fast as we are, and on `grep` and `dt` it was faster. **A layer matters most there.** (Since then grep's last call went from 130 to 54 ms without one, half of rustc's 105.)

### How often would kept code fit?
Real histories: each commit built, and each instance's code compared with that of the commit before. Share of the code's compile time that had not changed (Linux, one thread):

| | commits | debug | `-O` |
|---|---|---|---|
| diamond-types | 24 | 97 to 100 % | 71 to 100 % |
| derust | 27 | four of 82 to 91 %, the rest 97 to 99 % | 36, 37, the rest 87 to 98 % |

A third history (pulldown-cmark) had only 2 commits that build, and counts for nothing. For a *layer* the question is simpler: it fits until a dependency, the flags or the compiler change, whatever is edited in the program. One layer used for other edits than the one it was made with gave the same bytes 21 of 21 times.

### The bound for the program's own generic code
Kept code of std's generic fns for the program's types, the largest class in derust (799 ms of one thread; 99 % the same from commit to commit), would save about 70 to 75 of 488 ms of wall time, 15 %. In n100 about 19 of 108. That is a bound: looking things up and checking keys are not in it. Of the program's own plain fns about 80 % of the time is reading and checking, which must happen anyway to know that nothing changed.

rustc's objects hold the same generic code more than once, but little of it: 0 to 6 % of the code in these programs. So linkers meet less duplicated work than one might think.

## What I would build
**A layer is one more image**, above the one that joins a program's dependencies (`derust-set-*.img`). It holds machine code, relocations and places of panics of instances that name nothing of the program: `HashMap<String, Value>::insert` with `serde_json::Value`, but not with a struct of the program. This is step 5 of design/precompiled.md. An instance out of it is one like any other, as for std, so the linker needs no new idea.

**Which instances**: those that the program has reached (*seeds*). One build writes their names, and the layer is made by compiling an empty crate that asks for them. Nothing is made that nobody used.

**When, so that nobody waits**: after the second build with the same dependencies, by a process in the background with low priority. Not after the first: someone who builds once should not pay. Taking the code from a build that has just made it would cost no second compilation, but numbers of types and instances in it are the program's, not the image's. It would need translating, which is what images avoid.

**Key**, in the file's name: a hash of the compiler's own identity, of the set image's identity (hashes in the rlibs, so versions, features and `cfg` are in it), of target, `-C` flags and `-g`, and of whether a `#[global_allocator]` is anywhere.

**What makes kept code invalid**: nothing, ever. A layer that no longer fits has another name and is not found. There is no question of "has this fn changed?", and so none that can be answered wrongly. That is the reason to stop at dependencies.

**New seeds**: when a program reaches much that the layer lacks (say, a fifth of the time for such code), a new layer replaces it.

**Where**: `target/debug/deps`, so that `cargo clean` removes it. At most one per binary and set; older ones go when a new one is made.

**Two builds at once**: write to a name of one's own, then rename. Both write the same bytes, so it does not matter who is last. A reader keeps its mapping of the old file. std's images do so.

### Steps
| | Step | Gain | Work |
|---|---|---|---|
| 1 | Layer for debug builds, made by hand with a flag; tests compare bytes with and without | the table above, once it exists | small: the prototype has about 300 lines |
| 2 | One fixed order of constants and debug names, see below | none; makes "same bytes" true everywhere | small to medium |
| 3 | Made in the background after the second build; removal; two builds at once | nobody waits | medium: it is a process that outlives the build |
| 4 | `-O` | not measured | medium: the inliner's choices must not depend on the layer |

Stop after 3 and measure again before 4.

**Is it still worth it?** Steps 1 to 3 buy 9 to 44 ms of 24 to 68. That is a third to two thirds for programs whose own code is small, so in shares as much as ever, but in absolute time it is below what most people notice, and step 3 brings a process that outlives the build. It would come first only if a rebuild within 25 ms is a goal in itself, or for large programs with many dependencies, of which none was measured.

## What went wrong, and what is not proven
- **A real case of wrong code**: a layer had the default allocator's fns, and derust, which has an allocator of its own, got them. Those instances now stay out of seeds. The key must have it too, and the first test should be this one.
- **Same bytes** holds on Linux for 8 of 8 programs with `-g` compared without debug info, and with `-j 1`; 24 of 24 without `-g`; on the Mac 6 of 6. Not for derust itself: same code, same order, same length, but a few constants lie elsewhere, as the linker puts objects of images in order of its walk. In debug info the order of names differs. Step 2 is for both.
- **`-O`**: all 8 programs differ. The cause was not looked for. Until it is known, `-O` must not use layers.
- **Not tried**: FreeBSD, and wasm as a *target* (`wasm` above is a program); two builds at once; a layer made in the background while the machine is busy; a full disk; `cargo test`, where several binaries share dependencies and may want one layer together.
- The seeds were those of the same program at nearly the same state. How the gain fades over weeks of edits was not measured.

## Found on the way
| | What | Gain | State |
|---|---|---|---|
| read-once | bodies of a dependency were read twice | 1 to 4 % of instructions in 7 of 8 programs with dependencies | in batch 79 |
| second goes | a level attribute (`#![deny(missing_docs)]`) began the compilation again, also when `--cap-lints` took it away. Counted over 615 compilations of real crates: 200 second goes, now 33 | `dt`: 669 and 634 to 450 and 347 ms on a busy machine | handed over, `one-go` |
| constants | `len` of a slice in a const fn; `include_bytes!` | derust's own source: 363 to 45 ms of constants | the same |
| end, link, tables | see "Newest series" | 15 to 59 ms of the last call in the six programs of the first series | `link-data`, `rebuild81` |
| macro crates with `-O` | below | | branch `macro-opt`, not merged |

What still begins again: `extern crate proc_macro` or `test` (30 of the 33: loses only reading and collecting) and num_traits (3: a value that needs drop and was not foreseen).

**Macro crates compiled with optimisations.** Linux, old, compiler without PGO, medians of 7, ms:

| | first build | macros in each later build | pays after |
|---|---|---|---|
| json | 483 to 554 | 30.1 to 19.2 | 7 builds |
| cli | 505 to 601 | 13.8 to 9.6 | 23 |
| dt | 2360 to 2379 | 64.1 to 42.5 | 1 |
| serve | 826 to 1113 | 4.3 to 4.1 | never |

Not worth it for everybody. An idea for later, once something can work in the background: compile a macro crate again with `-O` when its macros have taken a certain time. For `json` and `dt` that is most of what a layer leaves.

## What others do
From knowledge, not looked up for this.
- **rustc**: keeps results of queries and object files per part of the crate, and checks by hashes what is still valid. It can keep local code, at the price of that machinery and of work on every build. `-Zshare-generics` lets a crate use instances that a crate below happens to have: a layer without choosing the seeds.
- **Go**: a cache of whole packages under a hash of their inputs. The key here is the same idea: never ask what changed.
- **sccache**: whole compilations by hash. No help for the crate being edited.
- **mold, wild**: fast linking of many objects. They do not avoid compiling generic code again.
