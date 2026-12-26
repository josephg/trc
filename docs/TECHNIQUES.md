# How derust compiles 1.57 million lines in a quarter of a second

A report for an agent or compiler engineer who has no access to the source and wants to build a compiler with the same performance.

**How to read the numbers**

- Two machines: **M1 Pro** (8 performance + 2 efficiency cores, 16 GB, macOS 27, arm64), shared with other work at load averages of 2-8, and **Ryzen 9 7950X** (Zen 4, Linux, x86-64), idle, with processes pinned to cores. Figures from the two are never combined.
- Every figure names its machine and commit. "Plain" means an optimised build without profile guidance: `opt-level=3`, fat LTO, one codegen unit, line-table debug info. All figures are plain unless they say PGO.
- The compiler's sources are identical from commit `d555648` to `6f9e954`, the state described here. The report calls this state **current**.
- **[Inference]** marks a conclusion that no measurement separates from its alternatives. **[Estimate]** marks a number that was not measured.
- PGO figures are for commit `23a91b4`, which adds traits to the state above, unless they say otherwise. Sections 3.4 and 4.12 to 4.15 describe `730a98b`, which also has closures, `Drop`, worker threads and an allocator of its own. Section 1.3 has a table for it.
- Commit hashes and "experiment N" refer to the project's private repository and its experiment log. You do not need either: they only show which figures belong to the same state of the code.
- "Token" means every token of the input. "Body token" means a token inside a function body. The two denominators differ by a third; check which one a figure uses.

Contents: 1 Summary. 2 Concepts. 3 Architecture. 4 Techniques. 5 What did not work. 6 Method. 7 Build order and checkpoints. 8 Limits and open questions.

---

## 1. Summary

### 1.1 What is compiled

derust is a compiler written from scratch in Rust, about 5,100 lines, with no dependencies outside the standard library. With traits, closures and `Drop` it is about 8,900.

- **Input:** one UTF-8 file in "Mini", a strict subset of Rust 2021. A valid Mini program is also accepted by `rustc` and behaves the same.
- **Output:** a complete, ad-hoc signed arm64 Mach-O executable for macOS. No assembler, linker or signing tool runs. On x86-64 Linux the compiler is a cross-compiler that writes the same arm64 file, byte for byte. (Since then it also writes ELF executables for x86-64 Linux and FreeBSD, and wasm modules, all from every host: docs/design/targets.md.)
- **Implemented language:** modules, `use` with groups, globs and re-exports, visibility for globs; all integer types, `bool`, `char`, `str`, references, raw pointers, slices, arrays, tuples; structs, enums with payloads, inherent impls, associated consts; local type inference with integer variables; Rust's coercions for this subset; patterns with default binding modes, alternatives, guards, ranges and `@`; loops with labels and `break` values; consts and statics with compile-time evaluation; checked arithmetic, bounds checks and shift checks that exit with status 101; `extern "C"` calls to libc; generic functions, structs, enums and inherent impls with turbofish; and, in `730a98b`, traits with static dispatch, closures, function pointers and `Drop`.

### 1.2 What the compiler does not do

Keep this list next to any comparison with another compiler.

- Traits, closures, function pointers and `Drop` were added after most of these measurements (sections 4.12 to 4.14). Unless a figure names one of the inputs `r100`, `r1m` or `r100cd`, its input uses none of them. There is no `dyn`.
- No macros and no standard library. The program in the benchmark declares the two libc functions it needs.
- No borrow checking, no lints. Only some uses of a moved value are reported. Names, types, arity, missing fields, casts and duplicate definitions are checked.
- No floats and no 128-bit integers.
- No optimiser. Codegen does constant folding, compare-and-branch fusion, whole-life register assignment for scalar locals, and lazy addresses. There is no inlining, no common subexpression elimination and no SSA.
- No debug information, no unwinding tables, no symbol table in the output.
- Error messages are minimal, and compilation reports at most one error per function body.
- No incremental compilation. Every figure is a full build of the whole program.

### 1.3 Results

The main workload is `m1`: 1,571,529 lines, 54,957,876 bytes, 7,245,057 tokens, 67,199 functions, generated to resemble real Rust but without traits (section 6.1, which also describes the newer default inputs with traits). `k100` is a tenth of that and `k10` a hundredth. Times run from opening the source file to closing the finished executable, as measured inside the process. They exclude process start and exit.

**Current state, Ryzen 9 7950X, plain build, pinned; minimum of 21 interleaved runs (`-j 1`) or 25 (`-j 8`):**

| | `-j 1` | `-j 8` |
|---|---|---|
| m1 | 247.3 ms | 61.7 ms |
| k100 | 24.33 ms | 7.05 ms |

On one thread, m1 is 34.1 ns per token, 6.35 million lines per second, or 222 MB of source per second (arithmetic on the row above).

**M1 Pro, plain build, shared machine, sources of `729d017`, minimum of 11 interleaved runs:** m1 takes 283.7 ms at `-j 1` and 73.5 ms at `-j 8`. This is one step before the current state. The changes since then were measured on the Ryzen, where in-place linking and huge pages gained about 6%; huge pages do nothing on macOS.

**Thread scaling, Ryzen 9 7950X, plain, commit `8ead3a9` (an older state), minimum, pinned inside one core complex:**

| Threads | 1 | 2 | 4 | 8 | 16 (8 cores + SMT) |
|---|---|---|---|---|---|
| m1, ms | 259.9 | 147.1 | 89.0 | 61.6 | 53.1 |

**Profile-guided builds.** This is how a release would be built. Sources of `23a91b4`, minimum total ms; 21 runs, or 31 for `-j 8` on the Ryzen:

| | Ryzen `-j 1` plain | PGO | Ryzen `-j 8` plain | PGO | M1 Pro `-j 1` plain | PGO | M1 Pro `-j 8` plain | PGO |
|---|---|---|---|---|---|---|---|---|
| k100 | 24.73 | **22.61** | 7.32 | **6.86** | 28.49 | **25.78** | 8.32 | **8.11** |
| m1 | 252.1 | **229.5** | 62.4 | **58.9** | 282.2 | **255.3** | 85.8 | **79.6** |

With PGO on one thread, the Ryzen compiles m1 at 6.85 million lines per second. The M1 Pro was shared (load 4-5), so its `-j 8` figures are only indicative.

**With traits, closures and `Drop`.** Did the added language slow the compiler down? M1 Pro, PGO, minimum of 40 interleaved runs (10 for m1), shared machine at load 6-8, so differences under 3% mean nothing:

| | `-j 1` before traits (`b2e0b12`) | after `Drop` | now (`730a98b`) | `-j 8` before traits | after `Drop` | now |
|---|---|---|---|---|---|---|
| k100 | 25.14 ms | 26.69 | **25.61** | 9.09 ms | 9.40 | **7.66** |
| m1 | 280.8 ms | 293.4 | **277.6** | 79.8 ms | 79.4 | **70.4** |
| r100: traits and generics as often as in real Rust | | 33.96 | **32.41** | | 13.21 | **10.61** |
| r100cd: closures and `Drop` as well | | 45.45 | **42.77** | | 19.79 | **14.28** |

The features cost programs that do not use them 4-5% on one thread. Removing work that every program paid for won that back (section 4.15). r100 and r100cd have about as many lines as each other, but r100cd compiles to 41% more machine code; the time per byte of output is the same.

### 1.4 Comparisons

**A conventional compiler for the same language.** `baseline` is a separately written control: tokens, heap-allocated AST, name resolution pass, type checking pass, IR with operands in memory, naive codegen. It is single-threaded and shares the linker design.

| m1, plain | baseline | derust, 1 thread | Ratio |
|---|---|---|---|
| M1 Pro, commit of experiment 11 (before generics), minimum of 7 | 626 ms | 302 ms | 2.1x |
| Ryzen 9 7950X, `8ead3a9` | 914 ms | 259.9 ms | 3.5x |

derust also allocates registers in that time, and its output is about half the size.

**Go and Clang on one synthetic program written in all three languages.** M1 Pro, commit `b2e0b12` (current sources), plain build, one thread, shared machine at load 4-6, minima, Go 1.26.3, Apple Clang. The time for an empty program is subtracted in the first two rows but not in the third.

| ms | derust | Go `-N -l` | Go default | Clang `-O0` |
|---|---|---|---|---|
| 2,880 lines | 0.5 | 63 | 70 | 31 |
| 30,333 lines | 8.6 | 729 | 818 | 319 |
| 595,109 lines | 150 | 15,770 | 17,840 | 6,340 |

This is **not a like-for-like comparison**, and the ratio must not be quoted alone:

- derust's time includes linking and signing; the others stop at an object file. That favours the others.
- Go also emits debug information, stack maps, write barriers and export data, and always builds SSA. Clang builds a full AST and goes through LLVM. Mini has no library, macros, traits, borrow checking or drops. That favours derust, by an unknown factor.
- The program has only structs, calls, loops and integer arithmetic. On its own `go/types` package (24,024 lines, `-N -l`, dependencies prebuilt) Go takes 0.81 s, about 30,000 lines per second. That is close to its synthetic figure, so the synthetic program is not unusually bad for Go.

**Lean compilers, per token.** M1 Pro, one thread, derust at the handover build `d8` (same sources as `9679101`), counters from `/usr/bin/time -l`, start-up subtracted. The programs differ, so treat differences below about 1.5x as ties.

| Compiler | Input | Instructions per token | Cycles per token |
|---|---|---|---|
| derust | m1, to signed executable | ~370 | ~140 |
| TCC 0.9.28rc | generated C, to object file | 503 | 106 |
| TCC 0.9.28rc | its own source, preprocessed | 643 | 177 |
| Clang `-fsyntax-only` | the generated C, no code | 2,411 | 611 |

derust is about as lean per token as the leanest C compiler tested. It is not several times leaner, and nothing measured so far suggests that this design could be.

---

## 2. Concepts you need

**Work per token.** A cold build reads every token once. The useful unit is instructions and cycles per token, because it stays flat with input size: on the M1 Pro at `9679101`, k10 (0.5 MB) took 370 instructions per token and m1 (55 MB) 371. Milliseconds hide this; optimise the per-token figure.

**Data-oriented layout.** Every table is an array of small fixed-size records addressed by 32-bit indices. There are no trees of heap objects, no pointers between records and no per-node allocation. The cost of a build is then mostly the instructions executed, not cache misses. Section 5 shows that shrinking records further gained nothing.

**Tokens as the syntax tree.** If each opening bracket knows where its partner is, a parser can skip any bracketed group in constant time. Item headers can be read without looking at bodies, and bodies can be parsed later, in any order, by any thread. No tree is ever built.

