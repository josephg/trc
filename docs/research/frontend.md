# What makes the fastest compiler frontends fast

Evidence labels, used on every claim that matters:

- **[S]** read in source (file:line, relative to `reference/`)
- **[P]** published by the project or its author; not reproduced here
- **[M]** measured by us on this M1 Pro (method and caveats in section 5)
- **[I]** our inference. Treat as a hypothesis to test.

Revisions read: zig `93ba569b` (codeberg), carbon `428a0800`, go `01ca1818`, oxc `5fd81760`,
vox `b49cc734`, esbuild `f6058f83`. Citations are to these.

Path shorthand: `C/` = `carbon/toolchain/`, `Z/` = `zig/lib/std/zig/`, `G/` = `go/src/cmd/compile/internal/`,
`O/` = `oxc/crates/`.

## 0. The conclusions that should drive the design

1. **Lexing is not the bottleneck.** A plain scalar byte-at-a-time Rust lexer with interning runs at
   ~15 Mlines/s on one core and ~113 Mlines/s on 8 threads [M]. That is ~65 ns/line, against Carbon's
   1000 ns/line *target* for semantic analysis [P]. SIMD lexing can save at most a few tens of ns/line.
2. **Opening files costs more than lexing them.** Warm `open+read` is ~18 us/file single-threaded; lexing
   and interning the median 3.9 KB crate file takes ~8 us [M]. std and dependencies need a packed cache.
3. **Semantic analysis and memory traffic are where the time is.** Every design here spends its effort
   on dense, index-linked arrays, few passes, and no per-node allocation.
4. **Rust has one big structural advantage:** function bodies are checkable independently once signatures
   are known. Zig still runs semantic analysis on one thread [P]; Carbon's driver loops over units
   serially (`C/driver/compile_driver.cpp:591`) [S]. Parallel body checking is our best route past both.

## 1. Data layouts compared [S]

| | Token | Syntax node | Semantic IR inst |
|---|---|---|---|
| Zig | 5 B SoA: tag u8 + start u32 (`Z/Ast.zig:27`) | 13 B SoA: tag u8, main_token u32, data 8 B (`Z/Ast.zig:3012-3015`) | ZIR and AIR: tag u8 + 8 B data (`Z/Zir.zig:2545`, `zig/src/Air.zig:38,1378`) |
| Carbon | 8 B AoS: kind 8, leading-space 1, payload 23, offset 32 (`C/lex/token_info.h:55`) + flat 1 B kind and 1 B space arrays (`C/lex/tokenized_buffer.h:430`) | 8 B: kind 8, flags 16, token 32 (`C/parse/tree.h:206`) | 16 B: kind, type, arg0, arg1, each 32 bits (`C/sem_ir/inst.h:357`); location stored separately |
| oxc | 16 B packed `u128` (`O/oxc_parser/src/lexer/token.rs:57`) | Arena pointers; `Expression` 16 B, `BinaryExpression` 48 B, `IdentifierReference` 32 B (`O/oxc_ast/src/generated/assert_layouts.rs:26-238`) | n/a |
| Go | not stored; scanner is pulled by the parser | heap pointers and interfaces (`G/syntax/nodes.go:14`) | pointers |
| Vox | kind u8 array + separate location array (`vox/source/vox/fe/passes/lexer.d:65`) | variable-size nodes in a u32 arena, u32 index | u32 `IrIndex` everywhere |

What is deliberately **not** stored:

- **Token end / length.** Zig and Carbon re-lex or use fixed spellings when text is needed.
- **Line and column.** Zig derives them for diagnostics. Carbon keeps only a line-start table.
- **Child links.** Carbon's tree is postorder, so children are implied by position. Subtree sizes are
  built only on demand (`TreeAndSubtrees`).
- **Token text.** Carbon's payload holds the interned id, literal id, or *matching bracket index*.
- **Parse node text.** Zig copies names into ZIR so Sema never touches source, tokens or AST except for
  errors (`Z/Zir.zig:7`).

