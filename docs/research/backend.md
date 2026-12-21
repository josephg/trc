# Fast compiler backends: what to copy, what to avoid

Labels: **[M]** measured here (M1 Pro, macOS 27.0.1, light background load), **[P]** published by the authors,
**[S]** read in source, **[I]** my inference. Paths are relative to `/Users/seph/src/derust/reference/`.
Revisions: tpde 0f48fc6, tcc-backend 3d75aa8, qbe d62b154, wasmtime e7a5185, regalloc2 aa0144f, cpython-jit c42b8e7,
luajit b82d612, v8-liftoff 0811b5a, go-backend 01ca181, zig-backend 18ce961, sold 5957792, wild a09bac8, mold d6bfa5c.
Not studied: DMD, Vox, and mold's ELF code. TPDE abbreviations: `CB` = `tpde/tpde/include/tpde/CompilerBase.hpp`,
`AN` = `.../Analyzer.hpp`, `A64` = `.../arm64/CompilerA64.hpp`; `LC` = `tpde/tpde-llvm/src/arm64/LLVMCompilerArm64.cpp`.

## 0. Conclusions

1. **Use one compact per-function IR, one cheap analysis, then one combined isel + regalloc + encode pass** that writes
   `u32` words straight into the output buffer. No machine IR, no separate allocator, no assembler, no object file.
2. **Direction of that pass is the main open experiment.** Forward (TPDE, Liftoff) versus backward (LuaJIT, Zig aarch64).
   Backward gets dead-code elimination, operand fusion and register hints without lookahead. See section 3.
3. **Write the Mach-O image directly.** A working generator is in `macho_demo/macho_demo.rs`. Building and writing a
   small executable costs about 0.1 ms; `ld` alone takes about 30 ms on a hello-world [M].
4. **The OS, not the compiler, dominates edit-run time.** The first run of a never-seen executable on a new inode
   costs **~240 ms** here, versus 1.6 ms once assessed [M]. Section 6 has the options and their caveats.
5. Signature hashing is not a bottleneck if done well: 3.2 ms for 10 MB on one core, 0.7 ms on eight [M].

## 1. Published numbers (none reproduced here)

| System | Compile speed | Code quality | Source |
|---|---|---|---|
| TPDE-LLVM vs LLVM -O0, unoptimised IR | 12.15x (x86-64), 18.96x (Apple M1, Linux) faster | run time within ±9% on x86-64; .text +43% / +49% | arXiv 2505.22610 |
| TPDE-LLVM vs LLVM -O1, optimised IR | ~80-86x faster | 1.54x / 1.77x slower | same |
| Copy-and-patch LLVM backend (x86-64) | ~18.6x faster than -O0 | 2.38x slower than -O0, code 4.44x larger | same, as a baseline |
| TPDE vs Cranelift / Cranelift fast RA / Winch | 4.27x / 2.68x faster / 1.74x slower | 1.64x slower / 1.31x faster / 1.14x faster | same |
| Copy-and-patch Wasm vs Liftoff | 4.9-6.5x faster | 39-63% faster code | arXiv 2011.13127 |
| Copy-and-patch, large modules | >300 MB machine code/s, one CPU | | same |

- Inside TPDE-LLVM codegen is 49% of time, LLVM-specific preparation 14%, analysis 12% [P].
- With TPDE in Clang, the backend falls from 15% to 2% of total time, only a 17% end-to-end win [P]. **Lesson [I]: once the
  backend is single-pass, IR construction, monomorphisation and I/O matter more than further backend tuning.**
- In the Wasm case ~37% of time was translating Wasm to CLIF [P]. An IR that must be translated costs as much as codegen.
- Paper figures were extracted by a summarising fetch tool; recheck the PDF before quoting them publicly.

## 2. How TPDE works

**Analysis (`AN`)**
- Reverse post-order with an explicit stack; successors sorted by original order (`AN:404-552`).
- Loop forest by Wei et al., with a restart for irreducible graphs (`AN:556-734`). Blocks are laid out so each loop is
  contiguous (`AN:367-398`), which is what makes interval liveness valid.
- Liveness is **one `[first_block, last_block]` range plus a use count per value** (`AN:63-77`). Uses outside the
  definition's loop extend the range over the whole loop (`AN:813-831`). No bitsets, no fixpoint.
