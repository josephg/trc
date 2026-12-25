# Files, cfg, crates and images

Design for step 2 of the order of work, and what became of it. Numbers of the design: EXPERIMENTS 31, of what is built: 36. **[M]** measured, **[I]** inferred. All steps of the plan are done; each part ends with "As built".

## Decisions
| | Decision | Evidence |
|---|---|---|
| Files | read with `open`/`read`/`close` into pieces of one source region, by the thread that lexes them; tokens dense in one array; files numbered afterwards in the order of the source | [M] core's 330 files at `-j 4`: 11.1 ms, 9.5 as 32 equal parts |
| cfg | decided by whoever meets the attribute: walk, fields, bodies. The lexer knows nothing of it, tokens never change | [M] at most +0.7% |
| Crates | one name space of ids. Module 0 stands above all crates; each crate has a root below it | [M] prototype; without crates at most 0.1 ms slower |
| Libraries | an **image**: the compiler's own tables after signatures, mapped at the start of each table. Ids in it are final, the program's go behind | [M] +0.2 to 0.45 ms for 24.5K fns |
| Dependency bodies | stay tokens. A fn of an image is compiled when something refers to it, as an instance without arguments | [M] 1,308 of 24.5K fns: 5.7 ms at `-j 1`, 2.5 at `-j 8` |
| std for all targets | **one finished image per target, inside the compiler's executable**, not compressed | [M] below |
| Several dependencies | one image for the *set* of dependencies of a crate, cached under a hash; if one of them has all others in it, that one | [M] 8 crates of 45K lines: 98 ms once, then 0 |

## Files
- Workers share a queue. Whoever has lexed a file walks it and queues what its `mod x;` name. `join` then goes through the files in the order in which the source names them, so numbers and messages
  do not depend on the schedule. Large files are cut into chunks as now.