`extra_data` encoding (Zig): two u32 operands sit inline in `data`. Anything larger becomes an index into a
shared `[]u32`, where structs are written field by field and lists are `start..end`
(`Z/Ast.zig:3875-3926`). Lists of 0-2 members stay inline via separate tags.

Applied to real Rust at 5.55 tokens/line [M], this gives per line [I, arithmetic]: Zig tokens 28 B plus nodes
~36 B (at its 2:1 token:node estimate, `Z/Ast.zig:194`); Carbon tokens ~55 B plus parse tree ~44 B. Source itself
is 34 B/line. Both stay within ~3x source size.

## 2. Ranked techniques

Ranking = expected effect on whole-frontend wall time for *our* case, not elegance.

### T1. Per-function parallel checking over frozen signatures

- **Idea:** three phases. (a) Per file: read, lex, parse, collect items. (b) Resolve names, signatures,
  impl tables; then freeze. (c) Every body is an independent task: check -> IR -> hand straight to codegen.
- **Evidence:** Go parses one goroutine per file and drains results in file order, so errors are
  deterministic (`G/noder/noder.go:41-72`) [S]. Its backend sorts functions so the longest compile first to avoid
  stragglers (`G/gc/compile.go:144`) and *randomises* order under the race detector to expose order dependence (`:136`)
  [S]. Zig runs AstGen per file in parallel (`zig/src/Zcu/PerThread.zig:204`), then one Sema thread, N codegen threads
  and one linker thread. Moving codegen off-thread cut a self-build from 13.8 s to 10.0 s [P].
- **Payoff:** potentially ~6-8x on the semantic phase on 8P cores; nothing else here is close [I].
- **Cost:** interners and caches must work across threads (T5). IDs must not leak scheduling order (T6).
- **Rust risk:** low, with known holes: return-position `impl Trait` (hidden type and auto-trait leakage
  need another body), `const` evaluation in types, and inline items inside bodies. Handle these as an
  on-demand body query with cycle detection. Do not build a general query system for them.

### T2. Dense u32-indexed SoA everywhere; no pointers, no per-node allocation

- **Evidence:** section 1. Carbon's framing [P]: the budget is about one main-memory access per line lexed and
  parsed. oxc, the pointer-based design, reports ~20% from arena allocation, ~10% from shrinking enums to 16 B, and up to
  5% from u32 spans [P].
- **Nuance: SoA is not free.** Carbon keeps tokens AoS because growing two vectors in the hot loop cost more than it
  saved (`C/lex/token_info.h:48`). It then builds a flat kind-only array in one pass *afterwards*, because kind is by far
  the hottest query (`C/lex/tokenized_buffer.h:430-441`) [S].
- **How to do it:** reserve one virtual range per array up front (T7). That removes the growth problem and
  makes SoA emission just N stores.
- **Payoff:** large, foundational. **Cost:** low now, very high to retrofit. **Rust risk:** none.

### T3. Local names: one stack slot array indexed by interned name

- **Idea:** `lookup[name_id]` holds the current binding. Entering a binding saves the old value on an undo stack;
  leaving a scope unwinds it. Lookup is O(1), with no hashing and no scope walk.
- **Evidence:** Carbon sizes the array from the identifier count and gives constant-time lookup regardless of
  nesting (`C/check/lexical_lookup.h:17-24`) [S]. Compare: Zig walks a linked list of scopes, one per local
  (`Z/AstGen.zig:8269-8344`); Go has a `map[string]Object` per scope (`G/types2/scope.go:28`); oxc keeps a hash map per
  scope, but defers resolution to one flat list to avoid merging maps on scope exit
  (`O/oxc_semantic/src/unresolved_stack.rs:14`) [S].
- **Improvement on Carbon [I]:** its element is a `SmallVector<Result,2>`. Use a bare u32 per name plus a separate
  `(name, old)` undo log. Per-thread arrays must be sparse-cleared through the log, never memset.
