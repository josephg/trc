# Compiled code of core, alloc and std in the image

Question of the user: with the real libraries, how can they be prepared so that programs that use them compile as fast as possible? How images work today: crates.md, "Images".
**[M]** measured, **[S]** read in a source, **[I]** inferred, **[K]** from knowledge, not checked, **guess** where it says so. Times are from the Mac (M1 Pro) while others used it, not PGO, medians of 9: good for factors, not for percents.

## Recommendation
*Steps 1 and 2 are built: see "As built".* Put machine code into the image, first. A prototype (branch `precompiled-proto`, about 200 lines) does it for our core on arm64 macOS, and it works because of one decision: **an instance of the image is an instance like any other.** The image has the
table of instances, their code, relocations and places of panics, and the hash table to find them. Numbers are final, as for all else in an image. The linker takes it for the output of one more thread, walks references as before, and copies what it reaches. What is precompiled is never asked for by itself, so nobody pays per fn of the library.

| `-j1` / `-j8`, ms | now | with code in the image |
|---|---|---|
| empty `main` | 0.78 / (2.20: disturbed) | 0.92 / 1.37 (reason and cure: 5) |
| `println!("hello")` | 3.22 / 3.76 | **1.06 / 1.13** |
| `Vec`, `iter().map().sum()`, `{:?}` | 3.71 / 4.14 | **2.02 / 2.11** |
| `String`, `format!`, `split`, derived `Debug` and `Clone`, `vec!` | 6.37 / 4.90 | **2.03 / 1.89** |

218 programs of tests/core, tests/run_tier1 and bench/runtime: **72% less time** in bodies (232 to 65 ms for all, 1.07 to 0.30 per program), 45,429 instances to 14,373 [M]. 192 of the 218 outputs have the same bytes as without it, the other 26 are not all explained: of two that were looked into, one has literals twice, one calls the wrong allocator (1). Only the programs of the table were run. `-j1` and `-j8` give the same bytes (four programs compared).

What gives most for least, in this order:

| | Step | Gains | Work |
|---|---|---|---|
| 1 | Code of all fns without parameters and what they reach | -72% in bodies on small programs [M] | small: the prototype, and the list under 1 |
| 2 | Objects as tables without pointers, sections packed, `Info` not unpacked | about 0.1 ms per program that step 1 costs otherwise, and up to 0.25 ms of what the real core costs [M] | small |
| 3 | A file of seeds: which instances of generic fns to add | up to 21% of the instances still left [M], 0.05 ms per program; less than noise after step 4 | a list, written in Rust |
| 4 | Checked IR of generic bodies in the image | up to 46% of the time still left [M] | medium: pointers become offsets |
| 5 | Code in the images of dependencies and of sets | all that a program compiles of its dependencies again each time | medium, needs 1 and 2 |
| 6 | Compile the image's code with all optimisations | none for compile time; faster debug programs | a flag now; pays once we inline |
| - | A cache of instances across compilations | at most what 3 gives | not worth it |

## As built
Steps 1, 2 and 4 and the flags of section 2 are done, for all targets. Step 3 is tried, see below. What follows below is the plan with its measurements; this is what is there. Code: `core/src/pre.rs`, `link::order`, `image.rs`.

- **One rule: a program has the same bytes with the code of the image and without.** `--no-precompiled` uses the same image, with the same numbers, but compiles every instance again. `tools/precompiled.py` compiles files both ways, with one thread and with eight, and compares; check.sh runs it.
- **Instances and objects of the image have final numbers**; a program begins behind them. The code of the image is that of one more generator (`Gen::old`, worker 0), whose lists lie in the file. Objects are a table (`pre::Head`) and get an `Obj` when somebody looks at them.
- **Found again**: literals, vtables, objects for code, paths and places by what they are; what reading a body makes (objects of constants, closures) by body and count, `Reading`. All in one table, `Old::keys`. A constant with a value keeps its object, so a static is there once.
- **What a program cannot use** has a bit in `Instance::depth`, and the program has a mask of what does not fit (`G::unfit`): `CHECKS`, instances that depend on `-C overflow-checks` and `-C debug-assertions`; `GALLOC`, the four fns behind `Global`, if there is a `#[global_allocator]` anywhere; `FAILED`, what could not be compiled; `ALL`, for `--no-precompiled`, `--no-panic-messages`, and a program that defines what the library only declares. Such an
  instance is compiled as one of the program when something asks for it (`G::again`). If only code of the image refers to it, `link::order` finds that out, main.rs compiles what is missing, and the walk begins again.