- An epoch counter avoids clearing the table per function (`AN:80-84`, `AN:745-749`).

**Value state**
- 16 bytes for a single-part value: frame offset, remaining references, 16-bit part descriptor
  (`.../ValueAssignment.hpp`). i128 and fat pointers are multi-part values. Arbitrary part counts cost 1-3% compile time
  according to a source comment there.
- The use count hits zero -> register and slot are freed. Values live to the end of a loop go on a per-block delayed-free list
  (`CB:1063-1072`, `CB:2508-2515`).

**Register allocation during codegen**
- Take a free register, otherwise evict by score: rematerialisable stack address first, then already-spilled, then live range,
  then fewest remaining uses (`CB:1413-1485`). The paper describes round-robin; the current code differs.
- Spills are lazy: the store happens on eviction or at a branch, once per value (`CB:1514-1522`).
- **No register state is saved per block.** Before a branch, live non-fixed values are spilled unless the only successor is the
  fall-through with one predecessor (`CB:1590-1697`). The comment gives the reason: 256 bytes/block plus shuffle logic.
- **Fixed registers** repair the loop damage: a single-part value live past its block gets a register for its whole life,
  if the quota is not needed by child loops (`CB:954-997`). Non-leaf functions use callee-saved registers; leaf
  functions try caller-saved first (`A64:1530-1543`).
- Phi moves go to the slot or the fixed register, with cycle breaking (`CB:1923-2180`).

**Branches and frame**
- Critical edges: inverted branch over the phi moves (`CB:1724-1740`). Fall-through is chosen at emission (`CB:1756-1781`).
- Forward fixups are patched at function end. Veneer space is reserved only when an unresolved short branch could go
  out of range (`tpde/tpde/src/arm64/FunctionWriterA64.cpp:32-122`).
- Prologue space is reserved, then written once clobbered registers and frame size are known (`A64:866-960`).

**Fusion.** Forward lookahead only: `icmp` checks whether the next instruction is its branch or extension, emits `cmp+b.cond`
or `cbz`, and marks the consumer fused (`LC:328-345`, `LC:395-474`); the driver skips it (`CB:2479`). Addresses are
carried as an unmaterialised `base + index*scale + disp` (`.../GenericValuePart.hpp:15-60`).

## 3. Choosing the core design

| Design | Passes over code | Strength | Weakness |
|---|---|---|---|
| **AST -> value stack** (TCC, Liftoff, Winch) | 1 | no IR memory; constants and flags stay lazy | sees no future uses; optimisation needs an IR anyway; hard to add drops/unwinding |
| **IR + forward pass** (TPDE) | 2 | robust CFGs, known published results | needs use counts and lookahead; spills at joins |
| **IR + backward pass** (LuaJIT, Zig) | 1-2 | DCE, fusion, hints for free | loops and joins are harder; code is produced in reverse |
| **Full pipeline** (QBE, Go, Cranelift) | many | better code | several times slower |

Evidence:
- TCC keeps operands as `SValue`s that may be constant, lvalue, register or `VT_CMP` flags (`tcc-backend/tccgen.c:1024-1063`).
  `get_reg` scans the stack and spills the oldest (`tccgen.c:1486-1523`). Constants fold in `gen_opic`
  (`tccgen.c:2359`), immediates are chosen in `tcc-backend/arm64-gen.c:1725-1800`. Locals live in memory. On arm64 a condition
  becomes `cbz .+8; b target` (`arm64-gen.c:1677-1709`), avoiding short-branch relocation at one extra instruction.
- Liftoff packs a slot into 8 bytes: stack, register or 32-bit constant (`v8-liftoff/src/wasm/baseline/liftoff-varstate.h`).
  It holds one pending compare to fuse with a branch (`liftoff-compiler.cc:2583-2595`, `:3195`), and copies the
  cache state at joins (`liftoff-assembler.cc:83-271`).
- **Liftoff has since added loop hints:** a pre-pass mask of locals read in loops keeps them in registers, for functions whose
  loops contain no calls, reserving 60% of GPRs for temporaries (`liftoff-compiler.cc:1990-2016`). Independent support
  for TPDE's conclusion that loop locals are the one thing a one-pass allocator must handle specially.