**Fused passes.** Parsing, name lookup, type inference, checking and IR generation happen in one walk over a function's tokens. Each intermediate form that is not built saves its writes, its reads and one unpredictable dispatch per node.

**Phases with frozen tables.** Rust items can refer to each other in any order, but signatures are fully annotated. So: collect all items, resolve all signatures, freeze, then check every body independently. Workers read the frozen tables without synchronisation. This is where the parallelism comes from.

**Interning.** Each distinct name or type gets one small integer, so equality is an integer comparison and per-name state is an array index.

**Bidirectional checking and unification.** The expected type is passed down into an expression and the found type is passed up. Unknown types are variables in a small table; unification links a variable to another type. Rust requires no more than this inside a body, plus a final default of integer variables to `i32`.

**Destination passing.** An expression that produces an aggregate receives the address where the result belongs and writes there directly. Without this, unoptimised code consists largely of memory copies.

**Use counts, live intervals, linear scan.** If the IR builder counts uses and records the first and last position of each local, codegen can assign registers in one pass without data-flow analysis. Structured control flow makes the loop correction simple.

**Monomorphisation by substitution.** A generic body is checked once. An instance re-runs only code generation, over the same IR, with a small table of types substituted.

**Virtual memory as an allocator.** Reserving address space costs nothing until a page is touched. Reserving the maximum size up front gives arrays that never move and never copy.

**Page faults.** The first touch of a page enters the kernel. The M1 Pro has 16 KB pages, and a first touch costs about 0.95 µs on one thread. Linux on x86-64 has 4 KB pages, so it faults four times as often, unless huge pages (2 MB) are requested. On the Ryzen at `8ead3a9`, the kernel took 12% of all cycles on m1, with 21,496 page faults.

**SIMD classification.** Vector instructions turn 64 source bytes into 64-bit masks, one bit per byte. Count-trailing-zeros on such a mask jumps straight to the next token or the end of a name.

**Lock-free publication.** A thread claims a slot with compare-and-swap, fills it, then publishes with a release store. Readers use acquire loads and never lock.

**Contention and cache-line sharing.** One counter that all threads increment slows every thread that reads anything else on that cache line. In one phase here it cost a factor of 3.5.

**Profile-guided optimisation (PGO).** The compiler of the compiler sees which branches and calls are frequent, then inlines and lays out code accordingly. This design has no hot spot, only many moderately warm paths, which is the case PGO suits best.

**Mach-O and code signing.** An arm64 macOS executable must carry a signature: a list of SHA-256 hashes, one per page. An ad-hoc signature needs no certificate, so a compiler can write it itself.

---

## 3. Architecture

### 3.1 Data flow

```
source file
  | map read-only over a zero-padded reservation            serial
  v
bytes -- lex chunks, intern names, pair brackets ------->   parallel, then a short serial stitch
  v
u32 tokens + symbol table
  | walk items, skip bodies, fill name table                serial
  | resolve `use` declarations to a fixpoint                serial
  v
items, names
  | impl headers, field types, discriminants, layouts       serial
  | function signatures                                     parallel
  | consts and statics                                      serial
  v
frozen global tables
  | per function: tokens -> IR -> machine code              parallel, in batches
  |   generic function: tokens -> IR, copied to an arena
  | per generic instance: kept IR + types -> machine code   parallel worklist
  v
per-worker code buffers + relocations
  | choose layout in a reproducible order                   serial
  | copy code (or use it in place), relocate                parallel
  | hash pages, write signature                             parallel
  v
image in memory -- one write() ------------------------->   serial
```

### 3.2 Phases

| Phase | Reads | Writes | Parallel? |
|---|---|---|---|
| read | file metadata | address mapping only | no |
| lex | source bytes | tokens, symbol table | by chunk |
| stitch | loose brackets of each chunk | bracket distances, gap tokens | no |
| collect | tokens outside bodies | modules, ADTs, variants, functions, consts, imports, name table | no |
| imports | import list, name table | name table | no |
| signatures | type tokens | types, fields, layouts, parameter lists, const values | functions only |
| bodies | tokens of one body, frozen tables | IR (reused buffer), then code and relocations | by batch of functions |
| instances | kept IR, type arguments | code and relocations | by instance |
| link | code, relocations, data objects | file image | relocation and hashing |
| write | image | file | no |

### 3.3 Cost per phase

No single measurement of the current state on a quiet machine is recorded per phase. These are the best available.

**Ryzen 9 7950X, plain, `8ead3a9`, m1, `-j 1`, user mode, per token.** Totals from `perf stat -r 7`, split by function from samples:

| | lex | front end (`fx`) | codegen (`cg`) | items | link | libc | total |
|---|---|---|---|---|---|---|---|
| Instructions | 69 | 184 | 59 | 12 | 7 | 6 | 338 |
| Cycles | 37 | 92 | 33 | 7 | 3 | 4 | 178 |
| Branch misses | 0.84 | 0.83 | 0.56 | 0.07 | 0.03 | 0.02 | 2.36 |
| L1 instruction misses | 0.03 | 4.56 | 1.79 | 0.15 | 0.00 | 0.13 | 6.7 |
| L1 data fills | 0.12 | 0.76 | 0.13 | 0.09 | 0.03 | 0.05 | 1.2 |

