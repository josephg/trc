# What derust has to do

The language is Rust, all of it: rustc decides what is right, in the version that `tools/rustversion.py` prints. What it accepts we accept, with the same
behaviour, and what it rejects we reject. That holds for the borrow checker as well: what it cannot answer is an error, and a bug to be mended. Only
`-C borrowck=no` turns it off. Where Polonius accepts more than the stable rustc, so do we; `-C borrowck=nll` gives rustc's verdict.
**For now there is none.** The first one was deleted on 28 December 2026, and a new one is designed. Until then any `-C borrowck` but `no` is an error.
**Messages are part of it** (user, 2026-12-26): errors, warnings and lints have the words, codes, places, labels, notes, help and suggested changes of rustc,
laid out as rustc does, byte for byte. The `.stderr` files of tests/ui say what that is. Their texts may be taken over from rustc, with its notices.
A program without errors must not pay for it: what only a message needs is found out when there is something to tell, never kept or computed ahead.
Unstable features are errors without their gate, and are only built for a reason (std, compiling rustc).

The comments and design notes that say "SPEC 11.3" and the like mean the numbers in docs/old/mini-spec.md, the specification of the small language with which
derust began. It describes how things were first done and decides nothing.

## Targets

derust must produce programs for all of these. A program accepted for one target means what `rustc --target` of the same name means.

| Target | Output | Pointer width | Compiler runs there | State |
|---|---|---|---|---|
| `aarch64-apple-darwin` | signed Mach-O executable | 64 | yes | works |
| `x86_64-unknown-linux-gnu` | ELF executable | 64 | yes | works; needs glibc 2.17 or later (docs/design/targets.md) |
| `x86_64-unknown-freebsd` | ELF executable | 64 | yes | works; tested on FreeBSD 15.1, meant for 12.0 or later (docs/design/targets.md, "FreeBSD") |
| `wasm32` (WASI preview 1 first, for testing; also plain `wasm32-unknown-unknown`) | wasm module | **32** | not asked for | works, with a small libc of ours for WASI |

- **One compiler binary contains all targets** and writes working programs for each of them, chosen at run time (`--target`), as Zig does.
  It needs nothing else on the host: no linker, assembler, SDK, sysroot, target libc or separately installed library per target.
- Every host can compile for every target. The default target is the host. A clean build of a program has the same bytes on
  every host and for every `-j`: that finds bugs. A build that takes over parts of an earlier one only has to behave the same.
- `usize`/`isize`, pointers, references, layouts, `size_of`, constant evaluation and overflow checks follow the target's pointer width.
- `cfg(target_arch, target_os, target_pointer_width, target_family, ..)` follow the target, never the host.
- Speed limits hold per target: a target must not slow down compiling for the others.

## Options that change the code

Optimisations change how fast a program runs and nothing else: output, panics with their message and place, and the order of effects stay.
Each has a name and can be switched alone.