- Zig's new aarch64 backend walks each body **backwards** (`zig-backend/src/codegen/aarch64/Select.zig:899-935`), allocates on
  first-seen use (`:11524-11560`, `:11632`), stores already-encoded instruction words, and writes the body
  reversed between prologue and epilogue (`.../aarch64/Mir.zig:78-89`). It has a separate `analyze` for loop liveness (`Select.zig:127`).
- LuaJIT assembles in linear backward order, and an unused pure instruction is skipped in one `if`
  (`luajit/src/lj_asm.c:2565-2574`). Encoders write `*--as->mcp` (`luajit/src/lj_emit_arm64.h:84-119`).
- Cranelift also lowers backward and only emits demanded pure values (`wasmtime/cranelift/codegen/src/machinst/lower.rs:836-850`), and regalloc2's
  fast allocator is a single reverse scan (`regalloc2/src/fastalloc/mod.rs:1531-1564`), but over a separate VCode.
- QBE makes ~20 passes and prints text assembly (`qbe/main.c:54-105`, `qbe/arm64/emit.c`). Good size reference, wrong speed model.

**Recommendation [I].** Prototype both forward and backward over the *same* IR, since the encoder, ABI code and linker are shared.
Compare compile time per IR instruction, code size and run time on loop-heavy and call-heavy programs.

IR shape [I]: `u32` indices into dense arrays; 8-16 byte instructions; blocks contiguous; use counts maintained by the builder;
mutable locals kept as numbered *slots*, not SSA phis. Non-address-taken scalar locals can live in registers without building
SSA. For reference, QBE instructions are 20 bytes in this layout, with 32-bit tagged operands (`qbe/all.h:71-74`, `:198-203`). Because
Rust control flow is structured, loop nesting can be recorded during lowering, removing TPDE's RPO and loop
passes in the common case. MIR-style drop flags and `break` with value still produce reducible graphs.

## 4. Ranked techniques

Payoff is relative to a naive "every value in a stack slot" one-pass backend. Payoffs are [I] unless marked.

| # | Technique | Evidence | Payoff | Cost | Full-Rust risk |
|---|---|---|---|---|---|
| 1 | Combined isel/RA/encode, no machine IR | TPDE; Zig stores encoded words | largest compile-time win | moderate; one file per target | low |
| 2 | In-process Mach-O writer | `macho_demo` | removes ~30 ms `ld` [M] | done as a demo | medium: C libs, frameworks need a real linker |
| 3 | Scalar locals in registers, chosen by loop-weighted use count | TPDE fixed regs, Liftoff loop hints | large run-time win; fewer loads/stores to emit | small | low; must respect address-taken and unwind paths |
| 4 | Lazy values: const, flags, `base+idx*scale+disp`, stack address | TCC, Liftoff, TPDE `Expr` | fewer instructions, so faster *and* better | small | low |
| 5 | Compare+branch, `cbz/tbz`, immediate forms, `madd`, shifted operands | `LC:395-425`; `luajit/src/lj_asm_arm64.h:228-377` | same | small | low |
| 6 | Fold constants and drop dead branches while building IR | `tccgen.c:2359`; Go/Cranelift do it as passes | avoids later work | small | low; `cfg!`, `size_of`, const generics benefit most |
| 7 | Inline trivial functions at IR build | none measured here | Rust-specific: `Deref`, `Index`, `Iterator::next`, `Option` helpers | medium: needs callee IR first | **positive**: std is built from tiny generics |
| 8 | Parallel codegen per function, longest first | `go-backend/src/cmd/compile/internal/gc/compile.go:131-193` | near-linear until merge | low if IR is per-function | low |
| 9 | Deduplicate identical monomorphised bodies by IR hash *before* codegen | none measured | potentially large on generic-heavy code | medium | function-pointer identity is not guaranteed in Rust, so allowed |
| 10 | Bitmask register file, lowest-bit pick | `CB:1413-1430` | small | trivial | low |
| 11 | Epoch-stamped side tables, bump arenas reset per function | `AN:80-84` | avoids clearing/malloc | trivial | low |
| 12 | Capacity check once per IR instruction, then unchecked writes | 0.24 vs 0.65 ns/instr [M] | small in absolute terms | trivial | none |
| 13 | Copy-and-patch stencils | section 5 | not worth it for arithmetic | high build complexity | poor fit |

