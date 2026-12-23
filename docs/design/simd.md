# SIMD types, `core::arch` and inline assembly

Goal: compile the real `core_arch` (stdarch in rust-src) as it stands, not an `arm_neon` of our own. Programs that use none of it pay nothing.

## What there is [counted 2026-12-23 over rust-src of 1.100.1 and one version of each of the crates in the local registry]
| | fns in core_arch | with `simd_*` | with a name of LLVM's | different `simd_*` / LLVM names |
|---|---|---|---|---|
| arm64 | 10,754 | 1,464 | 2,850 | 37 / 838 in 173 families (`llvm.aarch64.neon.sqadd.v8i16` is one of a family) |
| x86-64 | 6,339 | 3,029 | 1,912 | 45 / 1,110 |
| wasm32 | 294 | 193 | 50 | 31 / 50 |

The rest call each other, load through pointers or transmute. LLVM's names are declared as `extern "llvm-intrinsic"` fns with a `link_name`; `extern "unadjusted"` is the old spelling.

| Used by | crates | intrinsics | `simd_*` | LLVM names |
|---|---|---|---|---|
| the nine crates, arm64 (memchr, base64, bytecount, simdutf8, zlib-rs, zmij, str_indices; simd-adler32 and zeroize name more) | 7 | 90 | 17 | 22, of these 9 on arm64 only, the others are the same for 32 bits |
| the nine, x86-64 | 8 | 121 | 19 | 18, of these 9 without AVX |
| the nine, wasm | 5 | 13 | 9 | 2 |
| the whole registry | 21, 44, 14 | 240, 327, 151 | 21, 24, 28 | 57, 56, 32 |

The first try, core with core_arch in it and our compiler as it was, stopped at three things only: the ABI `llvm-intrinsic` (1,553 items), `rustc_legacy_const_generics` (1,136), `repr(simd)` (3). Everything else in it is ordinary Rust.

## Types
`#[repr(simd)] struct V([T; N])`, one field, an array of numbers or pointers; E0075, E0076, E0077 as rustc. Size: that of the array, rounded up to a power of two. Alignment: the size.
**A vector is an aggregate**: it lives in memory, and travels between our fns by address, as every struct of more than 16 bytes; rustc's own ABI passes vectors by reference too. So nothing in the
type checker, in moves, in drops, in layouts of others, or in the three backends changes. What it costs: a load and a store around each operation. Registers for them can come with the pass that splits structs (HANDOVER, optimiser, item 3).
For `extern "C"`: arm64 v0 to v7, x86-64 xmm; no crate we have does it. An error, "unsupported", until one does.

## Operations
Three layers. Each works without the next.
1. **Bodies in Rust** (core/src/lib/simd.rs), by lanes, for each `simd_*` that the real core only declares, as lib/intrins.rs has them for the other intrinsics. They hold for all targets, for all types and in constants. Slow, and right.
2. **`op::VEC`**, one instruction of the IR: operands are addresses of vectors or scalars, the result goes to an address or is a scalar. It names a line of a table; the line has the machine's code with
   registers that are always the same (arm64: operands in v0, v1, v2, .. in their order, result in v0; scalars for general registers in x16 and x17). The backend loads, copies the code word, stores. So a new operation is a line in a table and
   no code. Vectors larger than a register are done in pieces, if the operation goes lane by lane.
   The tables are made by tools/simdtab.py: it writes assembly for each name, lets the system's assembler make the words and prints the table. The tool runs on a developer's machine only.
3. **Calls of small fns of core_arch** become their instruction at once: `vaddq_u8(a, b)` is a call of a fn whose body is one `VEC` on its parameters. That is for the inliner.

`simd_shuffle` has its lanes as a constant, which may depend on the instance (`vextq_u8::<N>`). The instruction names the constant; the backend evaluates it for the instance, as `FILL` does already, puts it into read-only data as bytes and makes a table lookup (`tbl`, `pshufb`, `i8x16.shuffle`).