- **Payoff:** medium-high; identifiers are 27% of Rust tokens [M]. **Cost:** low.
- **Rust risk:** low for locals, which are declared before use. Items are order-independent, so they need the
  module hash table as fallback. Shadowing is just another push. Hygiene: see T12.

### T4. Fewer passes: fuse check with IR generation, treat the tree as bytecode

- **Evidence:** Carbon's check walks the postorder array once, in order, and treats parse nodes as "a byte code input"
  (`C/docs/check/README.md:78`), using an explicit node stack for operands [S]. esbuild merges work into three
  full-AST passes specifically for cache locality (`esbuild/docs/architecture.md:42`) [S]. Zig does all untyped lowering
  in AstGen, so Sema reads one compact stream [S].
- **Payoff:** medium-high. Each avoided pass saves a full re-read of node memory.
- **Cost:** medium; fused passes are harder to maintain.
- **Rust risk: medium.** Carbon can do this because its language requires information to accumulate top to bottom.
  Rust inference lets a later statement fix an earlier type. Adaptation:
  - Walk bodies forward once and emit IR immediately, with `ty: u32` slots that may be inference variables.
  - Keep a pending-obligation list. Go's delayed-action list has the same shape (`G/types2/check.go:193,484`).
  - Finish with one linear sweep that resolves type slots. Autoref/deref adjustments and overloaded operators
    need reserved or patchable instructions.
  - rustc also needs the receiver type at the method call in source order, so forward order is compatible.

### T5. Type and constant interning: identity is a u32 compare

- **Evidence, Zig InternPool [S]:** items are tag u8 + data u32 (`zig/src/InternPool.zig:3930`). Each thread appends
  to its own arrays, and the owning thread id is packed into the index's top bits. Lookup maps are split into
  power-of-two shards on separate cache lines (`:1449-1459`); map entries are `{value u32, hash u32}`. Reads are lock-free
  with acquire loads. Only insertion takes the shard lock, then re-probes (`:7159-7255`). Growth publishes a new array and
  leaves the old one alive in an arena, so readers never see freed memory.
- **Evidence, small values:** Carbon's `IntId` embeds small integers in the id, and only large ones go to a table
  (`C/base/int.h:55`) [S].
- **Recommendation [I]:** pre-assign fixed ids to primitives, and mark ids that contain inference variables or
  generic params with a flag bit, so `needs_subst` / `needs_infer` checks cost one test. Keep types containing
  inference variables in a per-body arena, so they never touch the shared pool.
- **Experiment:** a frozen global pool plus thread-local overlay may beat sharding, since most types used in
  bodies already appear in signatures. Cost: overlay types must be merged before monomorphisation.
- **Payoff:** high. **Rust risk:** low, but lifetimes must be erased or canonicalised in the interned form,
  otherwise `&'a T` variants multiply.

### T6. Deterministic parallel ids without a global lock

- **Evidence:** esbuild symbol refs are `(source index, inner index)`, so files parse in parallel and tables merge by
  building an outer array (`esbuild/internal/ast/ast.go:374-388`) [S]. Removing a global-lock string interner improved oxc's
  parallel parse by ~30% [P].
- **Design [I]:** intern strings per file, then merge serially in file order, or by hash shard, producing a
  `local -> global` u32 remap per file. Zig-style thread-tagged ids are fast but *depend on scheduling*. If used,
  never sort, hash or emit by them. Order output by `(file, item, instance args)`.
- **Payoff:** medium, and it avoids a class of heisenbugs. **Cost:** low. **Rust risk:** none.
- Copy Go's trick: a debug mode that shuffles task order, plus a byte-equality test of the output.

### T7. Memory: reserve once, commit lazily, reuse, never free

