# How Zig compiles for every target from one binary, and what derust should copy

2026-12-22. Follows zig-incremental.md. Requirement: SPEC 0, one compiler binary, nothing else installed.

Labels: **[M]** measured here; **[S]** read in source; **[I]** inference. Zig source: 475c4cee (0.18.0-dev.1936), and `reference/zig` at 93ba569 (two days newer) for `src/`;
line numbers are of the latter. Rust library source: 1.100.1. Scripts: `experiments/zig_targets/`.

## 0. Conclusions

1. **Zig's trick is data, not machinery.** A target is a plain value chosen at run time, every backend and linker is always compiled in, and what other toolchains take from a sysroot is
   shipped as source or symbol lists and built on demand [S].
2. **Shared up to typed IR, separate below it.** Backends share almost no instruction selection code. The common part is one switch per function [S]. Copy that; do not look for a common machine layer.
3. **We need less than Zig.** Zig makes stub `.so` files because it must feed general linkers and C code. We write the executable ourselves, so a **table of (symbol, library, version)** does.
   A hand-made ELF with no stub, no `crt1.o` and no linker runs against glibc 2.39 [M, `mkelf.py`]. Mach-O already works this way in `core/src/macho.rs`, with no table.
4. **Recommended per target:** macOS: libSystem, dynamic. Linux gnu: glibc, dynamic, by the table. Wasm: no foreign libc; import WASI directly and supply the ~68 C functions that std
   wants ourselves. Nobody needs to install anything for any of these.
5. **Zig's own-backend support is much narrower than its target list.** Only x86-64 ELF (and SPIR-V) is trusted by default; everything else goes through LLVM [S]. With its own arm64 backend, our test program did
   not finish compiling in 100 s for macOS or Linux, and the small arm64 macOS program it did compile was refused by dyld [M]. So Zig proves the distribution model, not three good fast backends.
6. **Wasm needs block structure from the IR.** Zig gets it for nothing because its typed IR is a tree of blocks and loops [S]. Ours has flat labels: that is the one IR decision wasm forces (section 2).

## 1. The target is a value

- `std.Target` = cpu (arch, model, feature bit set), os (tag, version range), abi, object format, dynamic linker path. `Target.Query` is the same with optional fields; `resolveTargetQuery`
  (`lib/std/zig/system.zig:422`) fills them in. **Only an absent field consults the host**: an explicit arch, os or abi takes defaults instead [S].
- Properties are functions with a `switch` on that value: `ptrBitWidth`, `stackAlignment`, `cTypeBitSize`, `cCharSignedness`, `requiresLibC` (`std/Target.zig`), plus compiler policy in `src/target.zig` [S].
- Programs see it through a generated module `builtin` (`src/Builtin.zig`): constants for target, link mode, libc. `if (builtin.target.os.tag == ..)` is decided during semantic analysis, and the
  branch not taken is not analysed. This replaces `cfg` [S].
- The compiler takes widths from the value (`zcu.getTarget()`), never from its own `usize`. CI checks that stage 3 and stage 4 are byte-identical, and compiles on ten or more hosts [S].

**For us.** One `Target` struct in `G`, resolved in `main`, with small derived fields (pointer size, max scalar alignment, object format). No `cfg!(target_..)` of the host in anything that affects output. `cfg` in
Rust source is evaluated from the same struct. Test: same output hash on macOS and Linux for each target.

## 2. Pipeline

| Stage | Depends on target? | Code |
|---|---|---|
| parse, ZIR (untyped IR per file) | no: cache key is path, compiler version, compiler's own backend | `Zcu/PerThread.zig:469-505` |
| Sema to AIR (typed IR per function) | yes: widths, layouts, comptime branches | `Sema.zig` |
| legalise AIR | yes: backend gives a set of rewrites it wants | `Air/Legalize.zig`, `codegen.legalizeFeatures` |
| liveness | same code; the arm64 and LoongArch backends do their own | `codegen.wantsLiveness` |
| AIR to MIR | backend | `codegen.generateFunction` |
| MIR to bytes and relocations | backend, called by the linker | `codegen.emitFunction`, `<arch>/Emit.zig` |
| link | object format | `link.File` over Elf, Elf2, MachO, MachO2, Wasm, Coff |

[S]

**Consequences of target-free ZIR.** One cache for all targets: the standard library is parsed once. The price is that every branch for every OS is parsed, though not analysed. Zig can do this because
there is no `cfg` before name lookup. **Rust cannot fully**: `cfg` removes items, imports and macro input before names are resolved. Tokens are target-free in Rust, items are not [I].