The kernel adds 19 instructions and 26 cycles per token. (The table's columns omit 2.4 cycles classed as "other".)

**M1 Pro, plain, build `d8`, m1, 1 thread, loaded machine, 3 runs, ms:**

| lex | collect + signatures | bodies | link + write |
|---|---|---|---|
| 87-92 | 30-32 | 196-201 | 10-11 |

*(Before EXPERIMENTS 28.)* **Serial phases that limit scaling, M1 Pro, m1, 8 threads, handover build, approximate ms:** item walk 8, imports 4, impl headers 2.4, discriminants 2.5, consts 2.3. Together these are about 19 ms, a quarter of the time at eight threads.

### 3.4 Synchronisation points

| Shared structure | Mechanism | How contention is avoided |
|---|---|---|
| Symbol table | compare-and-swap per slot | names repeat, so most lookups only read |
| Type table | lock-free lookups, 16 spin locks for adding | per-worker caches in front |
| Parameter lists | atomic bump of a shared array | one bump per 256 functions |
| Work distribution | atomic counter over chunks or batches | batches are large |
| Instance table | as the type table | per-worker cache of resolved callees |
| Short heap lists (`heap.rs`) | none: every thread has its own blocks | a freed block stays with the thread that freed it |
| Lists of errors, finished workers | mutex | touched once per worker or per error |

Workers live as long as the process (`par.rs`). They are started while the file is being mapped, each starting two others, and sleep between the four to six parallel regions of a run. Waking all eight takes about 25 us; starting them anew for each region took 100. The calling thread acts as worker 0. With one thread, the function is called directly.

What a thread writes often must not share a cache line with what others read all the time: the counter of new names next to the address of the symbol table cost 14% of the time of lexing at `-j 8`. An allocator that takes locks costs more than its share of one thread's time: macOS' `malloc` held up eight new threads for a millisecond.

Default thread count: 1 for sources under 32 KB, otherwise `min(8, 1 + len / 32 KB)`.

---

## 4. Techniques

### 4.1 Memory

#### 4.1.1 Reserved virtual arrays

*Problem.* Growing a vector copies it and moves it, which costs time and rules out lock-free readers.

*Mechanism.* One type, `VArr<T> { ptr, len: atomic, cap }`, backed by `mmap(PROT_READ|PROT_WRITE, PRIVATE|ANON|NORESERVE)` of the maximum size. Elements must be plain copyable data.

- `push`: the caller guarantees exclusivity. Write the element, then store `len + 1` with release ordering.
- `extend(slice)` and `alloc(n)`: `fetch_add` on `len`, then write. These are safe from several threads, provided nobody uses `push` at the same time.
- Reads index directly and never take a lock.

Sizes follow from the token count `nt`: with `cap = nt + 1024`, the tables of modules, functions, fields, variants, consts and ADTs all reserve `cap` elements, because no item takes less than one token. Types reserve 2^23 entries, the type-list array `2*cap + 2^20`, instances 2^26, the arena for generic bodies 2^31 eight-byte words. Each worker's code buffer reserves `16*cap + 2^20` instruction words.

*Pitfalls.* This relies on overcommit; a system that forbids it will refuse the reservations **[Inference]**. Do not convert small per-function scratch vectors: see section 5.

#### 4.1.2 Mapping the source over a zero-padded reservation

*Problem.* `read()` copies the whole file on one thread before lexing can start. A plain `mmap` has no safe bytes after the end, which a SIMD lexer needs.

*Mechanism.*

```
p = mmap(NULL, len + 256 + 65536, READ|WRITE, PRIVATE|ANON|NORESERVE)
mmap(p, len, READ, PRIVATE|FIXED, fd, 0)        // over the start of the reservation
```

The rest of the file's last page reads as zeros, and the anonymous reservation continues after it. So at least 256 zero bytes always follow the source. File pages are faulted in by whichever lexer thread touches them first, which moves the cost of reading into the parallel phase.

*Effect.* M1 Pro, m1, plain, before generics: the read phase fell from 6.8 to 0.35 ms. Together with 4.4.5, the total at 8 threads fell from 94 to 80 ms.

*Pitfall.* The file must not be truncated during compilation.

#### 4.1.3 Huge pages (Linux)

*Problem.* With 4 KB pages, m1 took 21,496 page faults (Ryzen, `8ead3a9`).

*Mechanism.* `madvise(MADV_HUGEPAGE)`, applied only to memory that is certain to be written:

- Token buffer, one thread: the first `len / 2` bytes. Tokens take about 0.53 bytes per source byte. The file is one chunk then, so they lie together.
- Code buffer of each worker: the first `len / 5 / threads` bytes. Code is about 0.2 bytes per source byte.
- Arena of generic bodies, one thread: everything after the first 2 MB. At most one huge page is then wasted, and only once 512 small pages were needed anyway.

If the certain part is at least 2 MB, over-reserve by 2 MB, align the start to 2 MB, and advise `sure & ~(2 MB - 1)` bytes. Otherwise do nothing.

*Effect.* Ryzen, commit `71a626f`, `-j 1`: m1 -4.3 to -5.4%, k100 -1.9 to -2.6%. No change at `-j 8`. For the arena (`6e05bea`): -2.5% on the one-instance generic program and -1.7% with eight instances. No effect on macOS.

*Pitfall.* Advising more memory than is used costs more than it saves, because the kernel must zero 2 MB per fault. And threads that touch the same new huge page at once each zero one, of which all but one are thrown away.

*Several threads* (EXPERIMENTS 29). Faults close to each other also wait for one another. So each thread gets the pages for its own part with one `madvise(MADV_POPULATE_WRITE)`: tokens per chunk, 128 KB parts of the arena, and for tables of known size and the output 2 MB pieces on huge pages, divided among the threads before anyone writes. r1m: -9% at `-j 8`, -20% at `-j 16`.

#### 4.1.4 No teardown

The compiler calls `exit` without freeing, unmapping or dropping anything. Global state is one leaked allocation. The main work runs on a thread with a 256 MB stack, because the parser is recursive.

### 4.2 Lexer

#### 4.2.1 Token format

A token is one `u32`: **bits 0-5 hold the kind, bits 6-31 a 26-bit payload.** No source position is stored.

| Kinds | Numbers | Payload |
|---|---|---|
| `EOF` | 0 | 0 |
| `IDENT`, `KW` | 1, 2 | symbol id |
| `INT` | 3 | value; only for decimal literals of at most 7 digits without suffix |
| `INTBIG` | 4 | symbol id of the literal's text; decoded by the parser |
| `CHAR`, `BYTE` | 5, 6 | value |
| `STR`, `BSTR` | 7, 8 | symbol id of the literal including its quotes |
| `LIFE` | 9 | symbol id without the quote |
| `(` `[` `{` | 10, 11, 12 | **distance in tokens to the matching closing bracket** |
| `)` `]` `}` | 13, 14, 15 | 0 |
| `, ; : :: . .. ..= -> => # @ =` | 16-27 | 0 |
| `*= /= %= += -= <<= >>= &= ^= \|=` | 28-37 | 0 |
| `* / % + - << >> & ^ \|` | 38-47 | 0 |
| `== != < > <= >=` | 48-53 | 0 |
| `&& \|\| !` | 54-56 | 0 |
| `GAP` | 57 | distance to the first token of the next chunk |

Three properties of this numbering are used everywhere:

- A token with no payload is smaller than 64, so `tok == COMMA` is one comparison, and `tok < 64` separates operators from names and literals.
- Arithmetic operators, their compound assignments and the corresponding IR opcodes have the same order. Conversions are subtractions: `ir_op = tok - STAR`, `binary_tok = assign_tok - MULEQ + STAR`, `ir_cmp = tok - EQEQ + EQ`.
- Skipping a group from its opening bracket is `p += (tok >> 6) + 1`.

Tokens take 4 bytes; m1 has 29 MB of them, 0.53 bytes per source byte.

*No positions.* An error names a token index. To print it, the compiler lexes the affected chunk again with position recording switched on, then counts newlines. This costs nothing on the successful path.

#### 4.2.2 SIMD classification

For each 64-byte block, compute three 64-bit masks:

- `id`: bytes in `[A-Za-z0-9_]`
- `ws`: bytes in 1..=32. Other control characters are treated as white space here, although the class table does not count them as such.
- `nl`: byte 10

Zero is not white space. The padding after the file therefore yields a token start beyond `end`, which stops the loop.

**NEON.** Load 64 bytes with `vld1q_u8_x4`. Classify identifier bytes with two nibble tables; a byte is an identifier byte if `LO[c & 15] & HI[c >> 4] != 0`:

```
LO = [5,7,7,7,7,7,7,7,7,7,6,2,2,2,2,10]     // class 1: 0-9   class 2: A-O a-o
HI = [0,0,0,1,2,12,2,4,0,0,0,0,0,0,0,0]     // class 4: P-Z p-z   class 8: _
id = vtst(vqtbl1(LO, c & 15), vqtbl1(HI, c >> 4))
ws = vcle(c - 1, 31)        nl = vceq(c, 10)
```

To get a 64-bit mask from four byte vectors, AND each with the repeating bytes `01 02 04 08 10 20 40 80`, then use pairwise add (`vpaddq_u8`) three times: (a,b), (c,d), then the two results, then the result with itself. Lane 0 is the mask.

**AVX-512 (needs BW and VBMI).** Identifier bytes come from one `VPERMI2B` over a 128-byte table whose bit 7 is set for identifier bytes, then `movepi8_mask`. Non-ASCII bytes would alias, so clear them with `& !movepi8_mask(v)`. White space is `cmple_epu8_mask(v - 1, 31)` and newlines are `cmpeq_epi8_mask(v, 10)`.

**SSE2 fallback.** Four 16-byte steps, range tests with `min_epu8`, and `movemask_epi8`.

Select the version at compile time (`-C target-cpu=native`), so that it inlines into the lexer loop. Test it against a scalar class table for all 256 byte values, at all 64 positions, with several fill bytes.

#### 4.2.3 The token loop

```
start = !ws & !(id & (id << 1 | prev))      // prev: was the byte before the block an identifier byte?
```

This sets one bit for each identifier or number and one for every punctuation byte. White space has already disappeared.

```
loop:
  while start == 0: advance 64 bytes, classify; stop at end
  off = ctz(start);  st = base + off
  if id bit at off:
      clear lowest start bit
      len = ctz(!(id >> off))
      if off + len >= 64: extend byte by byte, then seek
      if first byte > '9':                               // a name
          key = len <= 8 ? load8(st) & (~0 >> (64 - 8*len)) : hash(st, len)
          sym = intern(key, st)
          push(sym << 6 | (IDENT + (sym < NKW)))         // keywords have the lowest ids
      else: number
  else:
      switch on the byte: brackets, comments, strings, quotes, then a table for punctuation
```

- `seek(e)` continues after a token that ends at `e`: if `e` is in the current block, mask off lower start bits; otherwise load the block that contains it.
- Punctuation uses a 128-entry table of `[single, followed by '=', doubled]` kinds. A two-byte operator clears one more start bit. `->`, `=>`, `<<=`, `>>=` and `..=` are tested by hand.
- A line comment jumps to the next set bit of `nl`, classifying further blocks if needed. In m1's generator family about a quarter of all bytes are comments and another quarter white space (28% each, counted on k100), so both must be nearly free.
- Keywords need no separate test. The symbol table is seeded so that ids 0-51 are the keywords (counting `_`), and ids 52-92 are primitive types and built-in names such as `len`. `sym < 52` means keyword.
- **Bracket distances:** keep a stack of indices of open brackets. At a closing bracket, pop, check the kind, and store the distance into the opening token.
- `b"..."` and `b'...'` are recognised when an identifier run is exactly `b` and a quote follows. A double quote directly after any other name, such as `r"..."`, is an error.

*Effect.* M1 Pro, m1, first version against bitmap version: lexing fell from 96 to 79 ms at 1 thread, and from 20.5 to 19.0 ms at 8. In isolation the lexer runs at 31 cycles and 67 instructions per token (M1 Pro, `9679101`).

*Pitfall.* The 26-bit payload limits bracket distances and symbol ids to 67 million. The code checks this when joining chunks, but not in the serial path.

#### 4.2.4 Symbol table

*Problem.* About 40% of tokens are names or keywords, so interning must cost a few nanoseconds and work from all threads without locks.

*Mechanism.* Open addressing with linear probing. A slot is 16 bytes, aligned to 16: `key: atomic u64`, `id + 1: atomic u32`, 4 bytes unused.

- **Names of up to 8 bytes are their own key**: the bytes, zero-extended. Equality is exact and there is no hash and no string comparison. In k100, 74% of the occurrences of words (names and keywords) are this short.
- Longer names use a 63-bit hash with the top bit set. ASCII names never have the top bit set, so the two kinds cannot collide.

```
mix(a, b)  = lo64(a*b) ^ hi64(a*b)            // 64x64 -> 128 bit multiplication
hash(p, n): h = K1 ^ n
            for q = p; q + 8 < p + n; q += 8:  h = mix(h ^ load8(q), K2)
            return mix(h ^ load8(p + n - 8), K1) | 1 << 63
K1 = 0xa0761d6478bd642f    K2 = 0xe7037ed1a0b428db
slot index = (key * 0x9E3779B97F4A7C15) >> 20, masked
```

- Insert: compare-and-swap `key` from 0. The winner takes the next id from an atomic counter, stores the source offset in `names[id]`, and publishes `id + 1` with release ordering. A thread that finds the key but no id yet spins briefly.
- Capacity: `source_bytes / 400`, at least 4096, rounded up to a power of two. With several threads also at least `source_bytes / 50`, up to 16384: files around 1 MB have a name per 400 bytes, and those written by hand one per 130. The table counts as full when an id exceeds `mask / 4 * 3`, a load factor of three quarters.
- When full: a single lexing thread moves to a table **four times** the size in place, and ids stay valid. With several threads, growing in place is not safe, so the table raises a flag and the whole file is lexed again with a table **eight times** the size.
- String literals and big integers go through the same table. String keys have the top bit set.

*Effect.* Making the table six times denser than at first saved memory without a measurable slowdown (M1 Pro, 311 against 313 ms). Growing in place helped programs with many symbols (Ryzen, `1af8e17`, `-j 1`): one generic workload went from 19.53 to 17.27 ms.

*Pitfalls.*
- Ids depend on thread scheduling. Never sort, hash into output, or emit in id order.
- Two long names with equal 63-bit hashes would be confused without warning. For 100,000 distinct long names the probability is around 5 in 10^10 **[Estimate, assuming a uniform hash]**. A production compiler should verify the text on insertion.
- Stop claiming slots once the full flag is set. An earlier version did not, filled the table completely, and probed forever.

#### 4.2.5 Parallel lexing with stitching

*Problem.* A lexer cannot know whether the middle of a file is inside a string or comment, and brackets may pair across chunks.

*Mechanism.* Guess, then verify.

1. Chunk size is `max(64 KB, len / (4 * threads))`. Move each boundary forward to just after a line consisting of `}` in column 0 (the bytes `\n}\n`).
2. Token memory needs no coordination. A chunk's tokens start at index `byte_start + chunk_number`, since a chunk never has more tokens than bytes. The extra slot per chunk leaves room for a gap token.
3. Each chunk is lexed separately, workers taking chunks from an atomic counter. An unmatched `}` is recorded in a list instead of failing, and so are brackets still open at the end.
4. Stitch serially, in order. For each chunk, pair its loose `}` with a stack of open brackets from earlier chunks and write the distance. Then push its open brackets, **requiring each to be a `{` preceded by `mod NAME`**. Finally write a `GAP` token whose payload is the distance to the next chunk's first token.
5. If anything fails (a lex error, a token that crosses the boundary, a loose bracket that is not a module), lex the whole file serially. The guess was wrong, and the serial run also produces the right error message.

Only the item walker ever meets a `GAP`, because only module bodies may span chunks.

*Effect.* M1 Pro, m1, 8 threads: total from 182 to 101 ms, the largest single gain from parallelism outside the body pass. At one thread the same revision went from 332 to 314 ms. These two measurements used an earlier m1 file of 1.52 million lines.

*Pitfall.* This depends on formatting. In the generated workloads the contents of modules are not indented, so column-0 braces are frequent: m1 has 37,000. In an indented file with one huge inline module there may be no split point at all, and lexing becomes serial.

### 4.3 Items and names

#### 4.3.1 Item walk

*(Since EXPERIMENTS 28 items, imports and impl headers are done in parallel: see design/collect.md. What follows describes the version before.)*

One serial recursive walk over tokens outside function bodies. For each item it records indices, not types: a function stores the token index of its `(` and of its `{`, plus the token index of `<` if it is generic. Bodies, parameter lists and initialisers are skipped by bracket distance. The walk costs 12 instructions per token of the whole file (Ryzen, `8ead3a9`, "items" in 3.3).

Record sizes in bytes: function 56, ADT 52, variant 32, field 12, const 40, module 8.

#### 4.3.2 Name table

One open-addressed table for the whole program maps `(owner, symbol)` to definitions. The owner is a module id, or a type id with bit 31 set for enum variants and associated items.

- Slot, 24 bytes: `key u64 = owner << 32 | (symbol + 1)`, type-namespace definition `u32`, value-namespace definition `u32`, and the visibility of each `u32`.
- Definition: kind in the top 4 bits (module, type, variant, alias, function, const, constructor, unresolved import), index in the low 28.
- Hash: `((key * 0x9E3779B97F4A7C15) >> 24) ^ symbol`, linear probing. The table doubles at a load of two thirds. Initial size is `2 * nt / 64` rounded up to a power of two, at least 1024.
- Lookup: explicit names first. Only if that fails and the module has globs, search the glob graph breadth-first, checking visibility at each hop.

#### 4.3.3 Imports

Repeat over all unresolved `use` declarations until nothing changes. Unresolved imports occupy their name slot with a marker, so that lookups do not fall through to a glob by mistake.

#### 4.3.4 The pattern bit

In a pattern, a plain identifier may be a binding or a constant. Rust requires a lookup in every case. Keep one byte per symbol, set if that symbol names a const, unit struct or unit variant anywhere in the program. If it is clear, the identifier is a binding and no lookup is needed. `let x = ...` then takes a fast path.

#### 4.3.5 Per-worker lookup cache

A direct-mapped cache of 2048 entries (`2^11`), keyed by `(owner, symbol)` and holding both namespaces, sits in front of the name table and glob search. The index is the top 11 bits of `key * 0x9E3779B97F4A7C15`. Only successful lookups are stored. Primitive type names get their own keys (bit 30 set), because they would otherwise miss in every module first.

*Effect.* M1 Pro, m1, 8 threads, before generics: signatures 10.1 to 8.4 ms, bodies 2-5% faster, total 69.1 to 68.4 ms.

### 4.4 Types and signatures

#### 4.4.1 Type representation

A type is a `u32`:

| Bits | Meaning |
|---|---|
| 0-22 | index into the global type table, or into the body's inference table |
| 23 | set: the index is local to the current body |
| 24-26 | inner pointer level: 0 none, 1 `&`, 2 `&mut`, 3 `*const`, 4 `*mut` |
| 27-29 | outer pointer level, same coding |

Making or removing a reference is a shift and an OR; no table is touched. Only a third pointer level creates a table entry. "Is this a pointer?" is `t >> 24 != 0`, and "is this fully known?" is one bit test. The value `0xffffffff` means "no expectation".

Ids 0-14 are primitives, in an order that makes `is_int` and `is_signed` range checks: `() ! bool char i8 i16 i32 i64 isize u8 u16 u32 u64 usize str`. Ids 15-78 are generic parameters 0-63.

Table entries take 16 bytes: `Prim, Struct(adt), Enum(adt), Tuple(start, n), Array(elem, n), Slice(elem), Ptr(inner), Param(i), App(adt, start, n)`. `App` is a generic type applied to arguments, and `start, n` point into one shared list of types. Two parallel arrays hold the layout (8 bytes: size, alignment, scalar kind) and a byte of flags: bit 0 says a generic parameter occurs in the type; bit 1 says it is a generic type applied to exactly its own parameters in order.

The **scalar kind** is one byte: `log2(size) | signed << 2 | 8`, or 0 for "not a scalar". Codegen works from this byte alone.

#### 4.4.2 Interning and per-worker caches

The global table (`Ids`) is open-addressed, with lookups that take no lock and 16 parts with a spin lock each for adding. Tuples and applied types are keyed by a content hash: probe with the hash, compare the stored list, and add one on a mismatch.

Each worker has 512 direct-mapped entries in front of it: 256 for arrays and slices, 256 for tuples. Pointers need none, thanks to the representation above.

*Effect.* M1 Pro, m1, 8 threads, before generics: bodies 29.7 to 27.0 ms and total 80 to 74 ms. Before this, the lock limited signature resolution.

#### 4.4.3 Layout

Fields are laid out in declaration order with C alignment. An enum is a tag of 1, 2, 4 or 8 bytes, the smallest that holds all discriminants, followed by the union of payloads. An enum without payloads is a scalar. A marker in the layout entry detects recursive types. Layouts of applied generic types are computed on demand by any worker, without a lock. Racing workers write equal values, but that is not enough: **pack size, alignment and kind into one 64-bit word, store it with release and load it with acquire ordering**. An earlier version stored the fields separately, so another worker could see the new size with the old alignment. That gave a wrong executable in about 1 of 1000 runs of one generic program with two threads. For these types, a depth limit of 200 replaces the marker.

#### 4.4.4 Values of parameter type

Inside a generic body, a value of type `T` has unknown size and unknown register class. It is classed as an aggregate and always lives in memory. See 4.8.

#### 4.4.5 Parallel signatures

Impl headers and fields are resolved serially. Function signatures are then resolved in parallel, 256 functions at a time, with `min(threads, n / 512 + 1)` workers.

- Each worker appends parameter types to a private list and publishes it with **one** atomic bump per 256 functions, then adds the base to each function's start index.
- Array lengths may need constant evaluation, which writes shared tables. A signature that needs it is set aside and resolved serially afterwards. Type aliases are resolved beforehand for the same reason.

*Effect.* M1 Pro, m1, 8 threads. Parallel resolution took signatures from 16.8 to 13.4 ms. Batched publication took the function-signature part from 5.6 to 1.6 ms.

*Pitfall.* Before batching, the shared counter sat on a cache line next to pointers that every thread was reading. That one line made the phase 3.5 times slower.

### 4.5 The body pass

This is half of all time and the heart of the design. One recursive-descent walk over a body's tokens does name lookup, inference, checking and IR generation. Nothing is stored between tokens and IR.

#### 4.5.1 Local names

`scope[symbol]` holds the index of the current binding plus one. Entering a binding saves the old value on an undo stack; leaving a block unwinds the stack to a mark. Lookup is one array read, with no hashing and no walk over scopes. The array has one `u32` per symbol and per worker, and is never cleared as a whole.

#### 4.5.2 Value representation

An expression returns `E { ty: u32, v: V }`, 20 bytes, where `V` is one of:

| Variant | Meaning |
|---|---|
| `Unit` | no value |
| `S(ref)` | scalar |
| `F(ref, ref)` | fat pointer: address and length |
| `M(ref, off)` | aggregate rvalue in memory at `ref + off` |
| `L(ref, off)` | memory place at `ref + off` |
| `Var(local)` | local variable as a place, not yet read; a fat pointer uses `local` and `local + 1` |
| `J(cond, t, f)` | pending boolean: a condition plus labels already branched to when true or false |
| `Done` | aggregate already written to the requested destination |

Laziness is the point. `Var` is read only when a value is needed, so assignment and `&x` see a place. `L(ref, off)` accumulates field offsets at compile time, so `a.b.c` emits nothing until the final load. `J` lets `&&`, `||`, `!` and `if` share branches without materialising booleans.

#### 4.5.3 Expected types and destinations

`expr(want, dst)` receives the expected type, or "none", and optionally an address for an aggregate result.

- Literals take the expected type at once, so few inference variables are created.
- Struct, tuple and array literals write each element directly into `dst + offset`. A call passes `dst` as the hidden return address.
- `if`, `match` and `loop` allocate a merge slot of two fresh locals: a scalar uses one, a fat pointer both, an aggregate uses the first as memory.

The expected type is dangerous when pushed too far; three of the worst bugs came from here. Rules that hold now:

- Before descending into a primary expression, look at what follows it. If a `.`, `[`, `as` or a comparison follows, the expectation does not apply to the primary, so drop it. Bracket distances make this look-ahead constant time.
- Under `&`, the expected pointee is only a hint. `&[1, 2]` may be expected to be `&[T]`, but the operand is an array. Keep "hint passed down" and "type arms are coerced to" apart.
- For a generic call, the expected result type is unified last, and only if nothing else determined the type.

#### 4.5.4 Inference

A per-body table holds variables and partly known types: `IntVar, Var, Link(type), Tuple, Array, Slice, App`. A type with bit 23 set indexes this table.

- `sh(t)` follows links at the head of a type. It is called constantly and begins with the one-bit test, so known types cost nothing.
- `unify(a, b)` compares ids first. If both are global and differ, they are different types. Otherwise link a variable, or recurse.
- There is no undo, because nothing in this subset has to try alternatives. There is no occurs check either; behaviour on programs that build an infinite type has barely been tested.
- IR instructions store types as they are, including variables. At the end of the body, one loop resolves each table entry, defaulting integer variables to `i32`, into an array `ltres`. Codegen translates a type with bit 23 set through `ltres`. The IR is never patched.
- Field access, method calls and register class need a known type at that point, otherwise the compiler reports "type annotations needed". Rust requires the same for the first two, but not always for the last (section 8).

#### 4.5.5 Evaluation order

Rust's order is not source order in a few places. Instead of building a tree, move the token cursor:

- **Assignment:** Rust evaluates the right side first. Parse the left side to learn its type. If that emitted IR, truncate the IR to where it was, evaluate the right side, then move the cursor back and parse the left side again. A plain local on the left emits nothing, so the common case has no rework.
- **`let`, `match` and `for` patterns:** skip the pattern, evaluate the initialiser, go back to the pattern, then continue after the initialiser.
- **An operand read before it changes:** `x + { x = 5; x }` must use the old `x`. A local is returned as a reference to the variable, not a copy, so this could go wrong. Record the position of each local's last modification and of the last store or call. If an operand was modified between its evaluation and its use, set a flag, finish, and **compile the whole function again** with eager copies. This is very rare, so the check costs little and the common path has no copies.

#### 4.5.6 Control flow

- A block's reachability is tracked by a `dead` flag. Labels count references, and a label without references is not bound.
- `&&` and `||` alias one label to another instead of emitting jumps to jumps.
- `match` tests arms in order. The tag of an enum in memory is loaded once into a local. There are no jump tables and no decision trees.
- `for i in a..b` tests once before the loop and once at the bottom, and the loop variable is the counter itself. `a..=b` tests for equality before incrementing, so that it stops at the maximum value.

#### 4.5.7 Constants

Consts and statics go through the same body pass in a constant mode, where integer operations fold. Anything that does not fold to a scalar leaves IR, which a small interpreter runs, with a limit of 50 million steps. A const that is already evaluated is memoised.

### 4.6 IR

One linear array per function, reused between functions. An instruction is 16 bytes:

```
struct Inst { op: u8, uses: u8, x: u16, ty: u32, a: u32, b: u32 }
```

`uses` saturates at 255, which means "never free". An operand is a tagged `u32`, 3 bits of kind and 29 of index:

| Kind | Operand |
|---|---|
| 0 `TMP` | result of instruction *i* |
| 1 `LOC` | value of local *i* |
| 2 `IMM` | 29-bit signed constant |
| 3 `BIG` | entry in a table of 64-bit constants |
| 4 `ADDR` | address of local *i* in the frame |
| 5 `OBJ` | address of static object *i* |

Constants, locals and addresses therefore never need instructions of their own.

**Opcodes.** The order matters, see 4.2.1.

```
MUL DIV REM ADD SUB SHL SHR AND XOR OR     checked        WMUL WADD WSUB   wrapping
EQ NE LT GT LE GE   NEG NOT WNEG   CAST    SET local      LOAD STORE
PADD  ptr + constant       FIELD  ptr + offset of field, layout not yet known
ELEM  ptr + index * size   COPY FILL       CHKIDX CHKLE   bounds checks
CALL CALLG RET2            LABEL JMP BRT BRF   RET RETG    SIZEOF TRAP
```

`x` holds a placement hint in its low 14 bits and two flags:

- Hints 1-8: "please put this in argument register 0-7". Hint `16 + n`: "please put this in local *n*'s register". The builder sets them when it sees that the last instruction's result is about to become an argument or be assigned. This avoids register moves without look-ahead in codegen.
- `FUSED` (bit 14): a comparison used only by the branch right after it. Codegen emits nothing for it and lets the branch do the comparison.
- `CROSS` (bit 15): a temporary used after a label or a call. **The builder turns it into a local.** Temporaries therefore never live across a label or call, codegen has no register state to merge at labels, and nothing needs saving around calls.

**Local record**, 36 bytes: `ty, start, end, weight, call_s, call_e, last_mod, loopid` (`u32` each), `depth, flags` (`u8`). Each use updates `end`, sets `call_e` to the number of calls so far, and adds `8^min(loop depth, 5)` to `weight`. If the use is in a deeper loop than the definition, `loopid` records the outermost loop entered since. This is all the liveness analysis there is.

Averages on m1 (current state): 25.6 IR instructions per function, 0.31 per body token, and 1.61 machine instructions per IR instruction.

### 4.7 Code generation

One forward pass over the IR selects instructions, allocates registers and writes encoded 32-bit words into the worker's code buffer. It runs immediately after the body pass, on the same thread, while the IR is in cache.

#### 4.7.1 Registers (arm64)

| Registers | Use |
|---|---|
| x0-x7 | arguments and results. In functions without calls, also homes for locals |
| x8 | address scratch, and the hidden result address at calls |
| x9-x12 | temporaries |
| x13-x15 | locals not live across a call |
| x16, x17 | operands loaded from memory, constants |
| x18 | never used (reserved by the platform) |
| x19-x28 | locals live across calls |

#### 4.7.2 Choosing homes for locals

Each scalar local gets one register for its whole life, or a frame slot.

```
sort locals by start, only if the builder created any out of order
for each local not in memory:
    if loops[loopid].end > end: end = that; call_e = calls at the loop's end   // live around the loop
    crosses = call_s != call_e
    if not crosses: try x13-x15 (and unused x0-x7 in functions without calls)
    if none:        try x19-x28
    a register is free if the end of its last occupant is before this start
    if none:        among x19-x28 and this local, the one with the least weight goes to the frame
```

Locals whose address is taken, and aggregates, always live in the frame. In a function without calls, parameters stay in the registers they arrive in.

On m1 (current state), 278,482 of 289,080 candidate locals get a register, 96%, and **no temporary is ever spilled**.

#### 4.7.3 Temporaries

The state of temporary *t* is `Dead`, `Reg`, `Slot` (spilled) or `Addr` (base register plus offset, not yet computed). Take the lowest free register of x9-x12; if none is free, spill the oldest temporary. When the use count reaches zero, the register is free.

- The number of spill slots is not known in advance, but frame offsets depend on it. Assume zero. If a spill happens, generate the function again with enough slots. Use counts are saved beforehand and restored.
- **Lazy addresses.** `PADD`, `FIELD` and constant `ELEM` produce an `Addr` instead of an `add`, and the offset ends up in the load or store. If the base is a local's register and that local is about to change, compute the pending addresses first.
- A constant offset becomes part of the memory instruction if it fits: a 12-bit unsigned offset scaled by the access size, or a 9-bit signed one. Larger offsets are added into x8 first.

#### 4.7.4 Checks and branches

- 32- and 64-bit add and subtract: the flag-setting form, then a conditional branch to a cold trap. 8- and 16-bit: compute in x8, compare it with its own sign- or zero-extension, trap if different. Multiplication: widen and compare (32-bit), or compare the high half (64-bit).
- Small values are kept in canonical form: extended to 32 bits according to their signedness.
- Comparisons with zero followed by a branch become `cbz` or `cbnz`.
- Traps sit after the function body. Each site has its own `bl panic`, so the return address identifies it. The shared panic routine is two instructions that call `exit(101)`.
- Forward branches go into a list and are patched at the end of the function. Conditional branches reach 1 MB; a larger function is rejected.

#### 4.7.5 Calls

Internal convention: scalars in x0-x7, fat pointers in two registers, unit types in none, aggregates by address of a copy made by the caller, `repr(transparent)` types as their field, `Box` as its pointer, enums like `Option` as their content if a null of that is the other variant (`G::inner`; in memory inside a body, `moves` in fx.rs says how they travel, or that only the instance knows), aggregate results through x8, further arguments in 8-byte stack slots. Outgoing stack arguments have a fixed area at the bottom of the frame.

Frame, from low to high addresses: outgoing arguments, memory locals, evicted locals, spill slots; then the saved x29, x30 and callee-saved registers, which are pushed first. A function without calls and without callee-saved registers saves nothing.

Aggregates are copied with 32-byte `ldp`/`stp` of vector registers, in a loop above 128 bytes.

#### 4.7.6 Batching

Consecutive functions form a batch until `sum(40 + body tokens) > 6000`. Workers take batches from an atomic counter. A batch records its worker, the range of code words and the range of relocations. On m1, a batch averages roughly 50 functions **[Estimate from average function size]**.

A relocation is 8 bytes: word offset and target. The top 2 bits of the target give the kind: call to a function or instance (bit 29 tells which), address of an object, or panic.

### 4.8 Generics through one shared IR

#### 4.8.1 The decision

Repeating phases artificially on k100 (M1 Pro, handover build, 1 thread, body phase 17.66 ms) showed that an extra run of the front end costs 7.6 ms and an extra run of codegen 3.7 ms, including a copy of the IR. So recompiling a generic body from tokens for every instance, as C++ and Zig do, would cost about three times as much as re-running codegen alone. Checking once also matches Rust's rules. The factor of three was a prediction; 4.8.6 gives the measured result.

#### 4.8.2 Checking a generic body

Parameters are ordinary global types (`Param(i)`; the impl's parameters come first, then the function's). The body is checked once with `T` opaque. A value of type `T` is classed as an aggregate in memory. Where the instance matters, the IR says so:

| Situation | IR |
|---|---|
| Offset of a field whose layout depends on `T` | `FIELD` with the aggregate type and field number |
| Element of `[T]` | `ELEM` with the element type |
| `size_of::<T>()` | `SIZEOF` with the type |
| Call with arguments of type `T` | `CALLG`: each argument carries its type; if the type is a parameter, the operand is the address of the value |
| Result of type `T` | flag `GRET`: the caller expects it in memory, whatever its register class |
| Returning `T` | `RETG`: type, address of the value, saved result address |
| Parameter of type `T` | flag in the parameter list: the incoming registers must be stored to this local |

Codegen decides per instance whether such a value travels in no register, one, two, or by address, and emits the loads or stores around it.

#### 4.8.3 Parameter-dependent types in one table

*Problem.* The first version copied the IR per instance and rewrote every type in it.

*Mechanism.* After checking a generic body, walk its IR once. Replace every type that contains a parameter with an index into `ltres`, the table that already holds resolved inference variables. Give each distinct type one entry; a linear search with a one-entry memory suffices. The type arguments of each generic call become one interned tuple type, which is also an entry.

To make an instance:

```
copy the IR arrays into the worker's reused buffer            // plain memcpy
for each entry of ltres: entry = substitute(entry, type arguments)
expand T-typed parameters into register assignments
run the ordinary code generator
```

Codegen already translates local type ids through `ltres`, so it needs no other change, and nothing in the instruction stream is rewritten.

*Effect.* Ryzen, `3b41d32`, `-j 1`: the program with eight instances per body went from 42.7 to 38.4 ms. With one instance there was no change.

#### 4.8.4 Arena copies

*Problem.* Handing the finished IR buffers to the instance phase left every later generic function with empty vectors: growth, `malloc` and page faults, each time.

*Mechanism.* Copy the ten arrays exactly into one shared bump arena and keep only slices. The body pass retains its warm, already grown buffers.

*Effect.* Ryzen, `8365caa`, `-j 1`: one instance per body 24.65 to 20.11 ms, eight instances 47.9 to 43.3 ms. No change without generics.

#### 4.8.5 Type arguments and worklist

- **Receiver shortcut.** In `impl<T> Vec<T>`, the impl's parameters are exactly the arguments of the receiver's type. The flag "applied to its own parameters in order" (4.4.1) detects this. Copy the arguments from the receiver, without fresh variables or unification. Fields accessed through `Self` need no substitution either. Effect: Ryzen, `ec948d2`, `-j 1`, -5.8% with one instance and -5.7% with eight.
- **Instance key:** `(function, interned tuple type of all arguments)`, two integers. A 256-entry direct-mapped cache per worker sits in front of the locked global map. A new key appends to the instance list.
- **Worklist.** After all bodies, workers claim instances by advancing a counter with compare-and-swap. Generating one may append more. Termination needs care: a worker announces itself busy *before* looking for work, and leaves only when it was the last busy worker and the list is exhausted.
- Each instance records its depth; beyond 128 the compiler reports runaway recursion.

#### 4.8.6 Measured result

Ryzen 9 7950X, plain, `-j 1`, minimum of 21 runs, ms. The workload has about 1,970 generic functions. "By hand" is the same program with every instance written out as ordinary code.

| | 1 instance, generic | 1, by hand | 8 instances, generic | 8, by hand |
|---|---|---|---|---|
| `729d017`, before 4.8.3-4.8.5 | 24.59 | 13.84 | 49.14 | 66.29 |
| current | 18.20 | 13.60 | 35.76 | 63.43 |

- **An extra generic instance is about 2.8x cheaper in total than hand-written code**: seven extra sets cost 17.6 ms against 49.8 ms. In the body phase alone it is about 2.2x cheaper, a figure reported from the same work whose raw runs are not in the experiment log.
- With only one instance per body, the generic form costs 1.34x the hand-written one (1.78x before).
- At `-j 8` (25 runs), the eight-instance program went from 39.1 to 17.0 ms.
- Keeping `T` in memory costs code size: 4.76 MB against 3.77 MB of machine code for the eight-instance program, 26% more (current state).

### 4.9 Linking

#### 4.9.1 Layout and determinism

*Problem.* Which worker compiled a function, and in which order instances and string literals were first met, changes from run to run. The output must not.

*Mechanism.* Batches of ordinary functions are laid out in source order. Then walk their relocations breadth-first: whenever one refers to an instance not yet placed, append it, and its relocations are visited in turn. Give string literals their addresses in the order of first reference in the same walk. Literals used only by dead code disappear.

The output is byte-identical for every thread count and on both host machines.

#### 4.9.2 File layout

```
0x000   Mach-O header and load commands, padded to 0x400
0x400   code batches, then instances
        import stubs, 12 bytes each: adrp x16; ldr x16; br x16
        panic routine: mov w0, #101; bl exit
        read-only byte objects and string literals, then pad to 16 KB
text    import pointers (8 bytes each), then statics, aligned objects and objects with pointers; pad to 16 KB
dend    fixup chains, imports, names  (__LINKEDIT)
sig     code signature
```

- All-zero objects over 4 KB without pointers take no file space; they come after the data in memory only.
- Load commands, in order: `__PAGEZERO`, `__TEXT` (sections `__text`, `__const`), `__DATA` (`__data`), `__LINKEDIT`, `LC_DYLD_CHAINED_FIXUPS`, `LC_LOAD_DYLINKER`, `LC_MAIN`, `LC_LOAD_DYLIB` for libSystem, `LC_UUID`, `LC_BUILD_VERSION` (platform 1, minimum and SDK version 11), `LC_CODE_SIGNATURE`.
- Data pointers use chained fixups, format 6: a pointer slot holds the target's offset from the image base, and bits 51 and up give the distance to the next slot in the same 16 KB page, in units of 4 bytes. An import slot has bit 63 set and holds the import's index.
- Text is limited to 120 MB, so that every direct call reaches its target.

#### 4.9.3 In-place linking

*Problem.* Copying 11 MB of code costs page faults for the new image as well as the copy.

*Mechanism.* Every code buffer keeps 0x400 bytes free in front. If one worker generated all code, contiguously and in order, the linker writes the header into that gap, relocates in place, and appends stubs, data, fixups and signature behind the code. Clear anything that abandoned codegen attempts left after the end. Otherwise, allocate a new image and copy and relocate the batches in parallel.

*Effect.* Ryzen, `ba84803`, m1, `-j 1`: link 8.4 to 4.2 ms, total -1.5%.

#### 4.9.4 Signature

The signature is a SuperBlob (magic `FADE0CC0`) with one CodeDirectory (`FADE0C02`, version `0x20400`, flags `0x20002`, page size 2^14, SHA-256), all fields big-endian. It holds an identifier and one hash per 16 KB page of everything before the signature. The last page is hashed at its true length, without padding. No symbol table is needed.

- **Lanes.** The SHA-256 instructions have a latency of several cycles but can start more often. Hash **two pages at once**, interleaving the rounds, to fill the gaps. Write the function generically over the number of lanes. M1 Pro, measured in isolation on 10 MB: 7.3 ms for a simple loop, 3.2 ms with unrolling and two lanes. x86-64 uses SHA-NI.
- Workers take two pages at a time. Below 16 pages, use one thread.
- **UUID.** The loader requires one. Hash the list of page hashes, put the first 16 bytes into the header, then hash page 0 again. The UUID is then a reproducible function of the content.

#### 4.9.5 Writing

Build the image in memory, delete the old file, create a new one with mode 0755, and issue one `write`. Do not overwrite a file in place on macOS: if an old instance is still running, new runs of that file are killed. The first run of a new executable on macOS costs about 240 ms in the operating system, whoever made the file. That is not part of any figure here.

### 4.10 Errors

- An error is raised by unwinding with a payload `(token index, message)`, without running the panic hook. Each function body is compiled under one catch. Success paths carry no error values and need no checks for them.
- Errors go into a shared list, get sorted by place, and all are printed, as rustc does. The order is the same for every thread count.
- A failed body leaves the worker's state inconsistent, so replace it with a new one.
- Positions come from lexing the chunk again (4.2.1).

This is fast because an error ends the reading of a body. The other errors are found afterwards, once one is certain: `recover.rs` reads that body again, each time without the parts that were wrong.

An error in a declaration ends the first go over the crate, because all that comes later relies on the declarations. Then the crate is read once more, leniently (`lenient.rs`): the error of each declaration is kept and the others go on. A wrong type or bound is replaced in the tokens by one that nothing is known of, and the declaration is read again. A declaration made of several parts is checked again without the part that failed (`Fx::piece`). Errors that only follow from others are left out: those that name the unknown type or a lost declaration, and those that rustc does not tell beside certain others (`G::take_kept`). In doubt nothing is said. This go writes nothing, and the error that ended the first one is told if it finds none.

### 4.11 Profile-guided optimisation

*Why it matters here.* There is no hot spot: after the lexer, no function takes more than about 12% of samples, and none in the body pass more than 4.3% (M1 Pro, `9679101`). About 39% of the front end's instructions are stack traffic, register moves and calls. PGO removes much of that by inlining the frequent paths.

*Effect.* About 9% less time on one thread and 6% on eight, on the Ryzen (table in 1.3). For m1 there, `-j 1`, whole process in user mode, `23a91b4`:

| Per token | Plain | PGO | Change |
|---|---|---|---|
| Instructions | 341 | 279 | -18% |
| Cycles | 179 | 164 | -8.9% |
| Branch misses | 2.39 | 2.46 | +2.9% |

The control compiler gains about as much (928 to 851 ms), so the ratio between the two hardly changes.

*Recipe.* It takes about 16 s on the Ryzen and 29 s on the M1 Pro. Nearly all of that is the two compiler builds; the training takes under a second on the Ryzen.

1. Build with `-Cprofile-generate`, with LLVM's atomic counters, without value profiles, link-time optimisation or debug info.
2. Run it on 66 small programs at 1 and 4 threads: the test suite, plus 16 generated programs covering normal code, huge functions, tiny functions, many types, wide matches, imports, one big module, generics, traits and fuzz programs.
3. Merge with an `llvm-profdata` of the same LLVM version as the compiler.
4. Build with `-Cprofile-use`. Link-time optimisation gains nothing measurable here on the Ryzen; on the M1 Pro one generic file was 1.5-2.5% slower without it, which is near the noise.
5. For a release, check that the output equals that of a plain build.

*Pitfalls.*
- **Never train on the benchmark.** Training on k100, on the tests or on a different generator's programs gave -16.3%, -16.3% and -13.5% on m1's body pass, so the gain is not fitting to one input. State the training set with every result.
- Setting `RUSTFLAGS` replaces flags from the configuration file, including `target-cpu=native`, which silently removes the AVX-512 lexer.
- Turn link-time optimisation and debug info off with `rustc` flags, not through Cargo's profile settings. Those are part of the symbol names, so the profile then silently matches nothing. Fail the build when LLVM reports functions without a profile.
- Do not reuse an old profile. It made newer code look 0.8-1.5% slower after two commits to the compiler and 3-6% after seven, and saved only 5 s.
- Other training programs shift the result by up to 0.4% on ordinary files and 1.5% on generic ones (Ryzen, 4 other seeds). Ignore smaller differences.
- Parallel runs give slightly different counts each time, and therefore a different binary. For reproducible builds, take counts from serial runs, and use parallel runs only for functions that serial runs never enter.
- Code grew from about 171 KB to 480 KB in the experiment.
- PGO changes which source-level optimisations pay. Judge later changes on PGO builds.

### 4.12 Traits

Added last, in `23a91b4`: trait definitions, impls and bounds with static dispatch, associated types and consts, traits with parameters, blanket impls, operators, and `Copy` and `Clone` with derive.

- A trait is a generic item whose parameter 0 is `Self`. A provided method is an ordinary generic function. Nothing new is needed for checking once and instantiating many times.
- A trait reference is `(trait, one interned type)`, so comparing or hashing it is comparing two integers.
- Impls are indexed by `(trait, outermost type constructor of Self)`, with a separate chain for blanket impls.
- Method lookup runs the existing path first. That result is final if it finds an inherent method whose name no trait uses. Everything else is out of line.
- Calls to generic functions queue their bounds. Nearly all are decided at once; the others wait on one inference variable each and cost one comparison until it is known.
- Codegen resolves a trait method to an impl per instance, through a memoised selection.
- Associated consts that depend on parameters are kept as IR and interpreted per instance.
- Values whose type is still unknown live in memory until a later statement fixes it.
- The type and instance tables have lock-free lookups. This alone took a generic program with 8 instances from 16.9 to 11.2 ms at `-j 8` (Ryzen, plain).

*Cost for programs without traits.* Ryzen, `-j 1`, PGO, before (`b2e0b12`) and after: m1 225.3 to 227.1 ms, k100 22.16 to 22.22 ms, generic programs 1.2-1.5% faster. Differences of this size are within the noise between builds. Plain builds showed +1.0% to +1.4% on m1 and k100. 100 more impls per trait, or 100 more traits in scope, cost nothing measurable.

*Cost of using traits.* The same program with traits, and expanded by hand into code without traits or generics (1.7 to 3.8 times as many lines). Each generic is used with one type, the worst case for sharing. PGO, `-j 1`; the two machines must not be compared:

| | Traits | By hand | Change |
|---|---|---|---|
| Basic traits, first version (`23a91b4`, Ryzen) | 14.69 ms | 11.45 ms | +28% |
| Plus associated types, trait parameters, blanket impls (`23a91b4`, Ryzen) | 16.33 ms | 12.97 ms | +26% |
| Basic traits, now (`730a98b`, M1 Pro) | 13.94 ms | 11.78 ms | +18% |
| Plus associated types and so on, now (`730a98b`, M1 Pro) | 15.16 ms | 13.11 ms | +16% |

At `-j 8` the gap is larger, +39% and +33% (4.74 against 3.40 ms, 5.39 against 4.05). These programs use traits far more densely than ordinary Rust.

*Where the time had gone.* Bounds were proved up to three times (method probe, call, codegen), each time from scratch. Type lists were built on the heap. The IR was copied for each instance, and each inference variable of a generic body was substituted again for each instance.

*What helped,* on the basic traits program (instructions, plain, M1 Pro, unless stated):
- Method probes share the memoised selection, and create no inference variable when `Self` is known: -5%.
- Type lists of up to 8 live on the stack and are compared by hand: -4%.
- Bounds that are literally in scope, or on known types, skip general selection: -1.5%.
- A trait call on a known type goes straight to the impl's function: -1.5%.
- Instances read the shared IR in place, through a read-only view, instead of copying it: -0.4% time with one type per generic, -1% with eight (Ryzen).
- Several threads: 16 separately locked parts of the type table took signatures of r1m from 10.5 to 4.3 ms at `-j 8`.

*What did not help.* Copying the finished code of an earlier instance whose types have the same shape: 1-3% fewer cycles with 8 types per trait, but 1.5-3.5% more on other generic programs.

*Part of the gap may be the control.* The expanded program holds three or four near copies of each function, which the branch predictor learns: 0.49 misses per token against 1.08 in ordinary code. **[Inference]** The least that seems reachable is about 7% **[Estimate]**.

*Pitfall: publish shared data as one word.* The size and the alignment of a type's layout were stored separately in a table that others read without a lock. About one parallel compilation in a thousand produced wrong code, only on some inputs. Repeating each input a few times did not show it; thousands of runs did, and ThreadSanitizer reported it in a single run. Pack such a value into one word and store it after everything it refers to.

### 4.13 Closures

*Problem.* A closure's value is created before its body, but what it captures, and how, is known only after the body has been checked: captures are places such as `a.b.0`, and types decide whether a use borrows, copies or moves.

*Solution.* Compile the body at once into an IR buffer of its own, while sharing scopes and inference state with the enclosing function. A use of an outer variable emits a placeholder. Afterwards one walk over the finished IR derives the captured places, their modes and the `Fn` kind, turns the placeholders into loads from the environment, and only then creates the value in the outer body.

- A closure is then treated as an instance of a generic function whose arguments are those of the enclosing function. Closures in generic functions need nothing more, and an unused closure costs no code.
- Scanning the tokens for captured names first was rejected: names say nothing about modes or fields, so the analysis would still be needed. The scan alone cost 1.0-1.5% of compile time on closure-heavy files; the analysis costs 2.5-2.7%.
- Closure-heavy code compiles 11% slower than the same program written out by hand (12.57 against 11.31 ms, `730a98b`, M1 Pro, PGO, `-j 1`).

### 4.14 Drop

*Problem.* Whether a value is still there at the end of a scope depends on every path to that point, including loop back edges that have not been read yet. In a generic body it is not even known whether the type needs dropping.

*Solution.*
1. While reading, a stack records what is due. The end of a scope and every jump out of it emit a `DROP` per entry. Marks without code note where a value is initialised and moved.
2. Afterwards, a forward dataflow over the finished IR with two bits per value, "may be there" and "may be gone", turns each `DROP` into nothing, a plain drop, a drop behind a flag, or one per field. It runs only for bodies that have both drops and moves.
3. Codegen decides per instance: dropping a type that needs none is no code. Recursive drops are functions generated on demand, one per type.

- Only values whose two bits differ at some `DROP` get a run-time flag. Flags for everything made 5-10% more code and took 2.5-5% more instructions to compile.
- All of it is off in a program without `impl Drop`, whose output is unchanged byte for byte.
- Drop-heavy code compiles 4% slower than with clean-up calls written by hand (14.06 against 13.50 ms, `730a98b`, M1 Pro, PGO, `-j 1`), and equally fast at `-j 8`.

*Pitfall.* Two independent sets of tests and about 5,000 random programs passed while a value moved on only some paths lost its `drop` whenever one of its fields was mentioned. The random programs only moved values. Once they also read, borrowed, matched and assigned to parts, they found this within minutes. Generate every use of a value, not only its creation and end.

### 4.15 Paying for features elsewhere

The features added 3.9% more instructions on k100, spread thinly over the body pass with no single cause. Instead of thinning out the new checks, look for work that every program does. All of this is M1 Pro, against `af6c4df`:

| Change | Effect |
|---|---|
| Emit variables and small integer literals directly in the operand parser: they are half of all operands | instructions -3.8% k100, -2.6% r100 |
| No 3 KB array cleared per function, no heap list per glob search | -2.1%, -1.5% |
| Look a name up as a type only where a type can matter | -1.0%, -0.7% |
| Check for the end of a chunk per SIMD block instead of per token | -0.4%, -0.3% |
| Own allocator without locks for short lists | `-j 8` time: r100 -13%, k10 -10% |
| Name table large enough for files around 1 MB; before, some were lexed twice | `-j 8` time: -10 to -15% on those files |
| Counter of new names on a cache line of its own | `-j 8` time: k100 -3.4% |
| Worker threads that live as long as the process | `-j 8` time: k10 -8%, k100 -3.5%, r100 -1% |
| Instances added under 16 locks instead of one | `-j 8` time: r100cd -9%, r100 -2% |

Repeating a compilation inside one process hides start-up costs such as threads, `malloc` and page faults, which made up most of what was found at `-j 8`. Measure whole processes.

*On Linux* (EXPERIMENTS 29) the allocator crashed at first: it reused blocks for types that need more alignment, which arm64 does not notice. Fixed; all of this has now been run there, but the changes were not timed one by one.

---

## 5. What did not work

| Idea | Result | Machine and state | Lesson |
|---|---|---|---|
| Split the front end from codegen: `fx` for N functions, then `cg` for N | No gain for N from 1 to 4096 | M1 Pro, `9679101` | fusing is as good and simpler |
| Same on x86-64, to spare the 32 KB instruction cache | Best case -0.7% time, although L1 instruction misses fell 35% | Ryzen, against `729d017` | **instruction-cache misses are cheap here**; do not optimise for them |
| The same again on e567eb82, whose hot code is twice as large | Misses -9 to -25%, cycles at `-j 1` 0 to -1.4%, time the same; r100 at `-j 8` +11% and more | Ryzen 7950X, EXPERIMENTS 42 | still so |
| Branch-free lexer: all tokens through one table probe | 110 ms against 76; 139 instructions per token against 67 | M1 Pro, `9679101` | fewer branches do not repay twice the instructions |
| Two more lexer redesigns with identical tokens | slower | M1 Pro and Ryzen round | the lexer is finished |
| Smaller machine code: `opt-level=s`, inline limits, cold paths moved out | -0.7% to +5% total | experiment 16 | size is not the limit |
| Expression value packed from 20 bytes in memory to two registers | Failed store forwards 28.8M to 20.0M; time unchanged | Ryzen, against `729d017` | an event count is not a cost |
| Scratch vectors in reserved memory without capacity checks | m1 -0.8%, k10 +10% | Ryzen, against `1af8e17` | extra mappings hurt small inputs |
| The same with all buffers page-aligned | m1 +2.4%, generic program +9% | same | equal alignment causes L1 set conflicts |
| Type lists on the stack, cache for applied types | 4% fewer instructions, same time | Ryzen, against `3b41d32` | |
| Registers for values + one flat expression loop + cold paths out of line | -8% body cycles (M1 Pro), -5.1% process cycles (Ryzen) on plain builds; **only 1-2% on top of PGO** | experiment 16 | hand inlining does PGO's work; not adopted |
| Cold paths out of line alone | -0.4 to -1.0% body cycles (M1 Pro), +3.2% cycles (Ryzen) | experiment 16 | did not shrink hot code |

**Conclusions that were later overturned:**

- "A third of body time is cold branches and caches, so a reorganisation could recover it." It is mostly the price of new input. Replaying a function many times also trains the branch predictor on that exact token sequence.
- "Code size will matter more on x86-64." Misses do rise, but removing them gained nothing, and PGO adds misses while saving time.
- "A generic instance is 3x cheaper than recompiling from tokens." Measured: about 2.2x in bodies and 2.8x in total, after three rounds of fixes. The first implementation was only about 2x cheaper in total, on the M1 Pro.

**The floor of this design.** Compiling one function repeatedly, fully warm, takes 65 cycles per body token against 95-97 for functions never seen before (M1 Pro, k100). So even perfect locality and prediction would gain only about 1.5x in the body pass. Nothing tried supports a 2x faster cold build. This is a failure to find it, not a proof that it is impossible.

---

## 6. Method

### 6.1 The workload

Speed per token depends strongly on what the tokens are. m1 comes from a generator (seed 1, 1,000,000 code lines, profile "normal") whose targets were measured on 36 real crates with 790,072 code lines. The current generator no longer reproduces these files exactly (checked on k10), so regenerating gives a similar file, not the same one.

| m1 | Measured | Real Rust (36 crates) |
|---|---|---|
| Physical lines / code lines | 1,571,529 / 1,048,852 | |
| Bytes | 54,957,876 | |
| Tokens (derust's count) | 7,245,057, of which 5,483,090 in bodies | |
| Tokens per code line | 6.91 | 7.04 |
| Bytes per code line | 35.95, of which 9.07 indentation | 35.5, of which 9.0 |
| Comment / blank lines per code line | 0.40 / 0.10 | 0.43 / 0.17 |
| Functions | 67,199; 64 per 1000 code lines | 65.9 |
| Free functions / with `self` | 12.3% / 71.2% | 10% / 74% |
| Impls, structs, enums per 1000 code lines | 16.7, 6.65, 2.0 | 19.8, 6.9, 2.0 |
| `use`, consts, modules per 1000 code lines | 20.9, 4.8, 3.9 | 22.6, 4.6, 3.4 |
| Modules, deepest nesting | 4,049, 4 levels | |
| Distinct types in the compiler's table | 9,840 | |
| Output | 1,722,444 IR instructions, 11,087,812 bytes of code, 11,343,729-byte file | |

**Function size** (measured / real Rust):

| | mean | p10 | p25 | p50 | p75 | p90 | p95 | p99 |
|---|---|---|---|---|---|---|---|---|
| Code lines | 13.4 / 11.8 | 3 / 3 | 3 / 3 | 6 / 6 | 14 / 11 | 29 / 24 | 45 / 38 | 105 / 88 |
| Tokens | 94 / 84 | 17 / 18 | 24 / 26 | 43 / 44 | 95 / 84 | 202 / 169 | 322 / 263 | 788 / 621 |
| Expression nodes | 31.5 / 22.3 | 2 / 3 | 4 / 4 | 12 / 8 | 32 / 21 | 73 / 49 | 118 / 82 | 299 / 202 |
| Calls | 5.1 / 5.0 | 0 / 0 | 0 / 1 | 2 / 2 | 5 / 5 | 12 / 11 | 20 / 18 | 55 / 46 |

**Expression kinds, per 1000 nodes in m1** (generator target in brackets):

| Kind | | Kind | | Kind | |
|---|---|---|---|---|---|
| one-segment path | 303 (355) | `+ - * / %` | 19 (12) | `match` | 12 (20) |
| literal | 132 (65) | block | 18 (22) | `return` | 11 (16) |
| method call | 91 (135) | `=` | 15 (12) | constructor call | 9.5 (30) |
| field access | 79 (80) | `if` | 14 (18) | unary `*` | 7.6 (8) |
| longer path | 73 (60) | cast | 27 (8) | struct literal | 6.6 (10) |
| function call | 59 (60) | comparison | 26 (15) | loops | 5.9 (7) |
| `&`, `&mut` | 22 (24) | index | 21 (14) | `&&` `\|\|` | 5.9 (6) |

**Token mix of k100** (own count): punctuation 30%, identifiers 28%, brackets 24%, keywords 13%, numbers 4.4%, strings and characters 0.3%. 300,929 words, 8,591 distinct; the commonest 256 cover 71% of occurrences.

**Known bias.** m1 has about 40% more expression nodes per code line than real Rust, too many literals and casts, and too few method calls and matches. It has no traits, generics, closures or macros, which is why r100 and r1m exist (next paragraph). Lines per second is therefore probably somewhat pessimistic for this subset, and says little about full Rust.

**Default inputs: r100 and r1m.** Profile `real`, seed 1: the same generator with traits, generic items and their impls at the rates measured on the same 36 crates, and closer to
real Rust in function size and expression mix (1.72 nodes per code line; real Rust 1.47, m1 about 2.0). r1m has 1,049,746 code lines, 71,724 functions, 929 traits and 14,470 trait impls; 25% of its
functions need instantiation, with a mean of 1.9 instances (measured on r100; real programs 2.5-3.2). SPEC 13.4 has the full comparison and what is missing. The measurements in this report were made with m1 and k100.

**To build an equivalent input:** draw function sizes from the table above; place 88% of functions in impls; assign each function a level from 0 to 5 and let it call only lower levels, so that the program terminates; compute types while generating; reuse names from a Zipf-distributed vocabulary with an average length of about 8 bytes; make everything reachable from `main`; add comments and blank lines. **Do not indent module contents**, or adapt the split rule in 4.2.5. The output must be accepted by `rustc`.

**Generics workload.** The same generic items used with K sets of type arguments, and the same program with every instance written by hand. K = 1 and K = 8, about 1,970 generic functions, 37,027 lines; 191,384 lines by hand with K = 8. Vary K separately from the number of uses.

### 6.2 Benchmarking rules

Decide with r100 and r1m. Use k100 and m1 as the control without traits, and the trait-heavy files in `target/bench/traits` as a stress test only.

1. **Compare minima of interleaved runs**: A, B, A, B, not A, A, B, B. Report the median too. Use 15-25 runs.
2. **Keep thermal and load effects out.** On the Ryzen, runs are pinned with `taskset`, one core for `-j 1`, and hold an exclusive lock that every other job on the machine also takes. At `-j 8`, pin to the 8 cores of one core complex; spanning both costs 12% on m1.
3. **Know the noise floor.** M1 Pro, shared: differences below about 3% in total time, or 1.5% in body cycles over 9 interleaved runs, are noise. On the idle Ryzen, 1% differences were repeatable over 25 runs.
4. **Prefer instruction counts for small changes.** They are almost exact, but only cycles and time decide. Several changes in section 5 saved instructions and no time.
5. **Check that the output is byte-identical** before comparing speed. This catches most mistakes in an optimisation.
6. **Test several sizes.** A change that helps m1 can hurt k10 through fixed costs.
7. **Time inside and outside the process are different.** The in-process clock excludes start-up and teardown of the address space. Compare compilers with the outside clock.
8. **Counters.** On Zen 4, count instruction-cache misses with `ic_tag_hit_miss.instruction_cache_miss`; the generic `L1-icache-load-misses` event reads about 30 times lower. On macOS, a process can read its own instructions and cycles through `proc_pid_rusage`, but branch misses need administrator rights.
9. **PGO training and benchmark inputs must be disjoint.** Apply the same recipe to both sides of a comparison.

### 6.3 Correctness

- **Differential testing.** Mini is a subset of Rust, so `rustc` is the oracle. Compile with `-C opt-level=0 -C debug-assertions=on -C overflow-checks=on -C panic=abort`, run both programs, and compare standard output and exit status. A Rust abort with "panicked at" corresponds to exit status 101.
- **Fuzzing.** A generator writes well-typed programs whose `main` prints checksums, with an option for programs that panic. Mix lengths: several bugs appeared only in programs of 600 lines or more. Fuzzing found seven root causes; three were silent miscompilation or a hang. Most came from look-ahead over tokens and from pushing expected types too far (4.5.3). The fixes cost 1.2% on m1 (Ryzen, 261.0 to 264.0 ms, `8ead3a9` to `43b2935`).
- **Determinism.** Compile k10, k100 and m1 several times with 1, 2, 3 and 8 threads and require one distinct hash per input. This also finds frequent data races. A rare one needs a stress run: the same input thousands of times at 2, 3 and 8 threads, compared with the output at one thread.
- m1's output has been checked for determinism, but not run against `rustc`.

---

## 7. Build order and checkpoints

Instructions per token are the best guide, because they depend little on the machine. "Token" means all tokens of the file. Unless noted, Ryzen figures are for `8ead3a9` and M1 Pro figures for `9679101`, both plain, one thread, m1.

| Step | Build | Expect per token | Source |
|---|---|---|---|
| 0 | Generator, oracle test runner, benchmark script | | |
| 1 | Source mapping, SIMD classification only | 11 instructions, 2.7 cycles | M1 Pro, measured |
| 2 | + loop over token starts | 21 instructions, 10.5 cycles | M1 Pro, measured |
| 3 | Complete lexer: symbols, bracket distances, literals | 67 instructions, 31 cycles; 76 ms on m1, run in isolation | M1 Pro, measured |
| | | 69 instructions, 37 cycles | Ryzen, measured |
| 4 | Item walk, imports, layouts, signatures | 12 instructions, 7 cycles | Ryzen, measured |
| 5 | Body pass: tokens to IR | 184 instructions, 92 cycles | Ryzen, measured |
| 6 | Codegen | 59 instructions, 33 cycles | Ryzen, measured |
| 7 | Linker with signature, single write | 7 instructions, 3 cycles | Ryzen, measured |
| 8 | **Complete single-threaded compiler** | **about 340 instructions, 180 cycles in user mode; 260 ms** | Ryzen, measured |
| 9 | Parallel lexing, signatures, bodies | 147 / 89 / 62 ms with 2 / 4 / 8 threads | Ryzen, measured |
| 10 | In-place linking, huge pages | m1 about -6%, to about 247 ms | Ryzen, measured |
| 11 | Generics: shared IR, type table, arena, receiver shortcut | no change without generics; 18.2 / 35.8 ms with 1 / 8 instances | Ryzen, current |
| 12 | PGO | 279 instructions and 164 cycles in user mode, against 341 and 179; 230 ms against 252 (with traits) | Ryzen, `23a91b4` |

**Intermediate targets if you simplify at first [Estimate]:**

- A byte-at-a-time lexer costs about 20% more lexing time (96 against 79 ms, M1 Pro, first versions). It is a reasonable start, provided the token format is final.
- Leave out per-worker caches until the parallel version works. They matter only with several threads.
- A first complete version of this design took 332 ms at 1 thread and 182 ms at 8 (M1 Pro, earlier m1 file of 1.52 million lines). If yours takes twice that, a data structure is wrong, not a constant factor. Look for per-node allocation, a stored tree, hashing of local names, or a type table lock taken on every expression.
- A conventional design with a boxed AST, on the same input, needed 795 instructions per token (M1 Pro, k100). That is the figure for having followed none of this.

**What to get right at the start, because it is expensive to change:** 4-byte tokens with bracket distances and no positions; dense ids for names and types; the type word with inline pointer levels; frozen tables before bodies; one reusable IR buffer per worker; types in the IR that may be local ids resolved through a table; layout decided by reference order, not by schedule.

**What can wait:** SIMD, in-place linking, huge pages, caches, PGO.

---

## 8. Known limits and open questions

**Limits in the current state**

- Tokens: 2^26 per bracket distance and symbol id, not checked in the serial lexer. Functions with more than 1 MB of code are rejected, as are programs with more than 120 MB of text and types over 2 GB.
- A value whose type is unknown when its instruction is emitted is an error, because the register class must be known. `let x = s.parse(); use_u32(x)` is legal Rust and would fail. The version with traits (4.12) handles this case, but still rejects a left operand whose type only a later statement settles.
- Some valid programs with moves and unusual control flow are wrongly rejected (between 0.1% and 3% of random ones, depending on the batch), mostly because the type of an expression that never finishes is not inferred as in `rustc` (`730a98b`).
- Two inherent impls of one generic type for different arguments cannot share a method name.
- Alternatives nested inside a pattern do not retry after a failed guard; top-level alternatives do.
- After a syntax error nothing else is looked at. Of a declaration that cannot be taken apart (`lenient.rs`) only the first error is told.

**Open questions**

1. **How much will full Rust cost?** Traits, closures and `Drop` cost 4-5% on programs that do not use them, before the savings in section 4.15. Macros, `dyn`, the standard library and borrow checking are still missing, so the figures here bound the core, not a Rust compiler.
2. **Can a cold build be 2x faster on one thread?** No tested idea supports it.
3. **Branch prediction.** Branch history is the leading explanation for the gap between warm and new functions, but it has not been measured in isolation.
4. **Serial phases.** The item walk, imports, impl headers and consts take about a quarter of the time at 8 threads (M1 Pro). Since then the first three are parallel (EXPERIMENTS 28).
5. **Duplicate instances.** Instances with equal layouts could share code if detected before codegen. Not built; on wasm the linker makes one of those whose code came out the same (`wasmlink::merge`), which saves size, not time.
6. **Not doing the work.** Caching machine code of unchanged functions, or skipping unused bodies of dependencies, promises more than any further tuning of a cold build **[Inference]**. Tokens already carry relative distances and no positions, which helps; symbol ids depend on lexing order, which does not.