- **Measured here [M]:** first touch of a 16 KB page costs ~0.95 us single-threaded, versus ~0.18 us to retouch it.
  Wall time per page is *best at 4 threads* (~0.37 us) and worse at 8 (~0.52 us). At 8 threads that is ~4 us of CPU
  per fault, so the kernel path is contended.
- **Implication [I]:** at ~200 B of frontend data per line, one 16 KB page covers ~80 lines, so faults cost ~12 ns/line
  single-threaded. That is tolerable, but at 1 KB/line it becomes ~60 ns/line. Density pays twice.
- **Evidence:** Vox gives each arena a huge reserved range, so growth never copies; its commit-size tests went from
  12.9 s at 4 KB to 11.6 s at 64 KB (`vox/source/vox/utils/arena.d:17-21`) [S]. oxc pools and resets arenas between
  files and documents why: syscalls, warm cache, stable capacity (`O/oxc_allocator/src/allocator.rs:84`) [S]. Carbon found
  4 KB chunks beat 1 MB chunks, but admits chunking may cost up to 5% (`C/base/value_store.h:404`) [S].
- **Do:** per-thread `mmap(NORESERVE)` arenas; reset scratch per function; hand IR buffers between check and codegen via
  a free list; `_exit` without running destructors.
- **Size from input:** Zig reserves tokens = bytes/8 and nodes = tokens/2 (`Z/Ast.zig:153,194`). Real Rust
  averages 6.1 bytes/token, comments included [M], so use a lower divisor. Carbon sums a per-token-kind
  maximum node count while lexing, giving an exact upper bound (`C/lex/token_kind.h:122`) [S].
- **Payoff:** medium. **Rust risk:** none.

### T8. Pack std and dependencies; avoid per-file syscalls

- **Measured [M]:** 15,223 files, 210 MB, page cache warm. `open+read` into a reused buffer: 276 ms on 1 thread, 100 ms on
  4, 144 ms on 8. `mmap` was slower at 1, 2 and 4 threads and equal at 8. First pass was 1.5-1.8 s.
- **Evidence:** Zig caches ZIR per file, keyed by path and compiler version and validated with size/mtime/inode
  (`zig/src/Zcu/PerThread.zig:492-520`); a hit skips lex, parse and AstGen [S].
- **Do [I]:** use `read`, not `mmap`, for user source. Cap I/O threads around 4. Store dependencies as one
  position-independent blob of u32 arrays, which our layouts give us nearly for free, and `mmap` that single file.
- **Payoff:** very high for small programs that use std; nil for a no-std benchmark. **Rust risk:** low; proc
  macros and `cfg` become part of the cache key.

### T9. Generics: check once, instantiate a value table, not a tree

- **Evidence:** in Carbon each generic owns an *eval block*: the list of constants that depend on its parameters
  (`C/sem_ir/generic.h:52-55`). A specific (instance) is found by canonical args and stores just the block of evaluated
  results. The body IR is shared and refers to entries by index [S]. Zig re-analyses the generic body per instance instead.
- **Payoff:** high for full Rust, where monomorphisation dominates [I]. Substitution becomes a linear scan of a small
  list rather than a walk of the body.
- **Bonus [I]:** two instances whose evaluated tables have equal *layout and callees* can share machine code.
  Compare tables, not bodies.
- **Cost:** medium. **Rust risk:** low; it matches Rust's definition-site checking. Associated types and trait method
  selections are just more entries in the table.

### T10. Parser: recursive descent + Pratt + one scratch stack

- **Evidence:** Zig parses with predictive recursive descent and precedence climbing (`Z/Parse.zig:1787`). Child lists of
  unknown length collect on a shared `scratch` stack, then copy contiguously to `extra_data`; every function restores the stack
  height on exit (`Z/Parse.zig:35,277`) [S]. Carbon uses an explicit state stack and a `switch`
  (`C/parse/parse.cpp`), mainly for robust recovery and no native-stack overflow [S]. oxc, among the fastest measured
  Rust-written parsers, is recursive descent [S].