| Option | Meaning |
|---|---|
| `-O`, `-Oquick`, `-Omax`, `-C opt-level=N` | Three levels (`opt::Level`). 0: only what is on by default. `quick`, also as 1, 2, `s` and `z`: all that costs the compiler little; with `s` and `z` on wasm fewer bodies in place of calls. `max`, also as 3 and plain `-O`: also what costs it much time. So cargo's release builds are `max`; for quicker ones: `opt-level = 2` in the profile. The last one counts, as in rustc |
| `-C target-cpu=CPU`, `-C target-feature=+x,-y` | What the processor of the program surely has: all names of rustc (`--print target-cpus`, core/src/cpus.txt), `native` for this machine, and three of ours, `x86-64-v2+`, `-v3+` and `-v4+`: the levels with what real machines have besides. Without it, on x86-64: `x86-64-v3+`, where rustc has `x86-64`; why, and which processors have what: docs/design/targets.md. Sets `cfg(target_feature)`, and on x86-64 the code uses it: `popcnt`, `roundsd` from v2 on, `lzcnt`, `tzcnt`, `shlx`, `rorx` and AVX for floats with v3 (`features::isa`). The program does not check that it runs on such a machine. Code of the library that is made in advance is for any processor |
| `-C opt=+NAME,-NAME,..` | on top of that, from left to right; `all` stands for every name. Without it, bodies of the library are made with the whole set, whatever `-O` says, as rustc's are; with it, it counts for them too |
| `--std real` | says nothing new, for scripts that also call older compilers: programs stand on the core, alloc and std of Rust. Their text is in the compiler, unchanged but for core/src/lib/std.patch and without comments (docs/design/shipping-std.md). Compiled at the first use for each target into a cache, `DERUST_CACHE` or that of the user; `--make-std [TARGET..]` does it ahead, `--rust-src DIR` takes another place for the text, `--licenses` prints the notices. On arm64 macOS, x86-64 Linux and FreeBSD, wasm32-wasip1 and wasm32-unknown-unknown. On WASI below it is a small libc of ours, core/src/lib/wasi_libc.rs, tested against wasi-libc: files, folders, the environment, arguments, stdio, clocks, `sleep`, random numbers; no sockets, no threads (`spawn` returns an error). Without WASI all that needs a system does what rustc's does there: `println!` prints nothing, a panic is `unreachable` |
| `-C opt=+lib`, `-lib` | generic fns of the library, whose code is made with the program, get the whole set also without `-O`. By default; with `-O` all fns have it. What the image of the library has ready is as before. `all` does not mean it |
| `--no-precompiled` | code of the library that its image has ready is not used; the program must be the same, byte for byte (docs/design/precompiled.md). For tests |
| `-Z crowd-items=N`, `-Z crowd-impls=N` | from how many entries on lists of trait items with one name, and lists of the impls of a trait for one kind of type, are searched sorted (crowd.rs); 64, 0 for all, 4000000000 for none. Programs and errors are the same. For tests and timings; every other `-Z` is read over |
| `-Z layout-seed=N` | the same code in the same order, but with 0 to 63 bytes in front of each fn, others for each N (link.rs, `Gaps`): for timings, as the places of code alone change how fast a program is. Without it nothing changes. An error for wasm |
| `-C overflow-checks=on\|off` | `off`: `+`, `-`, `*` and unary `-` wrap, shifts take the amount modulo the width. Without it they are where the debug assertions are. The body of a constant, a static, a length and an inline `const` always has the checks; a const fn that it calls has those that are given. As with rustc the bodies of the library are without these checks whatever is given, and without debug assertions; only its fns with `#[rustc_inherit_overflow_checks]` (`x.add(y)`, `pow`, `abs`, `sum`, `count`, `enumerate`, ...) and what `intrinsics::overflow_checks()` decides follow the option. `/`, `%` and indices always panic. The value of a constant is always checked |
| `-C debug-assertions=on\|off` | `off`: `cfg(debug_assertions)` is not set, `debug_assert!`, `debug_assert_eq!` and `debug_assert_ne!` check the types of their operands and do not run them, and the checks for overflow go too, unless `-C overflow-checks=on` keeps them. As with rustc on by default, but off with `-O` and every `opt-level` other than 0. The checks of the library for what `unsafe` code promises (`ub_checks()`) follow it too, and those of raw pointers and `transmute` (docs/design/panics.md): null or misaligned `*p`, and an enum without such a variant, end the program with `abort` |
| `--test` | the program runs the `#[test]` fns and prints what rustc's does (docs/design/cargo-test.md): `#[ignore]`, `#[should_panic]`, `expected`, the usual arguments of libtest. Each test runs in a process of its own, one after the other; on wasm all in one, where `#[should_panic]` tests are ignored and the first that fails ends it. Unsupported: `#[bench]`, doc tests, JSON |
| `-C panic=unwind\|abort` | `unwind`: `catch_unwind` works, and what is due is dropped on the way up (docs/design/unwind.md). By itself so on arm64 macOS, x86-64 Linux and x86-64 FreeBSD, as in rustc; an error on wasm. `abort`: a panic ends the program with SIGABRT after its message, and nothing is dropped. A program that unwinds cannot use a library made with `abort` |

| Name | Without `-O` | What it does |
|---|---|---|
| `floats` | on | a float that lives across a jump or a call waits in a float register, or in the frame, and not in an integer register |
| `div` | off | `/` and `%` by a constant by a multiplication (arm64, x86-64; engines for wasm do it themselves) |
| `arrays` | on | an array literal of four or more constants (numbers, structs and tuples of them, `&'static str`) is data that is copied as a whole, not stored element by element; one that is only read, and whose address goes nowhere, is not copied at all |
| `inline` | off | the body of a small fn takes the place of a call. `inline=N`: up to `N` instructions (16); fns with `#[inline]`, closures, derived fns and those of other crates up to 100. Never fns with `#[inline(never)]` |
| `split` | off | a local struct, tuple, enum or array of up to 8 elements whose address goes nowhere is kept as one local per part, so in registers |
| `values` | off | what is known at a place takes the place of what is read, computed or tested there. `cse` and `jumps` need it |
| `cse` | off | what was computed, checked or loaded before and is still the same is not done again |
| `jumps` | off | a jump that leads to another jump, or to a test whose outcome is known on that way, goes on at once |
| `loops` | off | the test of a loop comes at its end; what is the same in every round of an innermost loop is loaded or computed before it; with `cse`, memory behind a parameter `&T` without cells is loaded once |
| `modes` | on | an element of an array is read and written by base and index in one instruction, a constant is written without a register, temporaries use free registers of arguments and saved ones before the frame |
| `drops` | off | the pass also changes and takes in bodies with something to drop; a drop that comes to one call or less is written out |