**Dispatch.** `importBackend(comptime backend)` plus `switch (backend) { inline .. => }`: one run-time switch per function, then static code. `AnyMir` is an untagged union of each backend's MIR [S]. In Rust: a `Backend`
trait, the worker loop generic over it, one `match` on the target at the start. No virtual calls in the emit path, and a target not used costs only file size [I].

**Legalise** exists so that a new backend may be small: scalarise vectors, expand checked arithmetic into compare and call, soft floats, packed fields. Wasm asks for nearly all of it, x86-64 for much, arm64 for three
[S]. It is an extra pass over the IR. We should not add one: our IR is already close to the machine, and the few differences (checked `i64` multiply on wasm, 128-bit integers later) are better handled inside each
backend, or by lowering differently when the IR is made [I].

**Size of the backends**, lines [S]: x86-64 194k (one file, mostly instruction patterns), arm64 about 40k, wasm 11k (CodeGen 8.1k, Emit 1.1k, Mir 1.0k). Shared helpers: `register_manager.zig`, 759.

**Wasm control flow.** AIR has `block`, `loop`, `br`, `repeat`, `cond_br`, `switch_br`, all nested. `airBlock` opens a wasm `block` and stores its depth; `airBr` emits `br (current depth - stored depth)`;
`airLoop`/`airRepeat` do the same with `loop`; dense switches use `br_table` (`codegen/wasm/CodeGen.zig:5276-5656`, `:5920`). No relooper or CFG analysis [S].

**For us.** `ir.rs` has `LABEL JMP BRT BRF` with flat labels. The program is structured when `fx.rs` creates a label, so record it there: for each forward label the instruction where its scope opens, in a side
list, and mark loop heads. No instructions, so nothing for the native backends to skip [I]. Two forward scopes that cross can always be nested by opening the one that ends later earlier, as long as neither
crosses a loop head. Drop elaboration inserts instructions and labels of its own (`drops.rs`), so it has to keep the list valid. Wasm values live in typed locals, so register allocation is not needed there:
scalars whose address is not taken become wasm locals, the rest goes to a shadow stack in memory, as Zig does [S for Zig, I for us].

**Status of Zig's backends.** `selfHostedBackendIsAsRobustAsLlvm` (`src/target.zig`) is true only for 64-bit x86-64 ELF outside the BSDs and illumos, and for SPIR-V. Release builds always use LLVM (`Compilation/Config.zig:403`).
Skip marks in `test/behavior`: arm64 346, wasm 24, x86-64 12 (lines naming the backend, not tests) [S].

## 3. Linkers

| Format | Written by Zig itself | State | Does it run? [M] |
|---|---|---|---|
| ELF | `Elf` (old), `Elf2` (new, incremental) | default for own x86-64 backend; LLD still used with LLVM | yes, both, on `leaf` |
| Mach-O | `MachO` (default), `MachO2` (new) | only linker offered, LLD is not used; ad-hoc signature in `MachO/CodeSignature.zig` | yes from LLVM code: built on Linux, `codesign -v` clean, runs on macOS 27. With own arm64 code: "segment `__CONST_ZIG` vm address out of order" |
| Wasm | `Wasm`, `Wasm/Flush.zig` | complete enough for its tests; many `TODO` for relocations of foreign objects | yes, in wasmtime |

- Signing needs no Apple tool: SHA-256 per page in a code directory. Required on arm64 only, not on x86-64 (`MachO.zig:3525`) [S]. `core` does this already.
- Most of the linker code (about 19k lines for the default Mach-O linker, 30k for ELF in both versions) reads foreign objects, archives, unwind tables and debug info. A compiler that links only its own code needs a few hundred lines per format, as `macho.rs` (217) shows [I].

**For us.** Keep "layout, relocate, write" common, with a small format-specific writer each. Do not write a reader for `.o`/`.a` now. It becomes necessary for `#[link(kind = "static")]`, for crates with C code, and for prebuilt musl or libunwind (section 4).

## 4. Libc without a sysroot

Shipped tarball: 57 MB as `.tar.xz`; unpacked, binary 183 MB (LLVM and Clang are most of it) and `lib/` 171 MB [M]:

| Part of `lib/` | MB | Purpose |
|---|---|---|
| `libc/include` | 113 | C headers, 65 of them Windows. **Rust needs none** |
| `std` | 17 | Zig's library, one source |
| `include` | 13 | Clang's own headers |
| `libcxx`, `libcxxabi`, `libunwind`, `libtsan` | 14 | C++ and sanitizer source |
| `libc/mingw` | 7.4 | import library definitions, startup source |
| `libc/musl` | 2.6 | source |
| `libc/glibc` | 0.94 | `abilists` 0.36, the rest startup code and headers |
| `compiler_rt` | 0.84 | 128-bit and float helpers, `memcpy` |
| `libc/darwin` | 0.34 | `libSystem.tbd`: exported names |

