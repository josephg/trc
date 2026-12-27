# Targets: arm64 macOS, x86-64 Linux and FreeBSD, wasm32

Scope: SPEC 0. One compiler contains all targets, `--target` picks one at run time, the output has the same bytes from every host. Numbers: EXPERIMENTS 30.
[M] measured, [I] inferred, not tried. All are finished for Mini; "State" says what is not proven. FreeBSD came later and has its own part under "Executables"; what is said of x86-64 elsewhere holds for it too.

## Decisions
| Question | Decision | Why |
|---|---|---|
| How the front end knows the target | plain fields of `G`: `target`, `pw` (bytes of a pointer), `pk` (kind of a `usize`) | arm64 pays 0.0-0.2% instructions [M]. A front end per target would triple its code |
| How the back end knows it | trait `Gen`; one `match target.arch` in `main` picks `compile::<..>`, everything behind it is static | no cost in the hot loop |
| Sharing | arm64 and x86-64: one walker `Cg<I>` over the IR, encodings behind trait `Emit`. wasm: a generator of its own | below |
| IR | one IR for all three, with four small additions | below |
| Wasm nesting | recovered from the order of labels in the generator | 3% of a wasm compile [M]; nothing for the others |
| ELF | own writer, PIE, dynamic against `libc.so.6`, own `_start`, symbol versions | below |
| Wasm libc | our own few functions on WASI preview 1, as source in the compiler | no wasi-libc needed; only what is used gets into the module |
| Panic | exit code 101 with stdout flushed on all targets; `unreachable` on wasm32-unknown-unknown, which has no exit | same as arm64 now |
| Oracle | rustc for the same target | `usize` differs, so arm64's results are no use for wasm |

## 1. Target description
`target.rs`: `Target { name, arch, id, lg, .. }`, `cfgs()`, `LAYOUT`. This covers what docs/design/crates.md asks for: the cfgs by name (as `rustc --print cfg` gives them, without `target_feature` and
`target_has_atomic`), the width of pointers before signatures are read, a number per target, a version of the layout rules. Alignment needs no table: scalars are aligned to their size on all
three, also `u64` on wasm32. An `i128` will be aligned to 16 everywhere.

Where 64 bits were assumed: `size_of` and layouts of pointers, slices and fn values; the kind of `usize`/`isize` in arithmetic, casts, literals and constant evaluation; the second half of a slice at offset 8;
index scaling; data slots that hold addresses; drop glue. All now ask `g.pw` or `g.pk`. **Not** changed: the IR's own offsets, `PADD`, and constants, which are 64 bits wide in the compiler whatever the target.
The next such place is vtables: slots of `pw` bytes.

Rejected: const generics or a trait for the front end. It is most of the compiler's code; three copies would triple it and thin out the PGO profile, to save at most the 0.2%.

**Whoever adds features:** never write 8 for a pointer; never `cfg!(target_..)` where output depends on it (`cfg!` was fixed to macOS until this branch). `host()` is only the default of `--target`.

### Consequences for library images (docs/design/crates.md)
Layouts, folded constants, types of `usize` expressions and everything under `cfg` depend on the target. An image can never serve 32 and 64 bits; arm64 and x86-64 could share one only without `cfg`. One image per
target, as decided there, is right. IR depends on the target too (kinds, offsets, the CASTs below) and is not stored.

### Processors of x86-64 (2026-12-27)
What a program may take for granted: `-C target-cpu`, all names of rustc. core/src/cpus.txt is made by `tools/cpus.py` from what rustc says of each; its own table:

| | v2 | v2+ | v3 | v3+ | v4 | v4+ | popcnt | pclmulqdq | aes | avx | avx2 | fma | sha | avx512f | avx512vbmi2 | gfni |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **Intel, large cores** | | | | | | | | | | | | | | | | |
| `core2` |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `nehalem` | x |  |  |  |  |  | x |  |  |  |  |  |  |  |  |  |
| `westmere` | x |  |  |  |  |  | x | x |  |  |  |  |  |  |  |  |
| `sandybridge` | x |  |  |  |  |  | x | x |  | x |  |  |  |  |  |  |
| `ivybridge` | x |  |  |  |  |  | x | x |  | x |  |  |  |  |  |  |
| `haswell` | x |  | x |  |  |  | x | x |  | x | x | x |  |  |  |  |
| `broadwell` | x |  | x |  |  |  | x | x |  | x | x | x |  |  |  |  |
| `skylake` | x | x | x | x |  |  | x | x | x | x | x | x |  |  |  |  |
| `skylake-avx512` | x | x | x | x | x |  | x | x | x | x | x | x |  | x |  |  |
| `cascadelake` | x | x | x | x | x |  | x | x | x | x | x | x |  | x |  |  |
| `icelake-client` | x | x | x | x | x | x | x | x | x | x | x | x | x | x | x | x |
| `tigerlake` | x | x | x | x | x | x | x | x | x | x | x | x | x | x | x | x |
| `alderlake` | x | x | x | x |  |  | x | x | x | x | x | x | x |  |  | x |
| `sapphirerapids` | x | x | x | x | x | x | x | x | x | x | x | x | x | x | x | x |
| `arrowlake` | x | x | x | x |  |  | x | x | x | x | x | x | x |  |  | x |
| `graniterapids` | x | x | x | x | x | x | x | x | x | x | x | x | x | x | x | x |
| **Intel, small cores** | | | | | | | | | | | | | | | | |
| `silvermont` | x |  |  |  |  |  | x | x |  |  |  |  |  |  |  |  |
| `goldmont` | x | x |  |  |  |  | x | x | x |  |  |  | x |  |  |  |
| `tremont` | x | x |  |  |  |  | x | x | x |  |  |  | x |  |  | x |
| `gracemont` | x | x | x | x |  |  | x | x | x | x | x | x | x |  |  | x |
| `sierraforest` | x | x | x | x |  |  | x | x | x | x | x | x | x |  |  | x |
| **AMD** | | | | | | | | | | | | | | | | |
| `btver1` |  |  |  |  |  |  | x |  |  |  |  |  |  |  |  |  |
| `btver2` | x | x |  |  |  |  | x | x | x | x |  |  |  |  |  |  |
| `bdver1` | x | x |  |  |  |  | x | x | x | x |  |  |  |  |  |  |
| `bdver2` | x | x |  |  |  |  | x | x | x | x |  | x |  |  |  |  |
| `bdver4` | x | x | x | x |  |  | x | x | x | x | x | x |  |  |  |  |
| `znver1` | x | x | x | x |  |  | x | x | x | x | x | x | x |  |  |  |
| `znver2` | x | x | x | x |  |  | x | x | x | x | x | x | x |  |  |  |
| `znver3` | x | x | x | x |  |  | x | x | x | x | x | x | x |  |  |  |
| `znver4` | x | x | x | x | x | x | x | x | x | x | x | x | x | x | x | x |
| `znver5` | x | x | x | x | x | x | x | x | x | x | x | x | x | x | x | x |