- **Recommendation [I]:** recursive descent. The state machine's benefit is recursion safety, not speed; a depth
  counter handles that.
- **Rust risk:** low. Rust needs no general backtracking: turbofish exists for this purpose, struct literals are
  restricted in condition position, and `>>` splitting is local (oxc lexes `>` singly and re-lexes).

### T11. Lexer: get the cheap wins, defer SIMD

In order of value per effort:

1. **NUL-padded buffer**, so no per-byte bounds checks. Zig uses a 0 sentinel (`Z/tokenizer.zig:404`) [S].
2. **Intern in the lexer, and seed the table so keywords are ids 0..N.** One hash gives both answers; `id < N` means
   keyword [I]. Interning all words added ~3.4 ns/token on average, ~9 ns per word [M]. Alternatives [S]: Go uses a
   64-entry perfect hash of the first two bytes and length (`G/syntax/scanner.go:398`); oxc multiplies the 8-byte prefix into
   a 256-entry table (`O/oxc_parser/src/lexer/keyword.rs:36`). oxc once reported keyword matching at 1-2% of time [P].
3. **Low-latency hash.** Carbon explicitly prefers latency to quality for keys up to 32 bytes, using overlapping
   loads instead of a byte loop (`carbon/common/hashing.h:109`) [S]. 93% of Rust identifiers are <= 16 bytes and 70% are
   <= 8 [M], so a one-or-two-load hash covers nearly all.
4. **Handle single-byte punctuation before the indirect call** (`O/oxc_parser/src/lexer/byte_handlers.rs:45`) [S].
   Punctuation is 54% of Rust tokens [M].
5. **Matching-bracket payload.** Carbon records the partner index in each bracket token
   (`C/lex/lex.cpp:1952-1986`) [S]. Cheap, and very valuable to us: see E1 and T12.
6. **Whole-file bitmaps.** Carbon classifies 64-byte blocks once into newline and identifier-end bitmaps, then finds
   an identifier's end with one load, shift and count-trailing-zeros (`C/lex/lex.cpp:766,1268`) [S]. The NEON path avoids a
   per-vector movemask by reducing four vectors with `vpaddq` (`:662-757`) [S]. Our port of that step runs at ~53 GB/s [M],
   effectively free. Comments (21% of bytes) and whitespace (24%) [M] could be skipped the same way.
7. **Tail-call dispatch.** Carbon uses `musttail` with `preserve_none` through a 256-entry table
   (`C/lex/lex.cpp:824,1173`) [S]. Stable Rust has no equivalent guarantee, so use a `match` loop.

- **Payoff of 6-7:** probably 1.5-3x on lexing alone, so ~15-35 ns/line [I]. The accelerated Zig tokenizer reports ~2.75-3x
  over mainline [P], consistent with that. Do it after semantic analysis is under ~200 ns/line.
- **Rust risk:** nested block comments, raw strings and lifetimes-vs-char need slow paths; none defeats the approach.

### T12. Macros and hygiene without abandoning dense arrays

- **Problem:** "one contiguous token array per file" and "position = token index" both fail once macros create tokens.
- **Design [I]:** each expansion appends to a token buffer in the same format as a file. A location is a u32 in a global
  space where each file or expansion owns a range; ranges map to `(macro def, call site)` only for diagnostics.
- With matching-bracket payloads, a `tt` fragment is one O(1) jump, and `$x:tt` captures are `(start, end)` ranges.
- **Hygiene:** in `macro_rules`, only locals, labels and `$crate` resolve at the definition site. When expansion emits a
  *binding* identifier written in the macro body, intern `(name, expansion)` as a fresh dense name id with a link to the
  base name. T3's array lookup is then unchanged, and items fall back to the base name.
- **Payoff:** keeps T2 and T3 valid for full Rust. **Cost:** medium. **Decide the location encoding now.**

### T13. Trait selection: index, then cache