**glibc** (`src/libs/glibc.zig`). `abilists` (359 KB, 32 KB compressed [M]) encodes for each symbol which targets, library and versions have it. `buildSharedObjects` takes the requested version (`-target
x86_64-linux-gnu.2.17`), drops newer versions, marks the newest remaining one as default (`@@`), writes an assembler file of empty symbols per library, and links it to a stub `libc.so.6` etc. (321 KB together [M]). It also compiles
`Scrt1.o` and `libc_nonshared.a` from glibc's source with Clang. Symbols too new for the version are link errors: Zig's own std failed at 2.17 for `fcntl64` [M].

**musl**: 1,165 C files, compiled by Clang on first use to a 6.8 MB `libc.a`. **macOS**: only the `.tbd`; macOS has no stable syscall interface, so `requiresLibC` is true there.

**wasi-libc**: bundled in 0.17.1 (0.8 MB source), **gone in this development version**: `wasm32-wasi -lc` says "unable to provide libc" [M], and `std` calls `wasi_snapshot_preview1` directly [S].

**compiler_rt and start code**: Zig source, compiled per target on first use. `std/start.zig` exports `_start` by target: on Linux it reads argc, argv, envp and the auxiliary vector from the stack, relocates itself if PIE, sets up
TLS, raises the stack limit, calls main, exits by syscall. On WASI it is `main` then `proc_exit`. With libc it exports `main` and leaves the rest to `crt1.o` [S].

**On demand, cached.** All of this is built once per target into `~/.cache/zig` [M, 16 threads]: first program after an empty cache 2.1-6.6 s, 44 MB of parsed std and 2-17 MB of libraries; later ones as in section 7.

**Without libc** Zig runs on Linux and WASI by raw syscalls and imports, for its own std only. Rust's std is written against libc on all Unix and on WASI, so this does not carry over.

**What Rust's std wants** from outside, symbols left undefined by the shipped `.rlib`s [M]:

| Target | Symbols | Of which unwinder | Note |
|---|---|---|---|
| `aarch64-apple-darwin` | ~189 | 12 | all in libSystem, no versions |
| `x86_64-unknown-linux-gnu` | 181 | 14 | libgcc_s.so.1 for the unwinder; 18 have several versions in glibc |
| `wasm32-wasip1` | 68, plus the WASI imports | 0 | wasi-libc: `malloc`, `open`, `opendir`, `getcwd`, `realpath`, `setenv`, `strerror_r` .. |
| `wasm32-unknown-unknown` | 0 | 0 | own allocator (dlmalloc over `memory.grow`); IO returns "unsupported" |

A linked "hello, HashMap, thread" program imports 75 (gnu) and 79 (macOS) [M].

**The version question on gnu.** With no version in the reference, ld.so picks the default one. That also ran [M], but it means a program behaves by the glibc of the day, and 18 symbols std uses have more than one
(`memcpy`, `realpath`, `posix_spawnp`, most of `pthread_*`). So emit versions, chosen for a floor of 2.17 as rustc has. Consequences [I]:
- Below 2.34 `pthread_*` and `dlsym` are in `libpthread.so.0` and `libdl.so.2`: name those files. Newer glibc still ships them as empty shells with the old version names; such a program runs on 2.39 [M].
- std refers weakly to newer functions (`getrandom` 2.25, `statx` 2.28). **Give weak symbols no version** (index 1). A strong version the host lacks stops the program at start; one flagged weak lets it run but ld.so prints a
  warning on every start; without version it runs silently, and the symbol is null if absent [M, `elf_variants.py`].