- **The levels miss what the machines have** (https://lemire.me/blog/2026/12/09/the-x86-64-levels-do-not-match-the-hardware/): all with v3 have carry-less multiplication, and v4 takes in the four AVX-512 machines that are better off without it.
  Hence `x86-64-v2+` and `-v3+` (with PCLMULQDQ and AES) and `-v4+` (Ice Lake and Zen 4 on). rustc leaves AES out for `haswell` and `broadwell`, as a few mobile parts lack it.
- **The default is `x86-64-v3+`** (decided by the user, 27 Dec 2026), where rustc has plain `x86-64`: Haswell (2013) and Zen (2017) on. On the 24 programs of bench/runtime v3 has 3 % fewer instructions with `quick` (0.969; mandel 0.74, nbody 0.83), v2 none.
- **What the default changes for crates.** `cfg(target_feature = "aes")` and the like hold, so a `Cargo.toml` that asks for them may want crates that it never wants with rustc's default (`aes` 0.6 wants `aesni`; found with smol). `cargo vendor`, or a `cargo fetch` done with rustc, then lacks them for a build offline: do it with derust, or give rustc's default back with `-C target-cpu=x86-64`.
  Loops on vectors, when `max` makes them, need AVX2 to gain much.
- **What it costs:** such a program ends with an illegal instruction on a processor without AVX2. Intel sold some in 2021 still (Tremont, for example Celeron N5105), and 2 to 5 % of the PCs in Steam's survey have none. Programs for everybody: `-C target-cpu=x86-64` or `x86-64-v2`.
  And `cfg(target_feature = "avx2")` is true without a flag, so crates that choose by it take other ways than with rustc.
- Who builds for one machine takes `-C target-cpu=native`.
- **The library that is made in advance is for plain `x86-64`**, whatever the program is for. What is in its image has the same code if the program makes it anew (`Gen::for_any`); all other instances follow the program, also those of the library's generic fns.

## 2. The IR
It serves all three. What had to be added, and what is arm64-shaped:
- **`ret`**: return type of a body. Wasm needs signatures.
- **`hops`**: closure arguments are emitted late and reached by jumps (closures.md). In label order that is not nested. `defer` notes the order of execution, and the wasm generator walks in that order.
- **Typed constants as arguments**, only for 32-bit targets: a CAST around them, so that wasm knows `i32` from `i64`. +4.5% IR there, nothing elsewhere.
- **Labels that nothing defines** (after code that cannot be reached) go to the trap.
- Placement hints and `call_s`/`call_e` weights are advice about registers. x86-64 takes them as they are, wasm ignores them.
- Argument registers: `HARG` also marks "in the register of the result". Those are the same on arm64 only. **To do:** a hint of its own (HRET), and `max_args` instead of a size of stack arguments.
- FUSED (compare and branch, multiply-add, scaled index) fits all: flags on x86-64, a value on the stack on wasm.
- Over 16 bytes by reference: our own convention, fine on all. **Not C's, see "C ABI".**

x86-64: two-operand forms, div and shifts in fixed registers and imm32 are the business of `x64.rs`; the IR needs nothing for them. rax and r11 are scratch, r8-r10 temporaries, rbx rbp r12-r15 for locals across calls; arguments are placed
by a parallel move.

**Jumps.** One pass: backward jumps are short if they can be, forward ones always 4 bytes. About 76-79% of the forward ones could be short [M], some 4% of the code. Getting that needs a second pass over each fn or moving code. Not now.

**Wasm nesting.** A forward jump needs a `block` that ends at its label and opens before the jump; a label with a backward jump is a `loop`. `nest` collects these spans in one scan over the instructions and opens them with a stack; where
two cross, the one that ends later is opened earlier. That always works because our loops are entered only at the top.
The Zig study's idea was that the front end notes in a side list where the scope of each label opens. **Rejected:** the whole scan costs 2.8-3.2% of a wasm compile [M] and also finds the kinds of locals,
which is needed anyway. A list would be work for arm64 and x86-64, and drop elaboration and instantiation would have to keep it right.

**Wasm values.** A temporary used once stays on wasm's own stack if nothing in between disturbs the order, else it gets a local. Locals whose address is taken, and aggregates, live in a frame on a shadow stack. Overflow of
32 bits and less is checked in `i64`, 64-bit addition by signs, 64-bit multiplication by a runtime fn. All traps of a fn go to one cold block at its end, so a check costs a `br_if` of 2 bytes.

**Wasm sizes.** Sections, bodies and blocks carry LEB128 lengths. Bodies are made behind a gap and moved up to their header. References to fns, types and addresses are patched in by the linker and have a fixed width (4, 4, 5 bytes). That wastes 5-6%
of the module [M], as every linker's output does without a compacting pass. Minimal ones would need the final numbers of fns before code is made. Not now.

## 3. Sharing
| | lines | |
|---|---|---|
| `cg.rs` | 672 | walker for register machines: homes of locals, temporaries, calls, glue |
| `arm64.rs` / `x64.rs` | 376 / 466 | encodings, instruction selection |
| `wasm.rs` | 779 | generator |
| `link.rs` | 97 | order and place of code, for both executables |
| `macho.rs` / `elf.rs` / `wasmlink.rs` | 141 / 105 / 152 | |
| `wasmrt.rs` | 53 | runtime, in the language itself |

- arm64 through the trait: output identical on 763 files, +0.05% instructions [M]. The trait costs nothing.
- x86-64 compiles as fast as arm64: +2% instructions, within 2% of its time at `-j 1` [M].
- Three separate generators (Zig's way) would repeat the 672 lines. Zig's backends differ in more than encodings.
- Wasm in the same walker: tried on paper only. It has no registers, homes or patches, and would have to undo most of what the walker does.
- Binary: text 2.88 -> 3.46 MB for all three (+20%) [M]. arm64's speed with a profile from all three targets is the same as with its own: within 1% on all inputs [M].

## 4. Executables
### ELF
Three segments (code, data, headers and tables of the loader), no section headers. `_start` passes `main` to `__libc_start_main`; that sets up stdio and runs `exit`, which flushes. libc fns are called through a table filled by the
loader (`call [rip+..]`). A panic aligns the stack and calls `exit(101)`.

| | bytes | start to exit, us [M] |
|---|---|---|
| **ours, PIE** | 8,440 | 248 |
| ours, fixed address | 8,440 | 247 |
| clang, dynamic | 16,048 | 258 |
| rustc | 4,485,856 | 369 |
| rustc, musl, static | 4,631,304 | 106 |
| clang, static glibc | 793,736 | 146 |
| two raw system calls | 9,280 | 76 |

- PIE costs nothing, so PIE, as everybody does.
- Static would start 100-170 us sooner but needs a libc inside the compiler or a runtime of our own, and the real std wants glibc's threads, resolver and `dlsym`. A static variant for small programs stays possible later [I].
- **Versions are needed.** A reference without one does not get the default, as the Zig study assumed, but the *oldest*, when the file has no version table at all: `realpath`, `memcpy` and `pthread_cond_signal` came out as the 2.2.5
  ones, and that `pthread_cond_t` is a different type [M]. With our version entries the right ones are bound [M].
- **The table** `core/src/glibc.txt` (2,744 names, 39 KB, found by binary search) has file and version of every name in the x86-64 lists of glibc 2.17: libc, libm, libpthread, libdl, librt, libutil, libresolv, libanl, ld. `tools/glibc.py` makes it from
  the `.abilist` files in glibc's own source (tag `glibc-2.17`), taking names and version numbers only. Of several versions the newest up to 2.17 counts. The program names the files it needs, libc last. Newer glibc keeps empty files for those that
  moved into libc.
- glibc has `stat`, `lstat`, `fstat`, `fstatat`, their `64` forms, `atexit`, `at_quick_exit` and `pthread_atfork` in a static part (`stat` only since 2.33 in the library too). `PARTS` in `elf.rs` has code for them that calls the exported `__xstat`,
  `__cxa_atexit` etc., which all versions have. Missing: `mknod`, `mknodat`.
- A name that is not in the table is newer or not glibc's (`getrandom`, `gettid`, a preloaded library): a reference without version. For one that is not weak, `undefined.rs` looks into the libraries of `-l` and of this machine, if it is one like the target: if none has it, that is an error as from a linker, unless linker arguments allow it; without such libraries here it is a warning. For FreeBSD the tables have all names, so there it is always the error. For macOS `core/src/libsystem.txt` (9,140 names, 102 KB, by `tools/libsystem.py` from the text about libSystem in an SDK, now that of 27.0) has the names of libSystem and of iconv, which the crate libc links in any case (names only, no text of Apple's; Zig has shipped the whole `.tbd` for years; decided by the user on 28 December 2026), so a name that nobody has is the error on every system. Names that came after macOS 11, the oldest that our programs are for, are in it too: with rustc a program that names one is linked as well, and does not start on an older system. Of other libraries and of frameworks an SDK tells (`SDKROOT`, or `-L` and `-F`; on a Mac also the usual places); without one, on another system, a name that only such a library of the program can have is a warning. On a Mac the loader is asked besides, as the system may be newer than the list. For wasm a name without a module (`#[link(wasm_import_module)]`) that no crate has is the error, as from `rust-lld`; memcpy, memmove, memset, memcmp, bcmp and strlen are there without WASI too. There is no
  weak linkage in Mini yet; std's weak names will be references without version and with weak binding.

### Other libraries

`link::natives`: what the attributes `#[link]` and `-l` of all crates name; images hold them per crate (`Crate::libs`). The program names the libraries, the loader looks for the symbols.

- A file in a directory given by `-L` comes first, and goes into the program under the name that it says it has (install name, `DT_SONAME`).
- macOS: else `/usr/lib/libX.dylib` or `/System/Library/Frameworks/X.framework/X`, which the loader knows without a file. No SDK is read; on a Mac `dlopen_preflight` tells if there is such a library, elsewhere nobody does.
  With other libraries than libSystem all symbols are looked up in all of them (flat), as nothing tells here which has what.
- Linux, FreeBSD: else the directories of the system, only when compiling there. A text file for a linker in place of a library is an error.
- Static libraries (`kind = "static"`, or `-l x` with only a `libx.a`): `objs.rs` reads the object files of C compilers (ELF x86-64, Mach-O arm64), of which only those are taken that something asks for, weak symbols and commons as linkers do.
  Their sections that are not written go behind our code, the others in front of our data. A symbol that they define stays an "import" of ours, whose pointer the loader sets to a place in the program; the reverse, C code that uses our `#[no_mangle]` items, makes all of these roots.
  Not done, each an error: thread-local data, code that runs before `main`, code without `-fPIC`, wasm. An `.rlib` does not hold the files: the program needs the same `-L`, which cargo passes on.

### FreeBSD
Same code generator, C ABI, runtime routines (chosen by `Arch`) and `elf.rs` as Linux; what differs is in `Os` there and behind `bsd`. Facts from FreeBSD's sources (releng/13.0, 14.0, 15.0) and the libraries of 12.0, 13.0, 14.4 and 15.2; [M] is on 15.1.
- **Marks.** `EI_OSABI` 9, loader `/libexec/ld-elf.so.1`, and a note (`PT_NOTE`, "FreeBSD", type 1) with the release a program was made for. Without the note the kernel gives behaviour of old releases. We say 12.0 (1200086): nothing that concerns a program
  changed in this way since, and a system may be set to refuse files made for a later release than its own.
- **`DT_HASH`.** The loader takes the number of symbols from it and refuses all references without one; on Linux we have none. One bucket, with only the two symbols below in its list.
- **`environ` and `__progname`** are in `crt1.o`, not in libc, which refers to them. So the program defines both; the loader fills them in before the start. An `extern` static `environ` is bound to the same one.
- **Entry point**, in place of `crt1.o`: rdi has the address of argc, rsi a fn of the loader to run at the end. `atexit(rsi); exit(main(argc, argv, envp))`. Since 14.0 `crt1.o` calls `__libc_start1`, which does the same for a dynamic program; not using it keeps
  12 and 13. `_init_tls` and calling `.init_array` are for static programs only.
- **Versions**: `core/src/fbsd.txt` (2,642 names, 37 KB) from the dynamic symbols of libc, libm, libthr and librt of 14.4, the release that rustc's own builds link against, by `tools/fbsd.py`. Nearly all have versions that 12.0 has too. Names that
  came later or changed since bind as rustc's do, and need the release that has them: `rand`, `srand`, `regcomp`, `getlogin_r` 13.0; `qsort_r` (other order of arguments), `swapoff` 14.0. `#[link_name = "qsort_r@FBSD_1.0"]`, as the crate libc has it, asks for a
  certain version; that works on Linux too. A name that is not in the table gets no version, and the loader takes the one there is (`memalignment`, 15 [M]). `core/src/fbsd_more.txt`, by the same tool, has by names alone what else a linker finds: a line for each of the
  libraries that std and the crate libc name in any case (util, execinfo, kvm, memstat, procstat, devstat), one of which a program names only if it imports something of it, and the private names of the four. A name in neither table is an error, also one that is newer than 14.4
  when compiled elsewhere: a linker argument (`--unresolved-symbols=ignore-all`) allows it. libutil's number changes (`.so.9`, in 15 `.so.10`), so a program that uses it needs 14 or older. Nothing that programs use is in a static part, as `stat` and `atexit` are with glibc.
- **Threads** are in libthr; it is only named if a name needs it that libc has no stand-in for (`pthread_create`).
- **libm** differs from others' in the last digit (86 of 2,209 results of `21_libm`, by at most 2 units, against macOS). `cbrt` is our own, as on Linux.
- **malloc** aligns blocks of up to 8 bytes to 8, not 16: an allocator for Rust may use it only if `align <= 16 && align <= size`, as std does.
- No RELRO, as on Linux (rustc asks for full RELRO). No segment is writable and executable; it runs with `wxmap` forbidden and with ASLR on or off [M].

**Compiler on FreeBSD** [M]: built with the system's rustc (1.98.1, 2 min and 1 GB on a small machine), nothing had to be changed after `cargo check`. Its output for all five targets has the bytes of that from macOS (467 files, 454 for wasm; `-j` 1, 2, 4), and its
messages for programs in error are the same. `tools/freebsd_host.sh` repeats this. What depends on the system, by `target_os` or in effect:
- `util::reserve`: `mmap` without NORESERVE, which FreeBSD does not have (Linux' value, 0x4000, is EXCL there). Reserved memory counts as swap in use there, but only on paper while `vm.overcommit` is 0, the default: r100 takes 25 MB for real, and a limit of 8 GB for swap
  (`limits -w`) does not stop it. With bit 0 of `vm.overcommit` set, reservations must fit into the swap there is, so the compiler should end with "mmap of .. bytes failed" (not tried; `MAP_GUARD` and `mprotect` would be the way out). `ulimit -v` does not work with it on any system. `MAP_NOCORE` keeps the reservations out of core files.
- Huge pages: no calls to `madvise`; the kernel makes them by itself. Whether `MAP_ALIGNED_SUPER` helps has not been measured.
- Threads: as many as `available_parallelism` says; stacks of 64 and 256 MB are only reserved. Temporary files, executable bit, `current_exe`, times of files: std's, no difference seen.
- `image::ID` has the system in it: an image or library made by a compiler on another system is refused ("made by another version of derust"), though its bytes differ in nothing but that number and the checksums over it.
- Scripts: bash is in `/usr/local/bin`, so they are called as `bash tests/reject.sh`; there is no `flock`, so none of the locks of leaf.

### Wasm
Memory: stack 1 MiB first, so that an overflow traps instead of writing over data; then data, zeros, heap. Index 0 of the table is no fn, so a null fn pointer traps.

`wasmrt.rs` is appended to the program's source and compiled with it: `putchar`, `puts`, `write`, `exit`, `malloc`, `free`, `calloc`, `realloc`, `abs`, `labs`, `llabs`, `strlen`, `memcpy`, `memmove`, `memset`, `memcmp` on `fd_write` and `proc_exit`. It costs
1.1 M instructions per program [M]. The heap: boundary tags (4 bytes per block), lists by size, neighbours joined at once, the end given back to the unused rest; `realloc` grows in place where it can. As fast as macOS's on `run_c/02_heap` [M].
What is not C's begins with `__`, so an extern fn of the program called `flush` or `panic` is not taken for the runtime's. A declaration whose wasm signature differs from another one or from the runtime's (`labs` with `i64`) is an error if it is used. Names we do not have become imports from `env`, and the module does not start under wasmtime. With the real library the same text is a crate of it, `derust_wasm`, behind those of rustc (`wasmlink::library`): so it is in the image, compiled, and a program costs what it uses. Its fns are `#[no_mangle] extern "C"` and weak: a program may have its own `strlen`.

wasm32-unknown-unknown: exports `main` and `memory`; a panic is `unreachable`. On both wasm targets fns with `#[no_mangle]` or `#[export_name]` are exports too, an `extern` is
an import from the module that `#[link(wasm_import_module = "..")]` names, or from `env`, and `--crate-type cdylib` makes a program without `main` (for WASI with `_initialize`).

rustc differs: a panic in its wasm ends in a trap, exit code 134, and what stdout still held is lost. We flush and exit with 101.

What keeps programs small (tools/wasmsize.py shows what is in one, also beside another, by fn, by part of the library and by section; `-g` writes the section with the names):
- wasmtree.rs: what only computes or loads is written where it is used, so that most values never see a local. Operands that something else is computed behind go on the stack early.
- A branch around a few instructions is an `if`, with `else` where the IR jumps over the other arm; several returns share one end of the frame.
- wasmlink.rs, `shrink`: numbers of fns and types and addresses take as few bytes as they need; `merge`: with `-O`, instances with the same code are one.
- Bodies of up to 60 instructions are taken in, not 100 as elsewhere (`WASM`), with `opt-level=s` and `z` 40 if they are marked `#[inline]` and 16 if not. A longer one is taken in if constants decide what it does, as in
  `atomic_compare_exchange` (`Ir::least`, for all targets).
- `thread_local!` is an ordinary static (`target_thread_local` for std, as on the other systems).

### Thread locals
`op::THREAD` is the address of the copy that this thread has of a static with `#[thread_local]`; a body asks for it once, before a loop. What the copies begin with comes first in the data (`link::threads`), and is the
template that the loader copies for each thread. On Linux and FreeBSD (`PT_TLS`) the copies of the program itself end where `fs:0` points to, so that the linker knows how far each is from there (local exec): `mov r, fs:0; lea r, [r - n]`.
On macOS each static has a descriptor in `__thread_vars`, whose fn gives the address in x0 and leaves all but x16, x17 and x30 as they are: `threadaddr` saves x0 and x30 itself, so for the registers it is no call.
Destructors are the affair of std: `__cxa_thread_atexit_impl`, `_tlv_atexit`, on FreeBSD a key, which nobody asks at the end of `main`.

### C ABI
`cabi.rs`: `classify` says for a signature where each parameter and the result goes; `c_args`, `c_result`, `c_params` and `c_give` are for the two register machines, `wasm.rs` asks `classify` itself.
| | arm64 (Apple) | x86-64 (System V) | wasm32 (clang) |
|---|---|---|---|
| aggregate up to 16 bytes | 1 or 2 registers, or all of it on the stack, and then nothing later in registers | 1 or 2 registers, or the stack; later ones may still get registers | address of a copy |
| larger | address of a copy | itself on the stack | address of a copy |
| aggregate of one scalar | as others | as others | the scalar |
| scalars on the stack | at their own size and alignment | 8 bytes each | |
| result over 16 bytes | address in `x8` | address as first argument, comes back in `rax` | address as first argument (over one scalar) |
| small integers | caller and callee extend | who receives extends | who receives extends, for results |

- What has no size is not passed. Without floats an aggregate of up to 16 bytes is INTEGER; `leaves` walks its scalars, which is where SSE classes and HFAs will come from.
- `extern "C" fn` can be defined (also generic, with any types of the subset), named as a type, and used as a value; extern fns too. The type is a `FnPtr` with a marker after the result. As in rustc, C fns do not have the `Fn` traits.
- Calls whose parameters are at most 6 scalars and whose result is one stay ordinary calls, so output for existing programs is the same.
- `extern "win64"` and `"efiapi"` on x86-64 (`Func::win`, `classify_win`): each argument has a place, what has no size too; rcx, rdx, r8, r9 or xmm0 to xmm3 for the first four, then the stack behind 32 bytes that belong to the callee. 1, 2, 4 or 8 bytes go as an
  integer, all else as the address of a copy; `i128` comes back in xmm0. Behind `...` floats are in both sorts of registers. `place` puts arguments where System V has them, and at most four moves (`Cg::then`) bring them to their registers. Our own such fns save
  rdi, rsi and xmm6 to xmm15 (`win_regs`), always, as nearly all fns make calls. `tools/abifuzz.py --win` compares with gcc's `ms_abi`. Definitions with `...` are only for `"C"` (or naked), as in rustc. `"sysv64"` is C's.
- ABIs that the target does not have are rejected with rustc's words (`G::no_abi`); those behind a feature are "unsupported".
- Variadic arguments: macOS puts all of them on the stack, in 8 bytes each; x86-64 passes them like others and says in `al` how many vector registers are used; wasm gets the address of a buffer that holds them, each aligned to its size.
- Definitions, `unsafe extern "C" fn f(n: i32, mut ap: ...)`, with the real library: the prologue (`cabi::c_params`) puts into a hidden last parameter, marked `REST`, where the arguments on the stack begin,
  and on x86-64 how much of the registers is taken and all argument registers; `Fx::rest_param` makes the `VaList` of it. `next_arg` is `intrinsics_::va_arg`, in Rust. In constants the caller puts them into memory, 16 bytes each (`ceval::variadic`).
- Fields stay in declared order for every struct, so `repr(C)` changes nothing yet.

## 5. State
Numbers of runs: EXPERIMENTS 33. Not proven or missing:
- FreeBSD: only 15.1 was tried. That programs start on 12.0 to 14 follows from the libraries and sources.
- No old glibc was at hand: that a program starts on 2.17 follows from the tables only.
- C ABI on wasm: checked against clang 18 and Apple's, and rustc. On arm64 only Apple's rules exist here (Linux's differ on the stack).
- wasm32-unknown-unknown: modules are validated, but tests run only for wasip1.
- Limits of engines are compile errors: 50,000 locals, 7.6 MB per fn.

Quality of the code against `rustc -C opt-level=0`, same checks on: x86-64 1.2 to 6 times as fast on three programs, 5-15% slower on the fourth (`list`); wasm 1.1 to 6 times as fast. rustc's machine code is 2.5 to 3.4 times ours in size.
`list` was 40% slower at first: structs copied 16 bytes at a time right after being written in smaller pieces, which the store buffer cannot forward. Up to 32 bytes now go 8 at a time (+4-7% output).

## 6. Testing
One script per question; all take a target:
- `tests/target.sh COMPILER TARGET FILES..`: output and exit code against rustc for the same target. The oracle's results are kept in `target/oracle`, so rustc runs once per program. `minigen --ptr32` writes programs whose constants fit 32 bits.
- `dropfuzz.py`, `macrofuzz.py`, `race.py`: `--target` (`-t`).
- `tests/reject.sh` needs no target: the front end is the same code. Exception: limits of `usize`.

| | Mac | leaf |
|---|---|---|
| arm64 | runs | bytes only |
| x86-64 | bytes only | runs |
| x86-64 FreeBSD | runs elsewhere, by `tools/freebsd.sh`; the compiler there by `tools/freebsd_host.sh` | bytes only |
| wasm | runs (wasmtime) | runs |

So: `check.sh` on either machine runs its own target and wasm, and prints one hash per target over all outputs for `-j` 1, 2, 5, 8 (`tools/hashes.py`). `check.sh --leaf` does the same on leaf at the same time and compares the hashes (45 s [M]). A list of tests shorter than it was fails. There is no emulation on either machine.
`tools/abifuzz.py`: random signatures against C compiled by clang, both directions.
Oracle traps: rustc's programs abort on a panic, and glibc and wasi-libc then lose buffered output (macOS does not). On Linux run them under `stdbuf -o0`; on wasm compare only up to there.
CI rule: a feature is done when `target.sh` passes for all three.

## 7. Plan
Each step can be merged alone. Always: arm64 output identical to before (`same`: 763 files), arm64 at most 1% slower, PGO against PGO.

| # | Step | From | Check | Cost for arm64 |
|---|---|---|---|---|
| 1, done | Target description, `pw`/`pk` in the front end, split into `cg.rs` + `arm64.rs`, `link.rs`; cfgs from the target | branch, as it is | identical output, `check.sh` | 0.0-0.2% instructions |
| 2, done | x86-64 and ELF | `x64.rs`, `elf.rs`; remove `NOPIE` | `target.sh`, fuzzers on leaf | text +20% with 5 and 6 |
| 3, done | Tools: `target.sh`, `--ptr32`, `--target`, `pgo.sh --targets`; both hosts in `check.sh` and `leaf.sh` | the tools are there, the two scripts are not changed yet | itself | 0 |
| 4, done | Aggregates in `extern "C"`: reject, later classify per target | new | `ldiv`, `div`, a C file with structs of 1-40 bytes on leaf | 0 |
| 5, done | wasm generator and module writer | `wasm.rs`, `wasmlink.rs`, after a second reading | as 2, and `wasm-tools validate` on `m1` | see 2 |
| 6, done | wasm runtime | `wasmrt.rs` with a better heap | tests that allocate a lot | 0 |
| 7, done | glibc's version table | script and generated table | bound addresses as in EXPERIMENTS 30 | 0 |
| 8, not done: the two hints would save few lines and touch every call | HRET, `max_args` in the IR | new | identical output | 0 |

1 first and soon: it touches `cg.rs`, `fx.rs` and `glob.rs`, where others work too. The front end's part is small: 48 lines added and 38 removed in `fx.rs`, `glob.rs` and `main.rs`, plus `cfg.rs` and `clo.rs`. Later, by need: short forward jumps, minimal LEBs, panic messages.

**Panic messages** will touch all generators: one shared trap per fn does not know where it came from. Each site needs a number: a call per site on arm64 and x86-64 (the return address tells), a constant and a longer branch on wasm [I].

## 8. Risks
- Atomics, threads and thread locals of x86-64 (TLS model in PIE) and wasm are not touched.
- Unwinding: none on any target. `panic=unwind` on Linux needs `.eh_frame` and libgcc_s.
- wasmtime needs 1.35 s of CPU time (84 ms on all cores of leaf) for k100, 50 times what we need to make it [M]. Edit-and-run speed on wasm depends on the engine more than on us.
- Only glibc 2.39 was tried. The 2.17 floor is a claim until a run on an old system.
- Compiling for wasm takes 16-18% longer than for arm64 (14-16% at `-j 8`), more than SPEC's 5% for features; that limit is about arm64. The profile of the generator is flat: no line has more than 1.1%. Less would need the nesting of blocks from the front end instead of a pass of its own (3%).