- **One image for both `-C panic=`**: core is made as for unwinding where the target can (`Target::unwinds`), with `cfg(panic = "unwind")`. Its code is that of both modes (`Fx::unw`); what differs are the frames, rows and their references, which are three more lists in the image (`Raw::unw`), and the five instances that the linker needs (`G::uws`), numbers in its head. Only with `-C panic=unwind` `link::order` and the linker look at these.
- **Bodies of the library** always have the optimisations of `-O`, as rustc's; so `-O` needs nothing of its own. For what is in the image that includes the inliner (inline.md), for programs without `-O` too; and generic fns with types of the program get the same with the real std (`G::in_lib`, `Inl::gains`), and with ours if `-C opt=+lib` says so. With `-C opt=` that names something else the code of the image is not used.
- **IR of generic bodies**, of closures and of constants with parameters is in the image as `Ir::pack` writes it: the lists of `Kept` one behind the other, `Ir::unpack` points into them, which costs nothing per list element. Tables give the place for each number (`Old::irs`), and `G::old_ir` is asked before tokens are read. A body with `DEPENDS` is read from tokens if the program has other checks, and so is what a constant calls. Second bodies, for arguments without a size (`Fx::wide`, `WIDEIR`), are kept as well: a program that joins strings read 0.4 ms of them (`map100` with the real std 6.47 -> 5.96 ms); they are 0.4 of the 95 MB of the real library. A new field of `Ir` has to go into both fns; the compiler points at each. The IR is 3.7 MB for our core.
- **Generic bodies with their small callees in them** (`flat.rs`) lie before the body itself, `Packed::flat` says how far; `G::old_flat` finds them. They add about 5% to the image and are read only for instances that go through the pass.
- **Places** that this IR names, for panics, are in the image with line and column (`Old::spots`): counting lines in the source of the library took up to 80 us for an instance, more than compiling it.
- **Another core** (`--crate-type lib --crate-name core --no-core`) gets code as well. `PRE=1` in the environment lists the instances that could not be made, with the reason.
- **Packing**: in an image that is made for all programs text, tokens and marks of all crates lie side by side, without the gaps that pieces for several threads leave (`load::Room`, `lone`); what is left of gaps below 256 KB is in the file as zeros. Twelve crates with std have 45 sections so, and had 138 when each crate had a piece of 2 MB of its own; side words that are all zero are left out. `Info` is still unpacked, 0.06 ms for the real core and 0.02 for ours (measured before): a table would be more code than it wins.

Two faults that comparing found, which had nothing to do with images: a body of the library was compiled otherwise if the program had a constant with the name of one of its parameters, or allowed `overflowing_literals`. What a body of the library becomes must depend on nothing in the program but the options.

**For an inliner**: `Body::lib` belongs to the body. The body of a library fn has no checks for overflow (`NOCHK`) and other optimisations (`OPT`) than one of the program, and must stay so when it is put into another; and a body with `DEPENDS`, put into an instance of the image, makes that one depend on the program's options too (`note_inst`).

Whole process, medians of 31 to 201 runs, ms, M1 Pro while others used it, not PGO; "before" is main at 50cb6398 [M]:

| | before `-j1` / `-j8` | now |
|---|---|---|
| empty `main` | 5.11 / 5.21 | 5.18 / 5.19 |
| `println!("hello")` | 8.08 / 7.97 | **5.62 / 5.64** |
| `Vec`, `iter().map().sum()`, `{:?}` | 8.92 / 9.27 | **6.71 / 7.04** |
| `String`, `format!`, `split`, derived `Debug`, `vec!` | 11.74 / 9.31 | **6.75 / 6.83** |
| r100 | 56.7 / 22.0 | 57.3 / 22.3 |

Some 4.5 ms of these are the start and end of a process. The empty program with an image of the real core (36 MB, 17,941 instances) takes 0.04 ms longer than with ours, 0.24 before packing (time within the compiler). First use of a target: 0.07 s instead of 0.04. Of the real core 188 instances cannot be made: 184 derived methods, whose trait is taken for another, and 4 where evaluating a constant takes too long.

Steps 1 and 2 against step 4, sums of the medians of 7 runs of the 225 programs of tests/core and tests/run_tier1, `-j1`, ms, time within the compiler [M]:

| | bodies | total |
|---|---|---|
| code only | 180 to 189 | 590 to 622 |
| and IR of generic bodies | 157 | 584 |
| and places | **126 to 131** | **522 to 533** |

**Seeds** (step 3, branch `library-seeds`): fns that use slices, `Vec`, `Option`, `Cell`, `RefCell`, `Box`, `Rc` and `String` with ten types, which gives 3,800 more instances and 0.9 MB. With them the program with the `Vec` takes 5.54 ms instead of 5.76, that with strings the same, and over the 225 programs the difference is less than that between two runs. With IR in the image an instance takes some 2 us, and one from the image has to be brought into memory and copied too. Not in, unless Linux says otherwise.

**On Linux** (leaf, PGO builds, median in ms at `-j1` / `-j8`; without code in the image, with it, and with IR of generic bodies too):

| Program | 3cf4a5f5, without | 184a08fc, code | a273ee9a, code and IR |
|---|---|---|---|
| empty | 0.65 / 0.88 | 0.67 / 0.91 | 0.68 / 0.92 |
| `println!("hello")` | 2.62 / 3.13 | 0.83 / 1.07 | 0.84 / 1.08 |
| Vec | 3.32 / 3.96 | 1.63 / 2.04 | 1.38 / 1.70 |
| String | 5.72 / 3.98 | 1.70 / 2.12 | 1.49 / 1.81 |
| r100 | 41.73 / 10.62 | 42.74 / 10.80 | 42.74 / 10.76 |
| r100cd | 58.26 / 14.59 | 59.54 / 14.76 | 59.58 / 14.82 |
| r100f | 83.84 / 26.60 | 80.02 / 24.16 | 80.40 / 25.13 |
| n100 | 118.41 / 33.79 | 111.22 / 31.83 | 110.03 / 32.07 |
| k100 | 31.63 / 7.80 | 32.02 / 7.93 | 31.93 / 7.84 |
| r1m | 465.87 / 94.83 | 471.45 / 94.79 | 475.89 / 95.03 |
| m1 | 325.78 / 60.28 | 325.75 / 59.85 | 326.79 / 59.82 |

What r100 pays at `-j1` is the linker's: the output of one worker used to be built around its code, and one instance of the image was enough to lose that. Since cac2a9b6 (`Around` in link.rs) the ordinary fns stay and only the instances behind them are copied.
x86-64 and wasm: tools/check.sh compares the bytes both ways and runs the programs.

## 1. Machine code in the image
**Where the time goes now.** For the same 218 programs: reading and checking bodies without parameters 37%, generic ones 29%, code for the former 12%, for the latter 22% [M]. So two thirds are reading and checking; keeping only IR would save less than keeping code and is as much work.