- **Evidence:** Carbon caches impl lookups by `(self constant, interface)` (`C/check/impl_lookup.cpp:1222`) and prefilters
  with a compact *type structure* before full deduction (`C/check/type_structure.h`) [S].
- **Do [I]:** bucket impls by `(trait, head type constructor)`, with a separate list for blanket impls. Cache only queries free
  of inference variables, keyed on two u32 ids. Queries under where-clauses need the parameter environment in the key;
  give the empty environment its own fast path.
- **Payoff:** high in trait-heavy code, invisible in the current subset. **Risk:** specialised caches are a classic
  soundness-bug source. Keep an uncached debug mode and compare results.

## 3. Published throughput, collected

| Claim | Value | Status |
|---|---|---|
| Carbon targets | lex+parse 10 Mlines/s; check 1 Mlines/s; lower 0.1 Mlines/s | [P] *goals* from the 2023 talk, not results |
| Accelerated Zig tokenizer, Zen 3 | 18.0 Mlines/s vs 5.94 for mainline | [P] |
| Same project, compaction version (AVX-512) | 1.4 GB/s; ~2.75x mainline | [P] no ARM version |
| Zig building itself, parallel codegen | 13.8 s -> 10.0 s | [P] |
| Zig hello world, x86 backend vs LLVM | 918 ms -> 275 ms, then 355 -> 244 ms with parallel codegen | [P] different baselines/machines |
| oxc parsing typescript.js, M3 Max, 1 thread | 17.5 ms (swc 48.8, swc-next 14.5) | [P] |
| Vox, whole pipeline to machine code | 10 Mlines of fibonacci in 7.5 s, ~1.3 Mlines/s | [P] trivial repetitive input, hardware unstated |
| Our scalar Rust lexer + intern | 15 Mlines/s on 1 core; 113 on 8 threads | [M] |

We found no published throughput for Zig AstGen or Sema, nor any measured result for Carbon's check phase.
Vox is the only end-to-end figure, and it is the number to beat: a simple single-threaded design already exceeds 1 Mlines/s.

## 4. What survives the growth to full Rust

| Technique | Survives? | Why |
|---|---|---|
| Dense u32 SoA IR, interned types, reserved arenas | Yes | Independent of semantics |
| Parallel bodies | Yes | Rust's explicit signatures are what make it possible; `impl Trait` is the exception |
| Name-indexed local lookup | Yes, with T12 | Needs hygienic name ids |
| Eval-block generics | Yes | Fits definition-site checking |
| Single forward check+IR pass | Partly | Needs inference slots, obligations and a final sweep |
| Skipping the AST entirely | Bodies: partly. Items: no | Items are order-independent and macros can add them |
| Token index as the only location | **No** | Macro expansion; use a global location space from the start |
| Zig's lazy analysis (unreferenced code never checked) | **No** for user code | Rust must report errors in dead code. Fine for already-checked dependencies |
| Zig-style re-analysis per instance | **No** | Wrong semantics for Rust, and slower |
| Carbon's "names known before use" | **No** for items | Rust allows forward references; needs a collection phase |
| Direct check -> machine code with no IR | **No** | Borrowck needs a CFG with liveness; drop elaboration needs move state |

**Borrowck [I]:** run it over the same IR, per body, in the same task while the data is hot. Reserve CFG edges and
place-based loads/stores/moves in the IR now. Most small functions hold no borrow across a block boundary, so a linear
pre-scan can skip the dataflow analysis for them.

## 5. Our measurements: method and caveats

- M1 Pro (128 KB L1D, 12 MB L2 per 4 P-cores, 16 KB pages, 128 B cache lines), rustc 1.100.1, `opt-level=3`, fat LTO.
  Minimum of 3-5 runs, except the first-pass file read, which is one run each time. The machine was not idle: load average 2.5-3.8.
- Corpus: first 210 MB (path order) of `.rs` files in the local cargo registry: 15,223 files, 6.2 Mlines. This includes generated
  binding crates, so punctuation and number shares may be inflated.
