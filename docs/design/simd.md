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
type checker, in moves, in drops, in layouts of others, or in the three backends changes. What it costs: a load and a store around each operation. Registers come last, see below.
For `extern "C"`: arm64 v0 to v7, x86-64 xmm; no crate we have does it. By value an error, "unsupported", until one does.

## Operations
Three layers. Each works without the next.
1. **Bodies in Rust** (core/src/lib/simd.rs), by lanes, for each `simd_*` that the real core only declares, as lib/intrins.rs has them for the other intrinsics. They hold for all targets, for all types and in constants. Slow, and right.
2. **Instructions**: a call whose callee has a line in a table (`SIMDC` in the `extra` of the call; `Emit::simd` in neon.rs and sse.rs). For all passes it stays a call that takes addresses, so none of them had to learn anything; the backend loads
   the operands, copies the code word and stores the result, instead of calling. A new operation is a line in a table and no code. neon.txt: registers that are always the same (operands in v0, v1, .., result in v0, scalars in x16 and x17), from
   tools/simdtab.py. sse.txt: from tools/simdtab_x86.py; several lines per name and type, the first whose needs are met wins. The needs are a level (SSE2, SSSE3, SSE4.1, SSE4.2, AVX, AVX2, and FMA) that the calling fn has by its `target_feature`
   and that travels with the call (`LEVEL`). Vectors larger than a register, or than the level has, go in pieces of 16 bytes if the operation goes lane by lane; what no line has goes to the bodies in Rust.
   The tools let the system's assembler make the words and run on a developer's machine only.
3. **Calls of small fns of core_arch** become their instruction at once: `vaddq_u8(a, b)` is a call of a fn whose body is one `VEC` on its parameters. That is for the inliner.

`simd_shuffle` has its lanes as a constant, which may depend on the instance (`vextq_u8::<N>`). The instruction names the constant; the backend evaluates it for the instance, as `FILL` does already, puts it into read-only data as bytes and makes a table lookup (`tbl`, `pshufb`, `i8x16.shuffle`).

### Registers (`vecs.rs`, switch `vectors`)
For the passes a vector stays an aggregate in memory. Just before code is made of a fn, locals of 16 bytes (x86-64: 32 too) whose address goes nowhere but into operations and copies get a vector register besides their place in the frame:
exact liveness over the finished IR, then colours by use, most used first; xmm8 to xmm15 and v16 to v31, less what floats have. Operations still work in the first registers, so there is a move before and after, which processors do for free.
What needs the value in memory (a part is read or written, no line in the table, `asm!`) gets it: written before, read again after. So no operation has to know of this. All these registers are lost in a call, so what lives on is saved around it, and who
lives over many calls and is used little stays in memory.
**AVX.** A fn that takes in the body of an AVX2 fn need not be allowed AVX itself: there may be `is_x86_feature_detected!` around it. The generic code of memchr and aho-corasick is the other way around: AVX all over and not a word of it in the attributes. So
attributes say nothing. A register of 32 bytes is only used where AVX was used already on every way there, or will be whatever comes (`points`). `vzeroupper` stands where a fn ends or calls, and where a way with AVX meets one without; not after each operation.
A `memcpy` of 32 bytes into or out of a vector (`_mm256_loadu_si256` is one) is a copy.
Found by tools/vecfuzz.py: many vectors at once against rustc, and a run that is told that there is no AVX, watched instruction by instruction.
[Measured 2026-12-27, 210 MB counted with AVX2 as memchr does it, cycles] 447 M before, 58 M now, rustc 38 M.

LLVM's names have no bodies in Rust but where an operand is a constant of the instance (shifts by `N`, lanes of `ld2lane`) or where the processor has nothing. A name that neither the table nor lib/simd.rs has is an error where code is made for a call of it
("unsupported: `llvm.aarch64...`"), not where it is declared: so core_arch compiles whole, and only who uses such a one sees it.

## `#[target_feature]`
- Names must be known for the target (E0658 for unstable ones). `+` what a feature implies (`avx2`: `avx`, `sse4.2`, ..).
- A safe fn with features may be called without `unsafe` from fns that have at least the same (E0133 otherwise), also from closures in these; it is no `Fn` and turns into an `unsafe fn` pointer only. Not on `main`, nor on methods of safe traits.
- `-C target-feature=+x,-y` and `target-cpu` set what `cfg(target_feature)` says, and which instructions ordinary code may have (`features::isa`, tests/cpus.py). A `VEC` may be of any extension, as its fn says who may call it.
- `is_aarch64_feature_detected!` and `is_x86_feature_detected!` are macros of `std_detect` and come with the real std: `sysctlbyname`, `getauxval`, or `cpuid`, which is `asm!`.

## Cost for programs without
Nothing new per token or per fn: attributes and ABIs are looked at where the parser already has a slow path. `core::arch` is in the image of core that all map: 85 MB instead of 60 on arm64, of which a program touches little.
[Measured, arm64, `println!` on the real std, -j 1] 0.3 of 18 ms more (reading the image, looking up names); LLVM's names are kept out of the list of symbols, or it would be 1.2 ms.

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

## State [2026-12-24]
Done: types, all of core_arch and of portable-simd (`core::simd`, without f16; 69 programs of its documentation and tests print what they do with rustc) on arm64 and x86-64 in the real core, NEON (3,658 fns compared with rustc), SSE to AVX2 with FMA, AES, SHA, PCLMULQDQ and BMI (851 fns) and F16C (tests/run_linux/f16c.rs), `target_feature`, `asm!`. The real std has hashbrown's groups of NEON or SSE2 and `is_*_feature_detected!`. `--std real` has all of it: tools/stdpatch.py also takes what is changed in core_arch, core_simd and std_float into `lib/std.patch`.
Tests: tools/neontest.py (each NEON fn with random operands), tools/asmtest.py (our assembler against clang's, line by line), tools/layfuzz.py --simd (vectors in all sorts of types), tests/run_surface/{repr_simd,asm_*,target_features}.rs.
`global_asm!`: a fn for each name of `.globl`. The first has the code of the text, the others jump into that (x86-64; on arm64 each has all of it).
Sections (`asm::sections`): what `.pushsection` puts into one that is loaded becomes a static, for an `extern` one of the same name. Notes for tools are left out: SystemTap does not see the probes of `usdt`.
wasm: `core::arch::wasm32` with simd128 and relaxed-simd, without atomics, and `core::simd`; v128.rs makes the instructions (273 fns compared with rustc by `tools/neontest.py -w`). What has 32 bytes there (the narrowing ones, wide `Simd`) is the Rust of lib/simd.rs.
AVX-512: 4,123 fns compared with rustc (`tools/simdfuzz.py --avx512`, on a machine that has it), all that are stable but VP2INTERSECT. Gathers, scatters, compress, expand and masked loads and stores have programs of their own (tools/gathertest.py), at the edge of memory that cannot be touched; simdfuzz.py runs them each time. avx512.txt, from tools/simdtab_avx512.py, has LLVM's names and `simd_*` with 64 bytes; it is read only by a compilation that asks for one of them. Comparisons go through a vector, as `simd_eq` has one as its result. The assembler: asm_avx.rs. To do: AVX512-FP16 and BF16, VP2INTERSECT in a test, AVX-VNNI and its kin, SHA-512, SM3, SM4 and Key Locker (they compile, and are an error where they are called; `is_x86_feature_detected!` says no to them, so that programs take their other way: `NO_CODE` in tools/realcore.py); `label` in `asm!`, symbols in `global_asm!`; f16 in portable-simd and in NEON.
