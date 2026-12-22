# Targets: arm64 macOS, x86-64 Linux, wasm32

Scope: SPEC 0. One compiler contains all targets, `--target` picks one at run time, the output has the same bytes from every host. Numbers: EXPERIMENTS 30.
[M] measured, [I] inferred, not tried. Both new targets exist as prototypes on branch `targets-design` and pass the tests; "State" says what is missing.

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
  Now 8 names are listed in `elf.rs`. To do: the full table (name, file, version for glibc 2.17), made by a script from glibc's lists; `libpthread.so.0` and `libdl.so.2` for what lived there; weak names without version.
- An unknown `extern` name fails at start ("undefined symbol"), as on macOS.

### Wasm
Memory: stack 1 MiB first, so that an overflow traps instead of writing over data; then data, zeros, heap. Index 0 of the table is no fn, so a null fn pointer traps.

`wasmrt.rs` is appended to the program's source and compiled with it: `putchar`, `puts`, `write`, `exit`, `malloc`, `free`, `calloc`, `realloc`, `abs`, `strlen` on `fd_write` and `proc_exit`. Only what is called is kept. It costs a small program under 0.1 ms
[M]. Names we do not have become imports from `env`, and the module does not start under wasmtime. With the real std (which calls WASI itself) only the allocator is needed.

wasm32-unknown-unknown: exports `main` and `memory`; every `extern` is an import from `env`; a panic is `unreachable`.

rustc differs: a panic in its wasm ends in a trap, exit code 134, and what stdout still held is lost. We flush and exit with 101.

### C ABI: wrong on all targets, also on main
Aggregates by value to or from `extern "C"` fns go by our convention. `ldiv` returns garbage on arm64 with today's main, without an error [M]. Scalars and pointers are right. The rules differ per target (>16 bytes: by reference on arm64, on the stack on
x86-64; wasm: always by reference, except structs of one scalar). Until each target classifies them, **reject** aggregates in `extern` signatures. Variadic calls, once there: arm64 macOS passes them on the stack, x86-64 wants `al` set.

## 5. State of the prototypes
| | x86_64-unknown-linux-gnu | wasm32-wasip1 | wasm32-unknown-unknown |
|---|---|---|---|
| `tests/run*`, `tests/panic` (178) | all | 175; the others are invalid for 32 bits | 168 with a `putchar` from the test, the rest need more of libc |
| minigen fuzz | 2,100 ok, 1 bug found and fixed | 1,400 ok | not run |
| dropfuzz, macrofuzz | 609 + 621 ok | 609 + 621 ok | not run |
| `reject*`, `spec*` | same messages as arm64 | same | not run |
| Same bytes from both hosts, `-j` 1, 2, 5, 8 | yes | yes | yes |
| race, 40 s | 0 of 2,563 | 0 of 2,315 | not run |

The three invalid ones: `08_mul_usize` and `02_supervisor` are rejected by rustc for wasm; `13_calls_abi` declares `labs` with `i64`, but C's `long` has 32 bits there.

Quality of the code against `rustc -C opt-level=0`, same checks on: x86-64 1.2 to 6 times as fast on three programs, 5-15% slower on the fourth (`list`); wasm 1.1 to 6 times as fast. rustc's machine code is 2.5 to 3.4 times ours in size.
`list` was 40% slower at first: structs copied 16 bytes at a time right after being written in smaller pieces, which the store buffer cannot forward. Up to 32 bytes now go 8 at a time (+4-7% output).

Fit to merge after a review: `target.rs`, `cg.rs`/`arm64.rs`, `link.rs`, `x64.rs`, `cfg`, the tools. Prototype: the version list and `NOPIE` in `elf.rs`; the heap in `wasmrt.rs` (a simple free list); `wasm.rs` works but is written in one go and wants a second reading.

## 6. Testing
One script per question; all take a target:
- `tests/target.sh COMPILER TARGET FILES..`: output and exit code against rustc for the same target. The oracle's results are kept in `target/oracle`, so rustc runs once per program. `minigen --ptr32` writes programs whose constants fit 32 bits.
- `dropfuzz.py`, `macrofuzz.py`, `race.py`: `--target` (`-t`).
- `tests/reject.sh` needs no target: the front end is the same code. Exception: limits of `usize`.

| | Mac | leaf |
|---|---|---|
| arm64 | runs | bytes only |
| x86-64 | bytes only | runs |
| wasm | runs (wasmtime) | runs |

So: `check.sh` on either machine runs its own target and wasm (2 s on the Mac for 178 programs once rustc's results are cached [M]), and prints one hash per target over all outputs for all `-j`. `leaf.sh` runs the other half and compares the hashes. There is no emulation on either machine.
Oracle traps: rustc's programs abort on a panic, and glibc and wasi-libc then lose buffered output (macOS does not). On Linux run them under `stdbuf -o0`; on wasm compare only up to there.
CI rule: a feature is done when `target.sh` passes for all three.

## 7. Plan
Each step can be merged alone. Always: arm64 output identical to before (`same`: 763 files), arm64 at most 1% slower, PGO against PGO.

| # | Step | From | Check | Cost for arm64 |
|---|---|---|---|---|
| 1 | Target description, `pw`/`pk` in the front end, split into `cg.rs` + `arm64.rs`, `link.rs`; cfgs from the target | branch, as it is | identical output, `check.sh` | 0.0-0.2% instructions |
| 2 | x86-64 and ELF | `x64.rs`, `elf.rs`; remove `NOPIE` | `target.sh`, fuzzers on leaf | text +20% with 5 and 6 |
| 3 | Tools: `target.sh`, `--ptr32`, `--target`, `pgo.sh --targets`; both hosts in `check.sh` and `leaf.sh` | the tools are there, the two scripts are not changed yet | itself | 0 |
| 4 | Aggregates in `extern "C"`: reject, later classify per target | new | `ldiv`, `div`, a C file with structs of 1-40 bytes on leaf | 0 |
| 5 | wasm generator and module writer | `wasm.rs`, `wasmlink.rs`, after a second reading | as 2, and `wasm-tools validate` on `m1` | see 2 |
| 6 | wasm runtime | `wasmrt.rs` with a better heap | tests that allocate a lot | 0 |
| 7 | glibc's version table | script and generated table | bound addresses as in EXPERIMENTS 30 | 0 |
| 8 | HRET, `max_args` in the IR | new | identical output | 0 |

1 first and soon: it touches `cg.rs`, `fx.rs` and `glob.rs`, where others work too. The front end's part is small: 48 lines added and 38 removed in `fx.rs`, `glob.rs` and `main.rs`, plus `cfg.rs` and `clo.rs`. Later, by need: short forward jumps, minimal LEBs, panic messages.

**Panic messages** will touch all generators: one shared trap per fn does not know where it came from. Each site needs a number: a call per site on arm64 and x86-64 (the return address tells), a constant and a longer branch on wasm [I].

## 8. Risks
- Atomics, threads and thread locals of x86-64 (TLS model in PIE) and wasm are not touched.
- Unwinding: none on any target. `panic=unwind` on Linux needs `.eh_frame` and libgcc_s.
- wasmtime needs 1.35 s of CPU time (84 ms on all cores of leaf) for k100, 50 times what we need to make it [M]. Edit-and-run speed on wasm depends on the engine more than on us.
- Only glibc 2.39 was tried. The 2.17 floor is a claim until a run on an old system.
- Compiling for wasm takes 16-21% longer than for arm64 (14-17% at `-j 8`), more than SPEC's 5% for features; that limit is about arm64. The rest is in the generator's main loop.