Notes
- **#3 allocator.** Score = sum over uses of 8^loop_depth. Assign the top locals to x19-x28 / d8-d15 in non-leaf functions and
  to caller-saved registers in leaf functions; break ties by first use. Weights accumulate while the IR is built, so
  this needs no liveness [I]. Upgrade: let two locals share a register if their block ranges are disjoint.
- **#3 cost.** Each callee-saved pair costs one `stp` and one `ldp` per return, so require at least ~3 weighted uses [I].
- **#4/#5 soundness.** Deferring a load past a store is invalid. Cranelift uses "colours" that change at each side effect
  (`lower.rs:37-40`). A single memory-epoch counter is enough: a deferred load is valid only in its own epoch.
- **#5 pitfall.** Fusing `cbz` when phi moves overwrite the tested register is wrong; TPDE copies the register first (`LC:399-412`).
- **#7 order.** Lower callees before callers where the call graph allows, and mark functions of at most ~8 IR ops with no loops as inlinable.
- **Overflow and bounds checks.** Emit `adds; b.vs cold` and `cmp; b.hs cold` with cold panic calls after the function body. One
  shared cold block per panic kind and source location keeps the hot path short [I].
- **Go's allocator** (greedy linear scan, spills the farthest next use, shuffles at merge edges;
  `go-backend/src/cmd/compile/internal/ssa/regalloc.go:7-25`) is the model for an optional better tier, not the default.

## 5. arm64 encoding, and copy-and-patch

- **Encoding is almost free.** ORing operands into a base word and appending it: 0.65 ns with `Vec::push`, 0.24 ns after a batched
  `reserve`; writing backward into a fixed slice with bounds checks: 0.70 ns [M, synthetic loop, no selection logic]. At 1 million
  instructions that is under 1 ms. Time goes to IR traversal, value state and cache misses.