**Which.** All fns without parameters, and every instance they refer to, as the image needs these anyway to be complete. For our core: 8,135 instances, 688 KB of code, 123 KB relocations, 96 KB places of panics, 213 KB objects (1,237), 172 KB hash table. For the real core without `core::arch` (tools/realcore.py): **17,987 instances, 1.42 MB of code**, 0.25 MB relocations, 0.19 MB
places, 0.14 MB objects, 0.5 MB hash table [M]; 188 did not compile in the prototype, mostly derived fns, and 445 with what refers to them were left out. For alloc and std: another 1 to 3 MB of code (guess; rustc's own have 178 KB, 37 KB and 424 KB of text in core, alloc and std [M], but optimised and without inline and generic fns).

**Which instances of generic ones.** What programs still compile falls into three parts [M]: 2,534 instances are of their own fns; 8,799 of library fns with a type of the program (closures above all) or one that the image does not know; 3,040 of library fns with types that it knows. Only the last can be prepared, and it has a long tail: 1,536 different ones, the most frequent in 27 of 218 programs. They are `i32`, `i64`, `u32`, `usize`,
`u8`, `&str` in `Cell`, `Option`, slices and their iterators. So: a file `seeds.rs` next to the library, compiled with it, with fns such as `fn a(v: &mut Vec<i32>) { v.push(1); .. }` for `Vec`, `String`, `Option`, `slice::Iter`, `HashMap<String, _>` over some six types. No new format, and what it makes is chosen by the ordinary rules. Fill it from the same count over real programs, not by hand.

**The rule for the output: the same bytes as without precompiled code.** It holds, since the linker orders by references and not by origin, and it is the best test there is: compile everything both ways and compare. What the prototype showed must be done for it:
- *Literals, vtables, objects for code* of the image must be found again by the program (`strs`, `vtabs`, `fnobjs`, `paths`), else the program has them twice. This was the difference in one output that was looked into; the others are to be checked.
- *Constants* keep their value and object in the image instead of being made again (`close` in image.rs). For statics it is required: there must be one.
- *`#[global_allocator]`* **is wrong in the prototype**: precompiled code calls the default one. The four fns that `Global` calls must be a target of their own in relocations, which the linker resolves, as rustc does with its shim `__rust_alloc`. The same holds for whatever a program may replace: the panic handler in `no_std`, the hook if it is static.
- *What does not compile* is left out together with all that refers to it, and compiled from tokens when needed, as now. With the real libraries this will matter for a while.
- *Closures and opaque types* must keep their numbers. Now a generic body that is read again makes new closures, so instances over the old ones are not found. Goes away with IR in the image (3).

**Relocations** are those of the code generator: place, kind, number of the target. They are read only for fns that are taken. Addresses inside a fn are relative, jumps over fns are patched as for other code. On x86-64 and wasm the same holds [I]; wasm needs the signatures (`sig_at`) in the image as well. Not tried.

**Size of programs**: unchanged, only what is reached is copied. One thing is lost: a program compiled by one thread is now built around its code without a copy (`inplace` in macho.rs); with code from the image it is copied, 0.05 ms for these programs.

**Per target**: code belongs to one processor; the image is per target already. A CPU feature (`-C target-cpu`) counts as another variant and falls back to tokens.

## 2. Flags
What rustc does was tried with a library and a program compiled with different flags (1.100.1) and read in library/ [M, S]. **It is not quite as assumed:**
- std is compiled in release mode with one codegen unit, so without overflow checks and debug assertions (`library/Cargo.toml`, `profile.dist`).
- *Generic and `#[inline]` fns follow the flags of the library too*, not those of the user, although their code is made in the user's crate: `a + b` in a generic fn of a library compiled with `-O` wraps in a debug program, and `cfg!(debug_assertions)` is false there. The check is part of MIR, which the library made. With the library in debug mode and the program with `-O`, only the fn that is neither generic nor inline panicked.
- Exceptions follow the user: fns with `#[rustc_inherit_overflow_checks]` (60 in 17 files of core: operators as values, `pow`, `abs`, `sum`, `count`, `enumerate`, steps of ranges), and the intrinsics `overflow_checks()` (8 uses) and `ub_checks()` (76 `assert_unsafe_precondition!`), but only where the code is made in the user's crate. So `get_unchecked(5)` aborts in a debug program.
- In the images of the real std `ub_checks()` is a question that the bodies keep (`op::SIZEOF` with `intr::UB`). The library's own code is made without the checks, as rustc's std is. An instance that is generic or `#[inline]` and asks, or calls such a one that asks (`pre::LAX`), is there a second time with the checks (`STRICT`), found by the key `TWIN`: `G::instance` gives that one to code of the program, if the program has the checks, and to other second ones. `G::whose` says what an instance is made for, also if it is made again here. What is remembered of instances (`icache`, `dtarget`, `Inl::seen`) is remembered for each of the two; vtables and pointers in constants of a program have the one with checks (`G::for_data`). `const_eval_select` is a call of the fn for run time, marked `CHOICE`; the next entry of `gcalls` is the one for constants.

**So one variant is enough**, if the marked fns are kept apart: an instance of one of them has the flag as part of its key. Precompiled code refers to the one without checks, as in rustc; references from the program's own code, and from generic code made for it, ask for the one that its flags say. Both can be in the image, since the checked ones are few. A mark per fn decides it, so nobody else pays.
We differ from rustc today: all of core follows the program's `-C overflow-checks`. To do: bodies of the library read with checks off, but for the marked ones; `cfg!(debug_assertions)` and `overflow_checks` of the library's own crate, which `image::away` gives already for `cfg`.

Then precompiled code can be made with all optimisations. Now that is only `div`, as `floats` and `arrays` are on anyway, so debug programs gain almost nothing yet. It matters when there is an inliner: core is many small fns, which is why formatting takes 4.4 times as long as with rustc `-O0` (EXPERIMENTS 41). Inlining into the *program* needs IR of small library fns in the image, which is step 4.
`--no-panic-messages` would be a second variant; better ignore the places of panics when linking. The records are apart from the code, so that works.

## 3. Generic bodies: tokens or IR
In these programs a generic body is used by **1.15 instances** [M]. So in one compilation the IR that is kept saves almost nothing, and what counts is the first reading. With code in the image, reading and checking generic bodies is 46% of what is left in bodies (30 of 65 ms), making their code 53% [M]. IR in the image removes most of the first part.
- *Form*: that of `ir::Kept`, as it is: 16 bytes per instruction, all lists in one arena. Pointers become offsets into it, and `gbodies` a table of offsets. Something between tokens and IR would need a second reader and save less.
- *Allowed since step 1*: IR names objects of constants, types, closures and fns by number, and with code in the image these are final. Bodies with layouts folded into them are fine too, as images are per target.
- *Size*: about 15 instructions per fn [M], so some 0.5 KB per body with its locals (guess), 2 to 5 MB for the real three (guess). Read only when used.
- *Not covered*: second bodies for types without a size (`Fx::wide`) are made from tokens when needed, as now.
- Tokens must stay in the image for these, for macros and for sets of dependencies.

## 4. Sharing between crates, and a cache
- **Between the crates of a program** instances are shared already: all is one table, and only the last compilation makes code.
- **Dependencies** are the same case as core: every program compiles what it reaches of them again. Where it stands on one image, that can hold code as core's does. A *set* (`stand` in main.rs) is made from text and gets new numbers, so code cannot be taken over from the single images: the set must compile it itself, once. So: `rlib`s hold no code by default, the image that a program stands on gets it. Whether at once or when it is used for the second time should be measured with cargo; a crate that is still being changed should not pay for it.
- **A cache of instances across compilations of the same program**: numbers of the program's types change with every edit, so only instances with types of the image can be kept. These are the 3,040 above, 21% of what is left. It would need a file that is written to, locks, and removal of old entries, for 0.05 ms. Not worth it; seeds do the same.
- Machine code of the program's *own* fns, under a hash (crates.md, "Incremental compiling"), is another question and independent of this.

## 5. What a program pays for what it does not use
Empty `main`, `-j1`, with the image of our core and with one of the real core (alone, without `core::arch`) [M]:

| | our core | real core |
|---|---|---|
| Image | 12.4 MB | 36 MB: tokens 12.7, their side words 12.7, text 6.5, all tables 4 |
| Fns, types | 9,804, 3,415 | 16,727, 6,504 |
| Sections, of these mapped | 40, 19 | 102, 56 |
| Page faults of the process | 608 | 691 |
| Loading: map the file / unpack `Info` / regions for the lexer / other regions / files | 40 / 22 / 93 / 72 / 6 us | 67 / 60 / 198 / 126 / 22 us |

So the real core costs 0.24 ms more although nothing of it is used, and **none of that is work on its fns, names or impls**: it is the number of mappings and a list of files. With alloc and std as two more images it would be three times that (guess).
1. **One mapping per table.** The pieces come from gaps that threads leave, and from files. An image that is made for many programs should be written without gaps: text, tokens and marks one after the other.
2. **Side words of tokens that are not expansions are all zero** (2.5 MB of core's 12.7) [M]: leave them out.
3. **`Info` as tables** that are searched and not unpacked: 330 paths and as many cuts. Only an error or the place of a panic needs them.
4. **Objects**: the prototype makes all 1,237 when loading, 85 to 140 us. That is the whole cost of code in the image for an empty program. `Obj` must become an entry of a table with offsets into one array of bytes, for the program's own too; then nothing is done.
5. **Core, alloc and std as one file in three parts.** Every table only grows, so what alloc adds to a table lies directly behind what core has. If the file has them in this order, a program with std maps each table once, and a `no_std` one maps the shorter beginning. The few words that alloc and std change below (`patches`) are a list per part. The parts must stay apart: a `no_std` program must not see std's impls.
6. **Arrays by number of instances** in the linker (`ipos`, `seen`, the map of `fnobjs`): 40,000 entries are cleared per program. Start them behind the image's, and keep a small set for those of the image that are reached.
7. **Order by use** saves only page faults. Code, relocations and tokens of what `println!` reaches first, `core::arch` last. An estimate with 0.1 to 0.5 us per page [I]: hello world touches 10% more pages than an empty program, so at most 0.05 ms. Last, if at all.

What does not grow: names are found by hash, of all crates of an image at once. Method names: a list per name of the traits that have it (`tsym`), looked at only for names that the program uses; std's common names (`get`, `next`, `write`) get longer lists. Lists of impls are per trait and head of the type. `core::arch` adds 13,400 fns on arm64, some 8 MB in the file, no time but as in 7 (crates.md).
**To watch**: loops over all fns, types or modules of the image, found twice in one month (`connect` in attr.rs, on branch `lean`). A test that counts instructions of an empty program with our core and with one twice as large would find the next one.

## 6. Built when
| | For | Against |
|---|---|---|
| Inside the compiler, all targets | nothing to make | 42 MB with code for core alone, 60 to 90 MB per target with all three (guess), five targets: 300 MB and more |
| At the first use of a target, in a file | compiler stays small; only what is used | once 0.23 s for core with code [M], about 0.5 s for all three (guess); a place that can be written to |
| By a command | for packages, containers, CI | nobody types it |

**Take the second, with the third as `--print core-image`, which exists**, and `tools/embed.sh` for those who want one file: then with the host's target only. The compiler holds the text of the library, 13.5 MB for the three with comments [M], a fraction of that compressed. A packager runs the command at installation, so users never wait.
- One thread must make code and tables, as now, so that the file is the same everywhere and libraries fit. 18,000 instances take 0.13 s of one thread on top of 0.1 s [M]. If this is ever too long, threads can compile in any order if the numbers are given out afterwards by the walk that `link::order` does.
- The key of the file is the hash of the compiler, with the text of the library in it. A crate that builds with another library (`-Zbuild-std`) is an ordinary dependency.

## What others do [K]
- **rustc**: `rlib` has machine code of fns that are neither generic nor inline, and `rmeta` types, signatures and MIR of the others, found through tables of offsets and decoded when asked for. Generic and inline fns are compiled in each crate that uses them. `-Zshare-generics`, on without optimisation, takes instances that a crate below already has, so also those that std happens to contain. Nobody chose them: our seeds are the same idea on purpose. libcore's `rmeta` is 68 MB, those of alloc and std 9 and 8 [M].
- **Go**: since 1.20 no compiled standard library is shipped; it is compiled at first use into the build cache, under a hash of inputs and flags. Export data has the bodies of generic and of small inlinable fns as IR. Instances that several packages make are merged by name in the linker.
- **Zig**: std is source, only what is referenced is analysed, again in each compilation. What is cached is the IR per file before types, and compiler-rt and libc as finished libraries, made at first use per target and flags.

Recommended here is thus: Go's time of building, rustc's split between code and IR, but without translating numbers: everything is used where it lies in the file.

## For tonight, on Linux
1. Done, see "On Linux" above.
2. Done: faults are half the time of hello on Linux, spread over all tables; about half of them copy a page of the image that is then written. Linux also gives a huge page to the first byte of each large table, so these are off until 2 MB of source are read (`util::huge_pages`).
3. The real core: empty program before and after packing.
4. `library-seeds` against `library-ir`: seeds in or out.
5. The effect of `-O` for the image on `print` and `format` in bench/runtime.

## Threads that sleep
After the parallel phase, linking and writing read what other cores made. On an AMD desktop with 8 cores these sleep by then, and each line from their caches wakes one: n100l with the real std at `-j8` writes in 9.5 ms, at `-j4` in 3.7. Helpers that wait 1 ms awake before they sleep make the whole 9 % faster (78.8 to 71.4 ms) for 12 % more processor time, 3 ms 12 % for 30 % [M]. With our core or at `-j4` nothing changes, and under a build with many compilers it would only cost: not built. Writing with all threads wins nothing.

## Smaller tables: tried, not kept
macOS makes and takes down each 32 MB of address space with a page in it for about 20 us, and some 45 tables have 64 MB and more each: about 0.4 ms of the 9 that hello takes. Linux needs 1 to 2 us for it. Tables with room for 2^19 entries win that time on the Mac. But where a table lies must be fixed before the images are put in place, which is while the source is read, and nothing that is known then limits how many types and instances there will be: four lines make 3.4 million types. So the compiler started itself anew (`exec`) with large tables when one got full. Dropped: programs with a restart must neither print nor write before it, while one thread is in `exec` others seem to get no new threads on Linux ("cannot start a thread" in 2 of 150 runs), and what reads behind a table crashes only then. The work is worth more than the time as a test: it found such reads, which a build with debug assertions now finds in all tables (`VArr::spot`).

## The real std, for programs that use little of it

x86-64 (simbox), `-j1`, not a PGO build, medians in ms; own library / real std:

| | before | now | user instructions, before | now |
|---|---|---|---|---|
| k100 | 47.5 / 55.4 (+17 %) | 46.9 / 50.7 (+8 %) | +12.1 % | +3.6 % |
| r100 | 64.1 / 73.2 (+14 %) | 63.7 / 67.3 (+6 %) | +10.6 % | +2.6 % |
| `println!("hello")` | 1.26 / 2.93 | 1.26 / 2.66 | 5.7 M for 1.0 M | same |

It was a factor and a constant. The factor: alloc and std have types that need drop and packed structs, so every program was compiled as if it had some. Now names tell, see `names_that_drop`; as std has many of them that are common words, one counts only together with a module that has it. A method that gives such a value begins the compile again.
The constant, some 1.4 ms at first and 1 ms since hello world takes 2.8 M instructions in place of 4.4 (0.9 M with our library; Linux, `-j1`) [M], is left: about twice the page faults (1,250 for 610), over the tables of twelve crates, and the 1,800 instances that `println!` links. `hot.txt` puts what every program reaches side by side, which took a fifth of the link.
What finds a value that needs drop while `mayd` is off: a build that fails at each place of such a type, on all of tests/ui with `--std real`. It found that `"abc".to_owned()` leaked.

## The real std, for programs that use much of it

x86-64 (simbox), `-j1`, PGO build 097ae250, without the borrow checker, 24 Dec 2026 [M]:

| | ours | real, `-C opt=-lib` | real |
|---|---|---|---|
| n100, ms | 162 | 201 | 269 |
| n100, M instructions | 849 | 1012 | 1397 |
| n100l, ms | 168 | 215 | 304 |
| n100l, M instructions | 900 | 1103 | 1591 |
| fns in the program, n100 / n100l | 30,000 / 35,000 | 44,000 / 51,000 | 26,000 / 23,000 |

- **Over two thirds is the optimiser on bodies of the library** that a program makes the code of: about 405 M instructions on n100, less some 25 M that code generation saves. With our own library that is off by default (`-C opt=+lib` costs
  it 249 M). It is worth it: without it bench/runtime takes 1.45 times as long as with our library, with it 0.86 (geometric means, no `-O`, one layout).
- **Fewer bodies do not do.** Only those with a loop: n100 -22 % instructions, but programs take 1.59 times as long, `grid` 3.2 times: `index`, `deref` and `len` of a `Vec` have no loop and are called in one.
- **No line stands out**; it is their number: 20,667 bodies on n100, 13 instructions in and 12 out on average, about 20,000 machine instructions each. Half of them are 61 fns with over 100 types each.
- **They are the same again and again.** 73 % (of the number and of the time) come out with the length of an earlier one of the same fn. Compared as machine code, with calls by what they reach, 8,000 of the 25,500 fns of n100 are copies
  of another one, 20,400 of 43,800 without the optimiser; n100l 7,400 of 22,500 and 27,800 of 50,100. These are upper bounds for what follows.
- **Ready in the image** could be at most 2,080 of 17,000 (n100): the others name a type or a closure of the program.
- The rest, 163 M on n100, is 1.47 times the instances: `subst`, code generation, constants with a `Layout`, places of panics.

### Tried, not kept: one instance for all types that a body sees only by their layout
Branch `shared` (8e323a4e), only for `-j1`. The key of an instance is its generic body and all that this body asks of its types: layouts and scalars in them, places of fields, tests of variants, values of constants, whether something is dropped, what is known behind a
reference, and for each call the shared instance that it reaches. So closures and calls through traits are covered, and a key is known before the optimiser runs. The programs did the same, six of bench/runtime took as long as before.
M1 Pro, `-j1`, not PGO, M instructions [M]; "free": the same, less what finding the keys costs (measured by finding them and not sharing):

| | without | with | free |
|---|---|---|---|
| n100 | 1844 | 1985, +7.6 % | -4.0 % |
| n100l | 2069 | 2243, +8.4 % | -3.5 % |
| r100 | 704 | 658, first run disturbed | -0.4 % |
| code, n100 / n100l / r100 | | | -6.1 % / -3.0 % / -2.6 % |

- Of 30,900 instances of n100 that are asked for, 7,700 were like another one (n100l 10,700 of 35,600). They are the shortest: a third of the fns are copies, but only 6 % of the bytes.
- Finding a key costs some 6,900 machine instructions here. Even at no cost at all it would not be worth a rule that every change of the optimiser has to keep.
- No single criterion keeps the others apart: without telling apart what is dropped, 1,500 fewer remain on n100, without constants 1,800 fewer on n100l; without all but the layouts (wrong code) n100 gains 3.8 % and n100l 7.8 %.
- That 73 % of the bodies come out as long as an earlier one of the same fn, as said above, does not mean that they are the same.

## Left open
- With several threads, may a program's thread need an instance of the image that was left out and be waiting for it? No new case, as it is compiled like all others [I].
- Whether checked variants of the 60 marked fns are worth a place in the image, or are compiled on demand.
- A debugger wants line tables for library code; there are none now.