- Corpus shape: 33.8 bytes/line; 7.9% blank and 17.0% comment-only lines; 5.55 tokens/line. Tokens: 54.3% punctuation, 27.4%
  identifiers, 10.6% keywords, 6.1% numbers, 1.0% strings. Mean identifier 7.3 bytes. The top 256 names cover 47% of
  occurrences; the top 4096 cover 74%.
- Lexer: ~70 lines, emits kind u8 + start u32, joins only common two-character operators. It was **not** checked against rustc's
  lexer and does no UTF-8 validation or literal decoding. Input was preloaded in memory. Read the results as "about this fast".
- Lexer figures: 0.69 GB/s, 20.4 Mlines/s, 8.85 ns/token bare; 0.50 GB/s, 14.7 Mlines/s with a global interner; 0.52 GB/s with
  one per MB; 3.8 GB/s on 8 threads. For scale, `memcpy` ran at 45 GB/s.
- Benchmark source is in session scratch, not in this repo: `/private/tmp/claude-502/s/454012399545/scratchpad/mb/src/main.rs`.

## 6. Experiments worth running [all I]

- **E1. Skim, then fuse.** With bracket partners known after lexing, the item parser jumps over every `{...}` body in O(1). Bodies are
  then parsed *inside* the parallel check task, straight to typed IR, with no stored body AST. Token memory is read once by
  the core that uses it. Snag: items declared inside a body are visible before their declaration, so the lexer should flag
  bodies containing item keywords or macro calls, and those take a two-pass path. Measure against a stored postorder tree.
- **E2. Keywords as pre-seeded symbols** (T11.2) versus a separate perfect hash.
- **E3. Hot-name ids.** Pre-seed the few hundred most common names (`self`, `len`, `new`, `Some`...). They cover ~47% of
  occurrences, so the hot part of the T3 array and the symbol table fits in L1. Also makes lang-item checks integer compares.
- **E4. Frozen pool + thread overlay** versus the sharded pool (T5). Count what share of body types already exist when
  signatures freeze; if above ~95%, the overlay should win.
- **E5. Inference variables as a flat u32 union-find per body**, reset by truncation. Go uses a map of pointers to shared handles
  (`G/types2/unify.go:70`), which is the shape to avoid. Snapshots for trait probing become an undo log, as in T3.
- **E6. Skip inference where it is trivial.** Many expressions have known types on first visit (literals with
  suffixes, field access, calls to non-generic functions). Count how often a variable is created at all; pushing
  expected types down should remove most.
- **E7. Thread count per phase.** Faults and file opens peaked at 4 threads, compute at 8 [M]. Try pre-faulting arenas from an
  E-core during startup, and test whether including E-cores as workers hurts tail latency.
- **E8. Longest body first**, using token count as the cost estimate. Bracket partners give it for free.

## 7. Suggested order

1. Fix the irreversible decisions: u32 ids, global location space, SoA IR with CFG and places, per-body independence.
2. Scalar padded lexer with interning and bracket partners; recursive descent; T3 lookup; reserved arenas.
3. Parallel bodies plus the shuffle-order determinism test.
4. Build a per-phase ns/line and bytes/line report into the compiler. Then run E1, E4 and E6 on real code.
5. Packed dependency cache once std is involved. SIMD lexing last.

## 8. Web sources

- Carbon targets: https://chandlerc.blog/slides/2023-cppnow-compiler/
- Zig timings and threading model: https://ziglang.org/devlog/2025/
- Accelerated Zig tokenizer: https://github.com/Validark/Accelerated-Zig-Parser and https://ziggit.dev/t/new-compaction-based-zig-tokenizer/9661
- oxc: https://oxc.rs/docs/learn/performance.html and https://github.com/oxc-project/bench-javascript-parser-written-in-rust
- Vox figure: `reference/vox/readme.md:223`