- **Copy-and-patch gains little on AArch64 for AOT [I].** A 4-word stencil with two patches cost 0.25 ns/word, the same as encoding [M].
  Stencils exist to avoid variable-length encoding and to reuse a C compiler's selection. Here they would fix register
  assignment or multiply variants (98,831 stencils, 17.5 MB in the paper's high-level-language library [P]), and they need LLVM at
  build time (`cpython-jit/Tools/jit/README.md`). CPython's patchers show the field work is the same as encoding
  (`cpython-jit/Python/jit.c:334-459`).
- **Where stencils do fit [I]:** fixed multi-instruction runtime sequences: memcpy of N bytes, u128 mul/div, atomics, panic paths.
- **Branches.** Ranges: `tbz` ±32 KB, `b.cond`/`cbz` ±1 MB, `b`/`bl` ±128 MB. Avoid `tbz` in functions that could exceed 32 KB
  (estimate from IR count); above 1 MB use the inverted-branch-plus-`b` form for the whole function. No veneer machinery [I].
- **Forward branch patching.** Chain unresolved branches through their own offset field, as TCC does (`arm64-gen.c:1640-1652`), or keep
  a per-function fixup vector as TPDE does. The backward pass needs fixups only for loop back edges.
- **Constants.** `movz/movn/movk` up to 2 instructions, bitmask immediate via `orr`, `fmov` immediate for floats, otherwise a literal
  (`A64:1428-1502`; LuaJIT also derives constants from live registers, `luajit/src/lj_emit_arm64.h:181-258`).
- **Addresses.** `adrp+add` always, or `adr` / `ldr literal` when the image is under 1 MB: one instruction instead of two, and
  the layout decision is safe if made from an upper bound on image size [I].
- **Cross-function calls.** Each worker emits into its own buffer with a `(offset, symbol)` list; `bl` is patched once buffers are placed.

## 6. Running the output: what macOS charges

First execution, 15 runs each, medians (`macho_demo exec`) [M]:

| Case | 33 KB file | 1 MB | 10 MB |
|---|---|---|---|
| New inode, never-seen contents | **239 ms** | 263 ms | 311 ms |
| New inode, contents seen before | 17 ms | 20 ms | 82 ms |
| **Overwrite an already-run file in place, new contents** | **1.7 ms** | 1.8 ms | 3.0 ms |
| Unchanged file | 1.6 ms | 1.5 ms | 1.5 ms |

- A clang-linked binary paid the same (~250 ms), so this is not specific to our writer. `dlopen` of a new dylib also paid
  ~235 ms, and `clonefile` of an approved binary plus a patch paid ~240 ms [M].
- The likely cause is first-launch malware assessment (XProtect/syspolicyd); I did not trace it. Nethercote reports the
  same effect for Rust build scripts, and the rustc UI suite dropping from 9m42s to 3m33s once exempted [P].
- `MAP_JIT` avoids it: map 1 MB, fill, flush the instruction cache and call took 0.6-1.1 ms [M].

**In-place overwriting is safer than its reputation, but has a hard failure mode [M].**

| Action | Result on 27.0.1 |
|---|---|
| `pwrite`/`O_TRUNC` over a file that ran and exited, 200 alternating rewrites, two sizes | always ran correctly |
| `pwrite` while an old instance is **still running** | write succeeds, old instance survived, **new runs get SIGKILL, permanently for that inode** |
| `MAP_SHARED` writes without `msync(MS_INVALIDATE)`, new or old inode | SIGKILL |
| `MAP_SHARED` then `msync(MS_INVALIDATE)` | runs |

Zig, wild and mold all avoid in-place updates or call `msync` for this reason (`zig-backend/src/link/MachO.zig:3495-3509`,
`wild/libwild/src/macho.rs:1267-1274`, `sold/macho/output-chunks.cc:1471-1484`).

Options, in the order I would offer them:
1. **Document the supported exemption**: add the terminal under System Settings > Privacy & Security > Developer Tools. It
   relaxes a security check for everything that terminal runs, so it is the user's choice. The compiler should not
   change it. I did not test it on this machine.
2. **`derust run` / `derust test` in process through `MAP_JIT`.** No file, no signature, no assessment. Same machine code; only relocation
   differs. Test isolation then needs `fork`, which is limited after threads start.
3. **In-place overwrite, opt-in.** It is fast because the OS does not re-assess the inode. That is undocumented, sidesteps
   a check the OS would otherwise make, and may change. It also needs a guard for running instances: no error
   is returned, and `proc_listpidspath` took ~91-340 ms [M]. The default should be unlink + create.

## 7. File output costs

Medians, 21 runs, APFS, warm cache (`macho_demo bench`) [M]:

| Strategy | 33 KB | 10 MB |
|---|---|---|
| create + write, no old file | 61 us | 1.4 ms |
| unlink + create + one `write` (recommended default) | 95 us | 2.4 ms |
| overwrite in place with `pwrite` | 26 us | 1.4 ms |
| `O_TRUNC` + write | 50 us | 2.3 ms |
| unlink + create + `ftruncate` + mmap + copy | 96 us | 2.8 ms |
| same + `msync(MS_INVALIDATE)` | 119 us | 3.8 ms |
| temp file + rename | 136 us | 1.6 ms |
| `clonefile` + patch 3 regions + rename | 224 us | 0.45 ms |

- **Build the image in memory and issue one `write`.** mmap is slower here and adds the SIGKILL trap. The 10 MB numbers were noisy
  between runs (the unlink case ranged 2.3-5.6 ms), so treat differences under 2x as ties.
- **Incremental patching** by `clonefile` only pays above roughly 1-2 MB, and needs function slots with padding. Zig's design is the
  reference (`zig-backend/src/link/MappedFile.zig`). Defer it: at these speeds full rewrites are cheap [I].
- mold reuses the old file because overwriting is faster on Linux (`sold/common/output-file-unix.h:27-41`). Do not copy that for macOS.

**Hashing** (10 MB, medians) [M]:

| Implementation | 1 thread | 2 | 4 | 8 |
|---|---|---|---|---|
| Naive SHA2-intrinsics loop, one page at a time | 7.3 ms | 3.8 | 2.0 | 1.4 |
| **Unrolled, two pages interleaved** | **3.2 ms** | 1.7 | 0.93 | 0.76 |
| CommonCrypto `CC_SHA256` | 4.3 ms | | | |

- Interleaving two pages on one core hides the round-instruction latency: ~3.1 GB/s, 1.3x CommonCrypto. The code is in `macho_demo.rs`.
- 4 KB and 16 KB pages hash at the same speed. 16 KB means a quarter of the slots, so a smaller signature to write.
- Threads hurt below ~100 KB (11 us serial vs ~55 us threaded at 33 KB). Use existing workers, not new threads.
- Better [I]: each codegen worker hashes the pages it fills completely while they are in cache, once relocations are applied.

## 8. Mach-O recipe (arm64, no linker)

Verified: the demo output prints through `putchar`, and `codesign -vv` reports it valid. It includes one import and one
internal pointer (a `{ptr,len}` pair, as `&'static str` needs). All fields are little-endian **except the signature, which is big-endian**.

### 8.1 What the OS required [M]

| Item | Result |
|---|---|
| `LC_CODE_SIGNATURE` missing | SIGKILL |
| Signature page size 2^12 or 2^14 | runs; 2^13, 2^15, 2^16 and 0 are SIGKILLed |
| CodeDirectory flags 0x20002 or 0x2 | both run |
| Hash type 2 (SHA-256); also 1 (SHA-1) and 3 (truncated) | all run; use 2 |
| `LC_UUID` missing | runs with SDK 11 or no `LC_BUILD_VERSION`; **dyld aborts when SDK is 27**. Always emit it |
| `LC_BUILD_VERSION` missing | runs; emit it anyway |
| `LC_SYMTAB` + `LC_DYSYMTAB`, all `section_64` records | optional to run; needed by debuggers and `nm` |
| `LC_DYLD_CHAINED_FIXUPS` or `LC_DYLD_INFO_ONLY` | either works, including with SDK 27 |

Not tested: omitting `__PAGEZERO`, `LC_LOAD_DYLINKER`, `LC_MAIN` or libSystem; older macOS versions; static (dyld-less) executables.

### 8.2 File layout of the demo (`P` = 0x4000)

| File offset | VM address | Contents |
|---|---|---|
| 0 | 0x1_0000_0000 | header (32), 13 load commands (824 = 0x338), zero pad to 0x360 |
| 0x360 | +0x360 | 15 code words, then a 3-word stub, then string bytes; zero pad to P |
| 0x4000 | +0x4000 | `__DATA_CONST`: got slot, `{ptr,len}`; zero pad to P |
| 0x8000 | +0x8000 | `__LINKEDIT`: fixups (96), symtab (32), indirect (8), strings (16), pad to 16 |
| 0x80A0 | +0x80A0 | signature (209 bytes), end of file at 33137 |

Rules: segment file offsets and VM addresses are multiples of P and congruent. `__TEXT` starts at file offset 0 and
covers the headers. `__LINKEDIT` is last, its `filesize` is exact and its `vmsize` rounded up. The signature is the last thing in it, 16-aligned.

### 8.3 Header and load commands

`mach_header_64`: `FEEDFACF, 0100000C (arm64), 0, 2 (MH_EXECUTE), ncmds, sizeofcmds, 00200085 (NOUNDEFS|DYLDLINK|TWOLEVEL|PIE), 0`.

| Command | cmd | size | Fields after `cmd, cmdsize` |
|---|---|---|---|
| `LC_SEGMENT_64` | 0x19 | 72+80n | name[16], vmaddr u64, vmsize u64, fileoff u64, filesize u64, maxprot, initprot, nsects, flags |
| `LC_DYLD_CHAINED_FIXUPS` | 0x80000034 | 16 | dataoff, datasize |
| `LC_LOAD_DYLINKER` | 0xE | 32 | 12, `"/usr/lib/dyld\0"`, 6 zero bytes |
| `LC_MAIN` | 0x80000028 | 24 | entryoff u64 (file offset of main), stacksize u64 = 0 |
| `LC_LOAD_DYLIB` | 0xC | 56 | 24, timestamp 2, current 0x10000, compat 0x10000, `"/usr/lib/libSystem.B.dylib\0"`, 5 zero bytes |
| `LC_SYMTAB` | 0x2 | 24 | symoff, nsyms, stroff, strsize |
| `LC_DYSYMTAB` | 0xB | 80 | ilocal, nlocal, iextdef, nextdef, iundef, nundef, 6 zeros, indirectoff, nindirect, 4 zeros |
| `LC_UUID` | 0x1B | 24 | 16 bytes |
| `LC_BUILD_VERSION` | 0x32 | 24 | platform 1, minos `major<<16`, sdk `major<<16`, ntools 0 |
| `LC_CODE_SIGNATURE` | 0x1D | 16 | dataoff, datasize |

Segments (prot: r=1, w=2, x=4): `__PAGEZERO` vm 0 size 0x100000000 prot 0; `__TEXT` prot 5; `__DATA_CONST` prot 3 with flags 0x10
(`SG_READ_ONLY`, dyld re-protects it after fixups); mutable statics go in a `__DATA` segment, prot 3, flags 0; `__LINKEDIT` prot 1.

`section_64` (80 bytes): sectname[16], segname[16], addr u64, size u64, offset, align(log2), reloff 0, nreloc 0, flags, r1, r2, r3.
Flags: `__text` 0x80000400; `__stubs` 0x80000408 with r1 = first indirect index, r2 = stub size 12; `__got` 0x6 with r1 = first indirect index.

`main` is called as a C function: return value becomes the exit code, and stdio is flushed by libSystem's `exit`.
Import stub: `adrp x16, got@PAGE; ldr x16, [x16, got@PAGEOFF]; br x16`. Calling through the got directly also works and skips the stub.

### 8.4 Chained fixups payload (offsets from its start)

```
 0  header: version 0 | starts_offset 32 | imports_offset 80 | symbols_offset 84 | imports_count 1 | imports_format 1 | symbols_format 0
28  u32 pad
32  starts_in_image: seg_count 4 | seg_info_offset[4] = 0,0,24,0   (relative to 32; 0 = no fixups), u32 pad
56  starts_in_segment: size u32 = 22+2*page_count (rounded up) | page_size u16 0x4000 | pointer_format u16 6
      | segment_offset u64 (vmaddr - image base) | max_valid_pointer u32 0 | page_count u16 | page_start u16[page_count]
      page_start = offset of the first fixup in that page, 0xFFFF if none
80  imports: u32 each = lib_ordinal(8) | weak<<8 | name_offset<<9     (ordinals count LC_LOAD_DYLIBs from 1)
84  symbols: "\0_putchar\0"
```
Each 8-byte slot in the data segment holds the chain itself (format 6, `DYLD_CHAINED_PTR_64_OFFSET`):
- **bind:** `1<<63 | next<<51 | addend<<24 | import_index`
- **rebase:** `next<<51 | high8<<36 | target` where target is an offset from the image base (36 bits)
- `next` is the distance to the next fixup in 4-byte units, 0 at the end of a page's chain. Slots must be in address order within a page.

Chained fixups need no separate relocation stream: write them while serialising statics and vtables, one chain per page.

`LC_DYLD_INFO_ONLY` alternative (0x80000022, 48 bytes: off/size pairs for rebase, bind, weak, lazy, export).
Rebase: `11 22 <uleb off> 51 00`. Bind: `11 40 "_putchar\0" 51 72 <uleb off> 90 00`. The low nibble of `22`/`72` is the segment index;
a rebased slot holds the unslid address. Prefer chained fixups: smaller and one mechanism.

### 8.5 Ad-hoc signature (big-endian)

```
SuperBlob      FADE0CC0 | total_len | count 1 | type 0 | offset 20                                    (20 bytes)
CodeDirectory  FADE0C02 | cd_len = total_len-20 | version 00020400 | flags 00020002 | hashOffset 88+idlen
               | identOffset 88 | nSpecialSlots 0 | nCodeSlots | codeLimit = file offset of signature
               | hashSize 20h | hashType 2 | platform 0 | log2(page) 0Eh
               | spare2 0 | scatterOffset 0 | teamOffset 0 | spare3 0 | codeLimit64 0 (u64)
               | execSegBase 0 | execSegLimit = __TEXT filesize | execSegFlags 1 (MAIN_BINARY)        (88 bytes)
identifier     NUL-terminated, idlen includes the NUL
hashes         nCodeSlots * 32 bytes; nCodeSlots = ceil(codeLimit / page)
```
Slot i is SHA-256 of file bytes `[i*page, min((i+1)*page, codeLimit))`; the last page is short and **not** zero-padded. Everything before the
signature, including load commands, must be final before hashing. Go's implementation agrees, using 4 KB pages
(`go-backend/src/cmd/internal/codesign/codesign.go`); wild uses 16 KB (`wild/libwild/src/macho.rs:264`).

**UUID without a second hash of the file:** wild zeroes the UUID, hashes the pages, derives the UUID from the signature blob, then
re-hashes only the page containing it (`wild/libwild/src/macho_writer.rs:1529-1558`). Copy that for reproducible, unique UUIDs.

### 8.6 Writer algorithm

1. Count load commands and sections; header size is then known. 2. Place function buffers after it, then read-only data, then round to P.
3. Place the got and relocated constants, `__DATA`, round to P. Zero-initialised statics use `vmsize > filesize`. 4. Patch `bl`, `adrp`, `add`/`ldr`.
5. Write data slots with chains. 6. Write `__LINKEDIT`. 7. Hash. 8. Unlink, create with mode 0755, one `write`, close.

Later additions: `__unwind_info` (needed for panics to unwind), `LC_FUNCTION_STARTS`, exports trie, thread-local sections, and
DWARF (keep it in a side file or debug map so it is neither signed nor rewritten).

## 9. What survives growth to full Rust [I]

**Survives**
- Single combined codegen pass, multi-part values (u128, fat pointers, scalar pairs), use-count register locals, lazy operands,
  per-function parallelism, direct Mach-O writing for pure-Rust programs.
- Direct u128 support is easy: `adds/adc`, `cmp/ccmp` or `cmp/sbcs` (`LC:350-377`); division calls a runtime function.

**Survives with planning now**
- **Unwinding.** Calls need a landing-pad edge in the IR from day one. A local in a callee-saved register is restored by the unwinder to its value
  at the call, so landing pads can read it. Caller-saved values must be in slots. TPDE keeps x0/x1 out of
  fixed assignment for this reason (`A64:349-355`). `panic=abort` first is reasonable, but keep the edge.
- **Drops.** Drop elaboration needs move-state dataflow on a CFG, which rules out a pure AST-to-code compiler. Do it in the IR builder where possible:
  a flag is needed only for conditionally moved values.
- **Large aggregates.** Never make them values; represent them as stack places, and build results directly in the destination (return slot). Otherwise memcpy
  dominates both emitted code and run time.
- **Debug info.** Record `(code offset, span)` during emission. In a backward pass offsets are negative from the end, fixed up in one step. Register
  locals complicate variable locations; whole-life registers need only one location each, an advantage of technique 3.
- **C dependencies.** Crates linking static archives or frameworks need a fallback path that emits an object file for a real linker.

**Does not survive**
- AST-direct emission with a value stack as the *only* representation: no home for borrow checking, drops, inlining or generic sharing.
- Locals always in memory (TCC). Rust's abstraction layers create far more temporaries than C, and unoptimised code size becomes the compile-time cost.
- Copy-and-patch for general code: monomorphised types multiply stencil variants.
- Assuming codegen is the bottleneck. With generics, **the number of function instances** drives cost: do #6, #7 and #9 before micro-tuning the encoder.

## 10. Experiments worth running, in order

1. **Forward vs backward codegen** on one IR (section 3). Decides the architecture.
2. **Loop-weighted register locals** against all-in-memory. I expect faster *compilation* too, since fewer instructions are emitted.
3. **`MAP_JIT` run mode**: possibly the largest user-visible win, 240 ms to about 1 ms on first run.
4. **Pre-codegen dedup**: hash the monomorphised IR with types reduced to layout (size, alignment, register class). `Vec<u32>` and `Vec<f32>` often match
   except where values are passed in FP registers. Measure hit rate on real crates before building it.
5. **Streaming layout**: reserve address ranges per worker with padding, so `bl` offsets are final at emission and hashing can start before codegen ends.
   Costs file size; compare with a post-pass patch, which may already be negligible.
6. **Prebuilt std image**: compile common monomorphisms once into a cached, position-fixed text blob with precomputed page hashes, and copy it
   in. Because 16 KB pages hash independently, only new pages need hashing.

## 11. Reproducing

```
rustc -O --edition 2021 docs/research/macho_demo/macho_demo.rs -o /tmp/macho_demo
/tmp/macho_demo emit /tmp/hello && /tmp/hello
/tmp/macho_demo bench 10000000 /tmp/b ; /tmp/macho_demo exec 0 /tmp/e ; /tmp/macho_demo vnode /tmp/v
```
The running-instance, `dlopen`, `MAP_JIT` and instruction-encoding measurements came from throwaway scripts that are not in the repo.
Sources: <https://arxiv.org/abs/2505.22610>, <https://arxiv.org/abs/2011.13127>, <https://nnethercote.github.io/2025/09/04/faster-rust-builds-on-mac.html>.