- A token's position is no longer its byte offset plus the chunk's number: a chunk records where its source and its tokens start. `srcpos` and `place` change, nothing else reads it.
- `x.rs` or `x/mod.rs`, `#[path]`, `cfg_attr(.., path = ..)`, directories of inline modules: done in the lab; the files found are those rustc lists for core, alloc and std, but for three that hold only docs [M].
- `mod x;` out of a macro of the user (tokio's `cfg_rt! { mod x; }`) becomes known during expansion: the file is loaded then, as a late hole. `cfg_select!` and `cfg_if!` are decided in the walk.
- Textual scopes of macros go through files in source order: `scopes` runs over the files after `join`.
- `open` costs 14 us on macOS and 2 us on Linux. Not worth it: `openat`, relative paths, `mmap` per file, `fstat` for the size, fewer threads for opening [M].


**As built** (`load.rs`, `collect.rs`), where it differs:
- `mod x;` is `mod x {`, the file, `}`. The walk ends its chunk there and goes on in a new one; `in_order` puts the chunks of all files in the order of the source. From then on nothing knows of files: numbers and output are exactly those of the same program in one file.
- Positions: the text of all files lies in one region below 2^27, tokens have positions of their own, `Cut` maps a token to its text. 128 MB of text is the limit, as before.
- Large files (over 256 KB) are read one after the other by all threads together, small ones by one thread each. With many small files the table of symbols has to grow, because their number is not known before they are read.
- A chunk that ends within a module that is off makes the file be read again in one piece.
- Files that macros name are loaded one after the other. Rare enough.
- The runtime of wasm is a file more, `<runtime>`, in a module without a name, which no path can reach.
- Every file is checked to be UTF-8, in the thread that lexes it.
- Which of several errors is shown does not depend on the schedule: it is chosen by the order of the source.

## cfg
**Supported now:** `#[cfg]` and `#[cfg_attr]` on items, modules, `use`, impl, trait and extern items, fields, variants, statements and arms; `all`, `any`, `not`, `true`, `false`; `cfg!`; `--cfg name`, `--cfg name="value"`.
What is off must consist of valid tokens with matching brackets and need not parse. Names are compared as symbols.
**Waits:** cfg on elements of lists (arguments, array and struct literals, patterns), on parameters and generics, `#![cfg]` in blocks and impls (on modules and files it works); a block whose last expression is followed only by statements that are off; `cfg_select!`.
In core, alloc and std outside `core::arch` there are about 2,120 `#[cfg]`: fns 711, impls 312, `use` 299, modules 259, fields, variants, arms, parameters and the like 183, blocks 79, macro calls 78, `let` 49 [M].
**In macros:** text of a macro is not looked at; attributes in an expansion are decided where the expansion is read, with the cfgs of the crate being compiled. For a macro of a dependency that is what rustc does too.
**Rejected:** *in the lexer*: it cannot tell an attribute from the arguments of a macro. *Overwriting tokens that are off*: writes to pages that others read, and an image could not be shared.

The set comes from `--target` and `--cfg`. The list in `main.rs` is that of arm64 macOS for now; it belongs in the target description.

## Crates
**Names.** Module 0 holds the names of crates (the extern prelude) and nothing else. `pub` means visible in module 0, `pub(crate)` in the crate's own root. So `is_visible` stays as it is. `crate` and `$crate` are
the root above a module; `super` of a root is an error; `::x` looks in module 0. A first segment is looked up in the module, then among primitive types, then in module 0. Macros exported by a crate are owned by its root.
The prelude of std becomes a glob import that every module falls back to.

**Impls.** Those of an image are in lists per (trait, head of the type), like all others. The program adds to a list by putting its own in front, in its own name table, so nothing in the image is written. Coherence
is checked where the program adds, against the rest of that list only. Selection therefore costs what it costs now, whatever the number of impls, but for long lists: 6.7 ns per impl passed [M]. In core 4,179 of 4,843 lists have
one entry, 64 have more than 16, the longest are `Shl` and `Shr` for `&_` with 314 [M]. A question is asked once per program, so this is 1-2 us each; if it shows up, lists longer than 16 get a second key, the head of the first argument.

**Orphan rule** (not in the prototype): `impl Tr<T1..> for T0` needs `Tr` of this crate, or a `Ti` of this crate with no bare type parameter before it; `&`, `&mut`, `Box` and `Pin` (`#[fundamental]`) count as what they hold. Inherent impls only for types of this crate. Both compare an id with
`base`, once per impl. Negative reasoning about foreign types ("upstream may add an impl") matters for overlap checks of blanket impls and waits.

**Editions** belong to a crate. Few things differ in what we read: keywords (`async`, `dyn`, `try`, `gen`), paths of 2015, `|` in macro patterns, lifetimes of temporaries (2024), what closures capture. Tokens in an image are past that; a flag per crate root is
enough for bodies. Tokens of a macro keep the edition of the macro's crate, which matters only for the keywords. For now `--edition` is only kept, everything is read as 2021.

**Command line** like rustc's: `--crate-type bin|lib`, `--crate-name`, `--extern name=path`, `--cfg`, `--target`, `--edition`, `-o`, `-L dependency=`. Cargo takes another compiler through `RUSTC`. Beyond the
above it needs `-vV`, `--print` (cfg, sysroot, file-names), `--emit=dep-info,metadata,link`, `--out-dir`, `-C metadata`/`extra-filename`, `--error-format=json` and `--cap-lints` [I, from knowledge of cargo, not tried]. Build scripts and proc macros are programs of the *host*:
proc macros mean loading code that rustc's interface expects, and wait.

**As built** (`opts.rs`, `collect.rs`, `imports.rs`)
- Each crate has its own names for others: `EXT | name` in its root. `extern crate x as y` defines a name in a module and, in the root, one of these. `$crate` has a symbol of its own per crate, defined in module 0.
- Impls of a crate may be for traits and types of others; those that others may still add count as possible (`Fx::knowable`), as do those of `Copy` and `Clone` for types of others.
- `#[macro_export]`, `#[macro_use]` with and without a list, `pub use` of crates, macros and all else, C names (`no_mangle`) defined in one crate and declared in another.
- Command line: `--crate-type bin|lib|rlib`, `--crate-name`, `--extern`, `--edition`, `--cfg`, `--emit link,metadata,dep-info`, `--out-dir`, `-C metadata|extra-filename`, `-vV`, `--print`, `--error-format=json`, and lints and `-C` options that change nothing for us. `#![crate_type]` and `#![crate_name]` count too.
  With `RUSTC=derust`, `cargo build` works for workspaces of path dependencies (`tests/cargo.sh`), with a build again only of what changed. It says that it is the rustc whose library it has.
- **Waits:** build scripts and proc macros (host programs with std), `--test`, `dylib`, `cdylib`, `staticlib`, `non_exhaustive` for users of a crate, `--extern noprelude:`, clashes of a crate's name with one that a macro made (E0659).

## Images
**What is in one:** all tables of `G` that `signatures` leaves behind, tokens, the text, keys and hash table of symbols, the tables of names and types, the fns from `extern` blocks. For generated code with the shape of real code (482K lines, 24.5K fns) 17.4 MB: tokens 9.6, names 3.1 (at most half full), fns 1.5, symbols 1.2, the rest 2.0 [M].
**What is not:** pointers. Bodies in IR (`gbodies`) and objects of constants have some, so generic bodies and constants that are not scalars are made again on demand.

**Loading** is one `mmap(MAP_PRIVATE | MAP_FIXED)` per section over the start of the reserved table. Pages that the program writes become copies. No entry is touched: 25-30 mappings, whatever the size.
- *Symbols*: a name new to the process is looked up once in the image's hash table and the answer kept in the process's own. So names in the program cost one more probe each, those of the image nothing.
- *Names and types*: own table first, then the image's. Names ask the image only about owners that are in it.
- Ids need no translation, therefore tokens and signatures are used as they lie in the file.

**On demand.** A reference to a fn of the image without parameters becomes instance (fn, `()`). Whoever takes it checks the body from tokens and compiles it. A generic fn is checked by whoever needs an instance first (the others wait, which cannot deadlock: checking a body needs no other body).
Constants likewise, under the lock that constants with parameters already use. Instances are placed in the order in which code refers to them, so the program is the same for every `-j` [M]. For the crate being compiled all bodies are checked, as now.
All threads must take part even if the program is one line, since the work is in the image. Linking must loop over what was reached, not over the tables.

**Several dependencies.** Ids that are final cannot be had for two images made apart. Three ways:
1. *An image per set of dependencies.* Made once by compiling them together on top of std's image, kept under a hash of (compiler, target, cfgs, contents). No cost for the program. A new set costs one front-end pass over its crates (29 ms up to signatures for the million lines of r1m, `-j 8` on leaf). **Take this.**
2. *Numbers relative to a crate*, translated while a body is copied out: about 1 ns per token [I], but every table lookup gets a translation too. Rejected: it costs the case that matters most, std.
3. *Moving an image when it is loaded*: touches every entry, 10 ms and more for std [I]. Only as a tool to make (1).

**As built** (`image.rs`)
- An image is written from memory after `signatures`. It holds one crate and names the image it stands on (path and sum of the content), so images form a row down to core. What is new in each table is a section; the few words that a crate changes below (lengths, chains of names,
  a few flags; about 60 places, 7 KB) are a list of changes against the sections as they are in their files, so only that of the last image is applied. Sections up to 32 KB are copied when loading, larger ones mapped, except for the page that they share with the image below.
- *Tables to look in*: number n of the row has the symbols, names and types of the last lowbit(n) crates in its hash tables (1 2 1 4 1 2 1 8 ..), so a name that is nowhere asks log2(n) tables, and each crate is stored log2(n) times at most, of these tables only. The joined images (`derust-set-*`) have the sections of the other tables of up to 16 crates again in the same way: a program on 110 crates that know nothing of one another put thousands of small pieces in place for each of them.
- *Versions*: the image below is looked for at its old path, next to the one that needs it, and in the directories of `-L`; it must have the sum noted. Else it is an error ("it needs `x`, which has changed or is missing: compile it again"), also if it was made from the same text but got other
  numbers. For cargo that is no case: it compiles what depends on a crate again. Core and sets, which anybody may make again, are always made on one thread up to the signatures, so they come out the same.
- `--reproducible`: the same for any library, and no time of the file in the head, so its bytes depend only on what it is made from. Costs 2 of 10 ms for 30K lines, 100 of 200 ms for 1M lines (Mac, `-j 8`), and whoever uses it must read it whole for the sum. Programs are always the same, however the
  images were made (`tests/damage.py`).
- *Why that is not the default* (2026-12-24, Mac under some load, least times): syn 30.4 -> 26.7 ms, 100K lines in one file 22 -> 29 ms, 1M lines 180 -> 289 ms; all 376 libraries of the trees, called as cargo does, 6030 -> 6895 ms (+14%): nothing below 100 KB of source, +16 to +35% above
  300 KB, bitvec 395 -> 770 ms. Programs are the same in any case. Putting tables in order as they are written is no way out: mapping the numbers in tokens and rows and building the table of names anew take an estimated 4 to 8% for 1M lines and 3% for syn (a model on random tables, without finding
  the order). Nor are there bytes to win: with several threads the file of syn is twice as long, but that is holes; on disk it is 3.78 against 3.44 MB. The time in the head stays: if it is that of the file, nobody reads the whole file for its sum.
- A compilation stands on one row. `stand` in `main.rs` takes one that has all crates wanted, else makes `derust-set-<hash>.img` beside the libraries (or in the temporary directory) by compiling the missing ones again, one on top of the other, from the text in their images. All in one process, which gives back the tables of each before the next (`util::give_back`): 40 MB each, or 6 GB for the 100 crates below an empty one that names 60. Crates of others (`Crate::outer`) go below those of the workspace if that is less text to compile again after an edit (`lower`): from the first edit on, seen by a joined image that no longer fits, as a clean build would pay for it.
- `Info` holds what is not a table: crates, files, cuts, macro scopes, C names, the lang items and the prelude of our core.
- Bodies: `G::plain_fn` turns a reference to a fn of another crate, or to one that a derive made, into an instance; `dep_body` checks a generic one for all threads. Constants with IR and scalars are treated the same (`ceval::need`).
- Damage: head and `Info` are always checked; the whole file (hash over parts of 1 MB, by all threads) if its time is not the one noted in it. A library of another version of the compiler or for another target is an error that says so.
- **The library** is ordinary crates below all others, whose images are made on first use (docs/design/shipping-std.md). `--no-core` goes without.
- What it costs when nothing of it is used: a program must not pay for what core contains. Whether there are destructors is asked of all crates together, and bounds of structs outside of bodies are only checked if a type that has some is applied.
- **Weak points:** a set is made one crate after the other (64 crates of 600 lines: 160 ms, once); to find what a crate changed below, `save` compares all tables below with their files.

**Validity.** The head holds version of the format, target, pointer width, cfgs, hash of the inputs. The name of a cached file contains the hash; written under another name and renamed, never changed afterwards. Symbol ids depend on the schedule: programs do not [M], but two images of one source differ
in bytes. Images that are shipped get symbols numbered by first use (`cratelab toks` does that).

## One image for all targets, or one per target?
One compiler contains all targets (SPEC 0). How much differs [M]:

| | macOS arm64 | Linux x86-64 | wasm32 | same in all three |
|---|---|---|---|---|
| core expanded, without `core::arch`: items | 16,504 | 16,302 | 16,205 | 16,086 |
| fns in them | 19,739 | 19,510 | 19,461 | 18,607 |
| `core::arch`: fns | 13,382 | 7,701 | 416 | 44 |
| alloc expanded, lines | 29,285 | not tried | 29,285 | (macOS and wasm: no line differs) |
| source of core+alloc+std, 1000 tokens, without `arch` | 1,190 | 1,200 | 1,088 | 1,076 |

| | A: one image, cfg open | B: one per target | C: B, equal tokens stored once |
|---|---|---|---|
| Can be prepared | tokens, symbols | everything | everything |
| Left to do when loading | expand, collect, names, imports, signatures | nothing | nothing |
| Time to load (24.5K fns) | 5.4-6.3 ms at `-j 8`, 10.5-10.7 at `-j 1`, without expansion | 0.2-0.45 ms | as B |
| Tokens | 16.2 MB of source (all three `arch`) | 9.0 MB expanded per target, 12.9 with `arch` | about 10 MB for all |
| All three images | - | about 55 MB [I] | about 35 MB [I] |

**B.** With cfg open, no item has a number yet, so neither names nor signatures nor the impl index can be prepared; A costs 13 to 50 times as much on every compile. "Per item, on demand" fails for the same reason: whether an impl exists must be known before the first selection.
And the *texts* are equal, but not what is prepared from them: numbers shift with every item that is missing, and layouts and constants of `usize` differ on wasm.
C is a matter of the file only: a section is a place in the file, and two heads may name the same place. It can come later without changing how anything is loaded.

This confirms the choice of the Zig study (docs/research/zig-targets.md) for another reason than size. Its 8 MB per image is too low: tokens alone are 9.0 MB, and expect 17-19 MB with tables [I]; expanded, core has 33,300 fns rather than 15,500 in the source, of which 13,400 are `core::arch`.
The latter cost 8 MB in the file [I] and nothing in time.

**Inside the executable or beside it?** Inside. With three images of 17 MB (54 and 60 MB executables) start-up is not slower: wall time of an empty program without image 4.1 and 4.2 ms on macOS, 1.06 and 1.03 on Linux [M]. The compiler maps the image from its own file, as it would another one: +0.2 ms on macOS
against +0.45 from a file beside it, no difference on Linux. The offset is known when the compiler is built. **Not compressed**: unpacking takes 14 ms per image (zstd, 1.25 GB/s) against 0.2-0.45. What is downloaded is compressed anyway: 17.4 MB become 3.2 (zstd -19); real tokens 9.0 MB become 0.6.
Reading the file instead of mapping it costs 2.3 ms on macOS and 6.7 on Linux, `MAP_POPULATE` 2.0. Mapping pays 0.7-1.0 ms later for first touches in the program with 1,308 fns, and still wins.

## Needed from the target description
Tokens and symbols are independent of the target up to cfg. Everything else in an image is not. Needed, all as data at run time, never `cfg!(target_..)` of the host:
1. the cfgs of a target (`rustc --print cfg` has 24-51), by name;
2. pointer width and alignment of scalars *before* signatures: lengths of arrays, layouts, folded constants;
3. a number for the target and one for the version of its layout rules, for the head of the image;
4. nothing of the backend. IR is made on demand and is not stored. If IR is stored one day, it depends on the target as far as layouts are folded into it.
No foreign object code is needed for the three targets: outside symbols are names and versions.

## Incremental compiling, later
Nothing here is in the way; the same means apply to the crate itself. (1) *Tokens of files that did not change*: `stat` costs 1 us against 17 for reading on macOS; needs tokens numbered per file, which the dense layout allows. (2) *Tables*: an image of the user's crate as it was, valid while no signature changed; needs a hash per item, of its header and of its body, over
tokens by text. (3) *Machine code per fn*, under a hash of its body and of the signatures and layouts it used, so bodies would record what they look up. (4) A process that stays saves the 0.2-0.45 ms and page faults.
What to keep: no absolute positions in what is stored, no order of symbol ids in results, instances with a key that means the same in the next run.

## Plan
Each step merges alone, with `tools/check.sh`, equal bytes for every `-j`, and at most 1% on r100, r1m, k100, m1 at `-j` 1 and 8. Times are PGO, from the prototype.

| | Step | Checks | Cost on single files |
|---|---|---|---|
| 1 | cfg, symbol table in levels (**on this branch**) | done: `run_cfg`, all tests, 818 rejections equal to main | +0.2 to 1.0% |
| 2 | Target's cfgs from the target description; cfg on list elements and parameters | `run_cfg` against `rustc --target` | 0 |
| 3 | Module 0 above the root; `pub` and `pub(crate)` apart; privacy of fields and items (**done**) | `spec_privacy*`, `run_privacy`, `reject_privacy` | 1.1 to 2.0% at `-j 1`, EXPERIMENTS 32 |
| 4 | Files: loader from the lab, chunks with separate places of source and tokens (**done**, but for loading core, alloc and std, which use syntax we do not lex yet) | `spec_files*`, `run_files`, `reject_files`, `tools/filefuzz.py` | 0 to 1% |
| 5, done | Image of one library, loading, bodies on demand, linking by lists; `--crate-type`, `--extern` | `split.sh`: every test as library and driver, same output | up to 0.06 ms at `-j 8` (k100 +0.9%; with step 1 +1.6%, to be won back) |
| 6, done | Macros, statics and closures of images; orphan rule; `extern crate`, `::name`; errors that name places in dependencies | `split.sh` without exceptions; `reject` for crates | 0 |
| 7, done | Sets of dependencies, cache, hash; images on top of std's | diamond of crates; stale and damaged files | 0 |
| 8, done for our core | Images inside the executable, one per target | same bytes from every host | 0 |

Steps 2 to 4 are independent of each other. 5 needs 3; 8 needs the backends.

## Limits and open questions
- 24.5K generated fns are not std. Its image needs most of the language first. What can be said now is its size and the cost of loading, which does not depend on what is in it.
- Pages of the image that the program writes are copied: `state` of constants, chains of names, the first page of each table. How many was not counted. Code that writes into `fns` or `tys` for each use would lose the advantage.
- A damaged library of which size, time, head and `Info` are intact is trusted.