LLVM's names have no bodies in Rust but where an operand is a constant of the instance (shifts by `N`, lanes of `ld2lane`) or where the processor has nothing. A name that neither the table nor lib/simd.rs has is an error where code is made for a call of it
("unsupported: `llvm.aarch64...`"), not where it is declared: so core_arch compiles whole, and only who uses such a one sees it.

## `#[target_feature]`
- Names must be known for the target (E0658 for unstable ones). `+` what a feature implies (`avx2`: `avx`, `sse4.2`, ..).
- A safe fn with features may be called without `unsafe` from fns that have at least the same (E0133 otherwise), also from closures in these; it is no `Fn` and turns into an `unsafe fn` pointer only. Not on `main`, nor on methods of safe traits.
- `-C target-feature=+x,-y` and `target-cpu` set what `cfg(target_feature)` says. The code we make does not depend on them: a `VEC` may be of any extension, as its fn says who may call it.
- `is_aarch64_feature_detected!` and `is_x86_feature_detected!` are macros of `std_detect` and come with the real std: `sysctlbyname`, `getauxval`, or `cpuid`, which is `asm!`.

## Cost for programs without
Nothing new per token or per fn: attributes and ABIs are looked at where the parser already has a slow path. `core::arch` is 44% of the text of core on x86-64, so it must not be in the image that all map: it is an image of its own that is read when a path
names `core::arch` (design of precompiled.md; until then a module that is left out unless the program's text has the word `arch`).

## Assembly
[Counted] In the registry 13 crates have `asm!` for arm64 and 16 for x86-64; with 50 and 60 different mnemonics, nearly each in one or two crates. Most: `mrs`, `svc`, `mov`, `isb`; `mov`, `xchg`, `syscall`, `cpuid`. `global_asm!`: 1 crate, `naked_asm!`: 2 (wasmtime's fibers).
Three of our crates that fail: constant_time_eq (7 mnemonics), portable-atomic (13), zmij_ecma (none: its text is a comment, `/*{0}*/`). In std: `asm!` for x86 in `std_detect` (`cpuid`, `xgetbv`), core's `hint` and compiler-builtins; on arm64 Mac nothing that is compiled.

| | An assembler of our own | The system's `as` |
|---|---|---|
| Works without tools installed, for all targets from one binary | yes, the rule of this project | no; not for other targets |
| Time | nothing | 10 to 30 ms per run [G] |
| Reads everything | what is in its table: an error for the rest | yes |
| Work | encodings: about 100 mnemonics for all crates above | reading objects back, relocations |

**Decision: our own, small**, by tables (mnemonic, form of operands, code word), which grows with the crates; the same operands of registers as `VEC`. `as` behind an option only if a program turns up that needs it.
- `asm!`: operands `in`, `out`, `lateout`, `inout`, `inlateout`, `const`, `sym`, `label`, `clobber_abi`, `options`, named and by number, with modifiers (`{0:w}`, `{0:x}`, `{0:e}`). The front end chooses registers: explicit ones first, for the others what is free of
  the registers that a call may change. For the code around it is a call: it changes all of these registers and memory. Registers that a call keeps and the assembly names are saved around it.
- The text is made of the template at compile time, per instance (`const` operands), and assembled there. Labels are local (`2:`, `2b`). Directives: `.p2align`, `.byte`, `.4byte`, `.inst`, `.cfi_*` (ignored).
- `naked_asm!`: a fn whose body is the text and nothing else. `global_asm!`: needs symbols and sections, after the others; not in any of the failing crates.
- wasm: `asm!` is unstable there (E0658). Nothing.

## Order
1. (language) `repr(simd)`, the two ABIs, `rustc_legacy_const_generics`, bodies of `simd_*`. Test: core_arch compiles as a part of the real core.
2. (arm64) `VEC` with the table for the names in use, then for all 173 families that are not of 32 bits. Test: each intrinsic with random operands against rustc.
3. `target_feature` with its errors.
4. `asm!` on arm64. 5. x86-64: `VEC`, `asm!`. 6. wasm: `VEC`. 7. AVX: a VEX or EVEX prefix in the table, alignment 32 and 64.