- Unknown `extern` names (user's own bindings): unversioned reference, with the library from `#[link]`. An error for a missing name then comes at program start, not at compile time, as on macOS now.

**Licences** (not legal advice). Zig ships the notices in `lib/`. musl is MIT, wasi-libc Apache-2 with LLVM exception / Apache-2 / MIT with a CC0 malloc, LLVM libunwind and Rust's std permissive: bundling asks for notices.
glibc is LGPL: a program that links it dynamically is the ordinary case; what we would ship is a list of names and versions, not its code. Do not bundle glibc's `csu` sources as Zig does; we do not need them.
libgcc_s is not shipped either, only named. The `.tbd` comes from Apple's SDK; we do not ship it, but since December 2026 a list of the names in it (`core/src/libsystem.txt`), as of glibc and FreeBSD: names only, no text of Apple's, made by our own tool. Zig has shipped the whole `.tbd` for years; that we do as Zig does here was decided by the user on 28 December 2026. Someone should confirm the others before a release.

## 5. Standard library

Zig: one source tree, parsed once, analysed only where reachable, target chosen by `builtin`. No std per target is ever shipped or built ahead [S]. rustc: a std per target, prebuilt, 38-150 MB installed each [M], most of it metadata.

Options for our blob, with Rust's core, alloc and std at 396k lines, 14 MB of source [M] (without vendored crates and `stdarch`):

| | Size | Cost per compile | Judgement |
|---|---|---|---|
| (a) one blob of tokens for all targets, `cfg` evaluated on load | smallest | item pass on every compile, ~20 ms (next-features.md 6): too slow | no |
| (b) one finished blob per target | ~8 MB each | maps one | **start here** |
| (c) (b) with the parts that agree stored once | (b) minus shared | maps two | later, if size matters |

Take (b) [I]. The blob format must hold pointer width and target in its header, and its layouts, constants and `cfg` results are already resolved. `core` and `alloc` differ between targets mainly by pointer width and
`target_arch`; `std` differs in `sys/`. Three blobs are ~24 MB unpacked, in the binary or beside it. The blobs are made by derust itself from one source tree when derust is built, for every target on any host. Unlike Zig we then need no
user cache at all, which keeps output reproducible.

## 6. Testing

- `test/tests.zig` has a table of over 400 target entries crossed with own/LLVM backend, linker, libc, PIC and optimise mode; the same behaviour tests, std tests and compiler_rt tests run on each. Rare ones are behind a flag [S].
- The runner knows how to run a foreign binary: native, else `-fqemu`, `-fwasmtime`, `-fwine`, `-frosetta`; if there is no way, it is compiled and not run (`lib/compiler/Maker/Step/Run.zig:2292-2364`). A copied glibc and musl for other
  architectures is passed with `--libc-runtimes`. The x86-64 Linux CI job uses qemu and wasmtime; macOS runs native only [S].
- CI has real machines for arm64, x86-64, LoongArch, PowerPC, RISC-V and s390x, and BSDs, macOS, Windows [S].

**For us.** `tests/quick.sh` with a runner per target: Mac runs arm64 directly and wasm in wasmtime; `leaf` runs x86-64 and wasm. wasmtime is on both. Rosetta and qemu are not installed here [M], so each host cannot test all three.
Every test runs on all targets; expected output comes from rustc for the *same* target, because `usize` is 32-bit on wasm. Compile all three targets on both hosts and compare hashes.

## 7. Cost

**One Zig binary, Linux x86-64 host, empty `PATH`** [M; own backend rows on 8 cores, load from others; "again" = library caches warm, program's own cache empty]:

| Target | Backend | First ever | Again | Runs |
|---|---|---|---|---|
| x86_64-linux, no libc | own, old linker | 2.7 s | 519 ms | yes |
| same | own, new linker | (30 s, unexplained, one run) | 192 ms | yes |
| wasm32-wasi, no libc | own | 2.1 s | 71 ms | yes |
| aarch64-macos, std program | own | no result in 100 s | | |
| aarch64-linux, std program | own | no result in 100 s | | |
| aarch64-macos, libSystem, `puts` | own | 6.6 s | 47 ms | no, dyld refuses |
| same | LLVM | 3.4 s | 1,382 ms | yes |
| x86_64-linux-musl, `puts` | LLVM | 5.4 s | 668 ms | yes |

**Binary size by parts**, Zig built from source without LLVM, optimised, stripped [M]: front end only 7.0 MB; with x86-64 backend, legaliser, both ELF linkers and debug info 15.5 MB;
arm64 with ELF 9.5 MB; wasm with its linker 8.3 MB. So a backend costs 1-8 MB there, against 183 MB for the official binary with LLVM and Clang.
The same `-Ddev=` switch (`src/dev.zig`) lets a developer build a compiler with one backend: worth copying as cargo features if build time or PGO time suffers.

**Go** 1.26 on the Mac [M]: hello for darwin/arm64, linux/amd64, wasip1/wasm 2.3, 2.0, 1.7 s with an empty cache, 0.08 s after; results 2.4-2.6 MB; the two tried (arm64, wasm) run. Own assembler and linker, std as source per target through
file names and build tags, cached; raw syscalls on Linux, libSystem on macOS. The simplest precedent for our design, and it too gave up raw syscalls on macOS.

**rustc**: contains LLVM and all backends, but wants an installed std per target and usually a foreign linker plus libc: `--target aarch64-apple-darwin` on `leaf`, std installed, fails in `cc` [M]. For musl and WASI it ships `libc.a`,
`crt1.o` and `libunwind.a` in `self-contained/` (musl 6.6 MB, wasip1 3.2 MB [M]) and those work with nothing else. `cargo-zigbuild` uses `zig cc` as that linker, to get Zig's libc handling.

## 8. Recommendation

**Copy**
1. `Target` as a run-time value; all backends always built in; one static dispatch.
2. Split below the IR: own codegen and own encoder for each architecture, own writer for each object format. Architecture and format are separate axes, so that x86-64 macOS and arm64 Linux are combinations, not new work.
3. Block structure kept in the IR.
4. Symbol tables in place of sysroots, startup code of our own.
5. Library helpers (128-bit, float formatting, `memcpy` on wasm) in Rust, compiled by us: `compiler_builtins` is Rust already.

**Do not copy**: a legalisation pass, stub libraries, bundled headers or C source, a user cache, building libraries on the user's machine, general-purpose linkers, LLVM as second route.

**Per target**

| | `aarch64-apple-darwin` | `x86_64-unknown-linux-gnu` | `wasm32` |
|---|---|---|---|
| Libc | libSystem, always (no stable syscalls) | glibc, dynamic | none |
| We embed | nothing | table for the ~180 symbols of std, better all of glibc x86-64 at the 2.17 floor (well under 100 KB [I]) | our own C functions |
| Entry | `LC_MAIN` (done) | own `_start`, about 35 bytes: calls `__libc_start_main` | `_start`, ends in `proc_exit`; exports memory |
| Output | done | non-PIE `ET_EXEC` first: no relocations; `PT_INTERP`, `DT_NEEDED`, `GLOB_DAT` slots, called through the slot. PIE later, as rustc does | one module: types, imports, functions, memory, exports, code, data |
| Threads, TLS | `__thread_vars` | `PT_TLS`, offsets from `fs` | plain statics |
| Panic | `exit(101)`, later unwinding | same | abort, as rustc does for these targets |

- **Linux: glibc rather than syscalls**, even for Mini: tests declare `extern "C" fn putchar`, the target name says `gnu`, and std needs it. The program needs glibc to *run*, not to be compiled.
- **Unwinding**: `catch_unwind` and `JoinHandle::join` returning `Err` need `_Unwind_*`: in libSystem on macOS, in `libgcc_s.so.1` on gnu (named only if used). Both read tables that *we* must emit: `.eh_frame`, a header for binary search on
  ELF, and per-function call-site tables. Nothing to install, but it is codegen work on two targets. Start with `panic = "abort"`; std still names `_Unwind_Backtrace` for backtraces, which lazy bodies keep out unless reached.
- **Wasm**: `wasm32-unknown-unknown` needs nothing from outside. For `wasip1`, real std calls 68 C functions. Write them in Rust over the WASI imports, or link wasi-libc. The first keeps "no C, no object reader"; the hard ones are
  the path functions (preopened directories, `getcwd`, `realpath`). For Mini `putchar`, `malloc`, `free`, `write`, `exit` are enough. Plain `wasm32-unknown-unknown` has no output, so there `putchar` can only be an import from the host.
- Variadic calls (`printf`) differ on every target: stack on arm64 macOS, `al` on x86-64, a pointer to memory on wasm.

**Later targets, cheapest first** [I]
1. `aarch64-unknown-linux-gnu`: arm64 codegen and ELF writer exist; new are the table column, page size 64K alignment, TLS sequence, variadics in registers. Days.
2. `x86_64-apple-darwin`: x86-64 codegen and Mach-O writer exist; signature optional. Days. Needs Rosetta or an Intel Mac to test.
3. `*-linux-musl`: static, so musl's code itself must go in the file. Either an ELF object reader (also needed for C dependencies), or `libc.a` and `libunwind.a` converted to a blob when *derust* is built. The second fits better: 6.6 MB per
   architecture before trimming. Dynamic musl would be only another table.
4. `x86_64-pc-windows`: new object format, calling convention, stack probes, and a different `std::sys`. No SDK needed: imports are names in DLLs, and std uses `raw-dylib`. Unwinding is a third table format. Largest of the four.

**Uncertain.** The hand-made ELF files ran on glibc 2.39 only, never on an old one. Whether Zig's arm64 backend loops or is merely slow was not looked into. Counts of std symbols come from precompiled rlibs, so generic code instantiated by users may add a
few. Blob sizes are from next-features.md, for one target.
