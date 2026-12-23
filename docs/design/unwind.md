# Unwinding: design

Built: steps 1 to 4 on arm64 macOS and x86-64 Linux, behind `-C panic=unwind` (below, "As built"): what is due is dropped on the way up. Marks: [M] measured or tried on the Mac, 2026-12-23; [R] read in rustc's source; [I] inferred, to be checked in the step named.

## Goal
`panic=unwind` is the default, as in rustc: a panic drops what is alive on its way up, `catch_unwind` and `JoinHandle::join` get the payload, `resume_unwind` goes on with one.
A panic aborts if it leaves a drop that ran because of another panic, or an `extern "C"` fn. `-C panic=abort` gives what we emit today. On wasm it is always abort, as with rustc's own targets there.

## Decision
**No landing pads.** rustc emits code for each cleanup, which the unwinder jumps to. We emit a table: which calls have something to drop, and what. The *personality fn*, which the
unwinder calls for each frame in any case, reads the table and calls the drop glue itself, then says "go on". The frames are all still there at that point, as it runs on top of the stack.
There is one landing pad in the whole program: that of `rt_try`, the routine behind `catch_unwind`.

This fits because we already have what it needs:
- What needs drop always has an address (`Sch::p`); most are in the frame, others are pointers in callee-saved registers, which the unwinder can tell.
- `Drops::sch` is at each call the list of what is due, in order. `elab` knows at each point what of it is there.
- Drop glue is a fn with one address for an argument (`FDROP`); nothing else is ever done in a cleanup, except storing a coroutine's state.

Tried [M] with `docs/research/unwind_demo` (C and assembly, arm64 macOS, the system's unwinder, only compact unwind info, no DWARF): drops by table over two frames, one at an address in x20, one by a
flag; a drop that panics inside and catches that; a drop whose panic gets out ("panic in a destructor during cleanup"); an `extern "C"` frame, reached after the inner drops ran; no handler at all.

| Rejected | Why |
|---|---|
| Landing pads | Each is IR: a label, a drop, a jump, per value that is due, through the body pass, `elab`, register allocation and code; what lives in registers would have to live to the end of the body, where the pads are. They still need the call-site table. Faster only while a panic unwinds |
| Error returned by each call, checked by the caller | a branch behind each of 35,000 calls in k100; foreign frames break it |
| `setjmp` where something is due | costs on the way that is taken |
| An unwinder of our own as the only one | We know all our frames (places.rs walks them for `track_caller`), so it would be small and need no `.eh_frame`. But frames of C are between ours with `extern "C-unwind"` and C++ throws through us; std wants `_Unwind_*`; debuggers want the tables. Keep for static programs (below) |

## What it costs

Counted with a patched compiler, `-j 1`, arm64 [M]. "Due": something that needs drop is alive during it. From the body pass, before `elab` takes away what has been moved, and with the arguments of the
call itself in part, so upper bounds.

| | r100 | k100 | r1m | m1 | r100cd | drop k1-s1 |
|---|---|---|---|---|---|---|
| fns compiled | 9,423 | 6,651 | 99,562 | 67,199 | 15,730 | 4,157 |
| calls in bodies | 33,413 | 29,770 | 322,839 | 285,166 | 39,542 | 27,468 |
| of these with something due | 10 | 0 | 0 | 0 | 9,417 | 21,369 |
| checks that can panic | 3,966 | 6,174 | 40,192 | 62,427 | 3,946 | 34,706 |
| of these with something due | 2 | 0 | 0 | 0 | 1,020 | 24,464 |
| values due, all of these added up | 13 | 0 | 0 | 0 | 15,714 | 143,060 |
| instructions to compile, millions | 805 | 363 | 4,259 | 3,360 | 588 | 328 |

(r100's few are in bodies of core. The closure and trait benchmarks have none.)

Three classes, by the rule that a feature costs who uses it:

1. **Nobody can see it unwind**: no value with a drop is due anywhere, and nothing catches but the start of the program. Then a panic prints and exits with 101 as today, and *no table is written at all*. This is known when all bodies
   are compiled: one flag per thread for "made a cleanup row", one for "`rt_try` is used". k100, r1m and m1 are of this class, r100 if none of its ten calls is ever compiled for a type that needs drop. Cost: 0, but for the shape of
   frames (below), which costs nothing either.
2. **Unwinding without drops in a fn**: a row for the fn: about 40 instructions of the compiler [I], thus 0.4 M for the 9,423 fns of r100 (0.05%), and 0 to 12 bytes.
3. **Something due**: about 100 per call and 80 per value [I]. r100cd: 10,437 sites, at most 1.7 M instructions with its values, 0.3%. drop/k1-s1, where nearly every line has something due: 45,833 sites, about 5 M, 1.5 to 2%.
   `elab` has to run over these calls too, only in bodies that move something. More fns get flags. To be measured in step 2.

With real `std` every program locks stdout and thus is of class 3, but its own code pays only where it has something to drop.

**At run time**: nothing, except stores to flags that only a panic reads (rustc has them too). A panic is slower than in rustc by the search of our rows, faster by the pads: not measured. Panics are not to be optimised.

## Frames

*arm64.* Compact unwind has 32 bits per fn: "x29 is the frame pointer, these pairs of x19-x28 and d8-d15 are right below it". Our frames have x29 and x30 lowest and the others above, which it cannot say. So the prologue becomes
```
stp x20, x19, [sp, #-N]!     instead of   stp x29, x30, [sp, #-N]!
stp x29, x30, [sp, #N-16]                 mov x29, sp
add x29, sp, #N-16                        stp x19, x20, [x29, #16]
```
which is as many instructions, and `stack_param`, `up` and `leave` change with it. Registers must be saved as those pairs, in full. More than half of the fns that save any (2,439 of 4,065 in r100) now save only one of some pair: mostly an `str` that becomes an
`stp`, as the room for the other is there already. Where the two of one `stp` belong to different pairs it is one more; if that shows, let `homes` pick the second half of a pair first.
Frame size does not matter, so there are very few different values, and *neighbours with the same one share one entry*.

*Leaves without a frame.* The stub of a check does `bl`, which overwrites x30, so the frame above is lost. Its stub gets `stp x29, x30, [sp, #-16]!; mov x29, sp`, out of the way that is taken: 756 stubs in r100. If such a leaf has locals in
memory (274 of 9,423 fns in r100, 11 in k100) x29 + 16 is not where the caller's stack ends: they get an ordinary prologue. This also replaces the push of x30 that `trap` does in `track_caller` leaves. A leaf without checks needs no entry: it is never on the stack in a panic.

*x86-64.* No frame pointer. `.eh_frame`: one CIE per kind (with and without a personality), per fn an FDE with "CFA = rsp + n" and where the pushed registers are; with `over()` from rbp. We describe only the state behind the prologue: a panic only starts at calls. (Profilers that stop
a program in a prologue see a wrong frame there.) FDEs of neighbours that are alike are one, too. `.eh_frame_hdr` with its sorted table and `PT_GNU_EH_FRAME` are required: libgcc looks nowhere else.

*Routines* (`rt_*`, compiled by tools/routines.sh) need entries too; `routines::UP` has half of what they need.

## Tables
Per fn with something due, a record in `__TEXT,__const` or `.rodata`, which the unwinder hands to the personality (LSDA). Our own format, as nobody else reads it; all addresses relative, so that the loader has nothing to do.
```
fn:    kind (cleanup | try | abort | abort in cleanup), rows, nodes
row:   distance from the last one (varint), node      what is due from this return address on, until the next row
node:  what: glue fn | rest of a run | store a state; place; flag or none; up: the node to go on with
place: base (stack pointer | callee-saved register | frame slot with a pointer) + offset
```
- **Nodes are a tree**, made like the stack `sch`: a push makes a node whose `up` is the one below. What is due at a call is one number. If `elab` finds that something of it has been moved there, the row gets a chain without it (found again by a small hash over
  the last few). So a state known at compile time never needs a flag; *a flag only where a call has "maybe"*.
- Rows only where the node changes: most neighbours have the same.
- Checks are calls from stubs behind the fn; they come in order of the body as well.
- `Sites` in places.rs notes return addresses already for checks. Cleanup gets a list of its own, as calls are not in there and `--no-panic-messages` leaves that one out.

*Stack pointer in the personality*: `_Unwind_GetCFA`, tried on macOS [M]. `_Unwind_GetGR` of the stack pointer is not to be used: libgcc keeps no saved place for it [I]. Callee-saved registers come from `_Unwind_GetGR`; others are not there. So a base that is a temporary must be
kept to the last call it is due in. The `DROP` at the end of the scope does that, except where the end is not reached: there `forget` must use it once.

## Body pass
`Body::due: Vec<(instruction, node)>`, in order, like `Body::at`; empty and not looked at unless `bdr`. Written behind `raw` of `CALL`, `CALLG`, `DROP` and of what can panic, if anything is due. By then the arguments must belong to the callee: to be checked where `args.truncate` stands.
Off for wasm and `panic=abort`, so these pay nothing.

`elab` reads the list along with its events and gives each call its state. `DROP` itself counts: when a drop panics the value is gone and the rest is still due. For `x = f()` the old value's drop has the new value due *in the place of x*, not on top (rustc does it so [M]).
The optimiser and `coro::states`, which renumber or copy instructions, have to carry the list along; the inliner hangs the callee's tree below the node of the call.

Generic bodies keep the list; in an instance a node whose type needs no drop is skipped. A type may get glue that was never needed before.

**Glue** (`Cg::glue`, `clone_glue`) is code of its own and makes its nodes itself: own `drop` -> all fields; field i -> the fields behind it; an enum per variant. Arrays and `drop_in_place::<[T]>`: "rest of a run": base and count in registers, stride; if one element panics the others are dropped still.
`clone` of a tuple, array or closure drops what has been cloned.

## What rustc drops, in order [M]
`docs/research/unwind_demo/order.rs`. d1 is a value, b1 one whose drop panics.

| Case | Dropped |
|---|---|
| `two(d1, d2, boom())`, array, struct literal in the making | 2 1 |
| locals b2 between d1 and d3, end of scope | 3 2 1 |
| the same when the fn has already made its result d4 | 3 2 1; **d4 leaks**. So we need nothing for that |
| parameters `(_a: d1, (_b, _): (d2, d3), _: d4)` | 4 2 3 1 |
| struct with the fields b1 d2 d3; enum; `vec![d1, b2, d3]`; array | 1 2 3 |
| `Box::new(b1)` | 1 |
| `x = d2` where x is b1, a later `_g = d8` | 1 8 2 |
| `s.b` moved out of `S { d1, d2, d3 }` | 1 3 after it |
| future with `_a`, `_b` whose inner `poll` panics | 2 1; polled again: "`async fn` resumed after panicking" |
| a drop panics while another panic unwinds, and does not catch it | abort: "panic in a destructor during cleanup", then "thread caused non-unwinding panic. aborting." |
| panic below an `extern "C"` fn | message; drops below that fn, **and in it**; then "panic in a function that cannot unwind" |

The last two say that a frame of kind "abort" is a *handler* in the search phase, so that everything up to it runs. An `extern "C"` fn with values of its own runs its nodes first, then aborts. The personality calls glue through `rt_drop`, whose frame has the kind "abort in cleanup".

## `catch_unwind` and std
What real std asks for [R]:

| It wants | We give |
|---|---|
| intrinsic `catch_unwind(try_fn: fn(*mut D), data, catch_fn: fn(*mut D, *mut u8)) -> bool`, `rustc_nounwind` | `rt_try`: calls `try_fn(data)`, returns false; its pad calls `catch_fn(data, exception)`, returns true |
| `_Unwind_RaiseException`, `_Unwind_DeleteException` (crate `panic_unwind`, gcc.rs) | the system's |
| lang item `eh_personality` (std/sys/personality) | accept and ignore: only landing pads would name it, and bodies are compiled when reached. Its reader wants the C++ format |
| lang items `panic_cannot_unwind`, `panic_in_cleanup` (core) | called by our personality |
| `__rust_start_panic`, `__rust_panic_cleanup`, `__rust_drop_panic`, `__rust_foreign_exception`, .. by name | ordinary `rustc_std_internal_symbol` linking between crates |
| `cfg(panic = "unwind")` | set, except on wasm and with `panic=abort` |
| `#[rustc_nounwind]` | kind "abort", as `extern "C"` |
| `_Unwind_Backtrace`, `_Unwind_GetIP`, .. | the system's; work with our tables without more |

So hooks, the count of panics (`thread::panicking`), "panicked while processing panic", payloads and `resume_unwind` are std's text and need nothing from the compiler. Until real std is there, our small one gets `catch_unwind`, `resume_unwind`, `panic_any` with the same crate `panic_unwind`
in short. `RPANIC` (a check that failed) then prints as today and raises, with a `&'static str` or a `String` as rustc has it; with real std it must go through the hook, that is `panic_fmt`'s way: `rt_report` finds text and place, std prints.
The start of the program runs `main` under `rt_try` and exits with 101; threads do the same in std's text.

## Who provides the unwinder
Our programs are not static: they name libSystem, `libc.so.6` or FreeBSD's `libc.so.7`.
- **macOS**: in libSystem. Nothing to link.
- **Linux**: `libgcc_s.so.1`, which rustc's programs need too. Naming it in each program makes the loader open one more library at each start. Better: *open it when the first panic starts* (`dlopen`, `dlsym` once, as glibc itself does for `pthread_cancel`).
  Then it is as cheap as abort until something panics, and a machine without it still runs the program: a panic there prints, says so and aborts. To do so the linker turns the `_Unwind_*` names into stubs over a table of addresses, for std's text as well.
- **FreeBSD**: `libgcc_s.so.1` in the base system (LLVM's), the same way.
- **Static** (musl, later): no loader. There an unwinder of our own, some hundred lines, reading *our* tables plus one word per fn for size and saved registers, under the names `_Unwind_*`. It cannot cross frames of C, which is what `libunwind.a` would be needed for.
- **wasm**: none. The exceptions of wasm would do it, but rustc's targets do not use them by default either.

## Coroutines
A saved value is in a field of `*self`: `states` rewrites the nodes with the rest of the body. `N_ENV`: the place is in field `x >> 16` of what local 0 points to, whose offset only an instance knows; `N_VIA`: the field holds the address.
The last node of each such body is `N_STATE`: it stores state 2, `PANICKED`, and `poll` in that state panics with "resumed after panicking"; dropping it then does nothing. In the rows that is a copy of no bytes. Dropping half way (`poll(self, null)`)
is an ordinary body, thus covered. What a panic reads (flags, places) counts as read at each instruction that may panic, so it is saved across an `.await` if a call behind it has it.
What the future holds is due as a whole, below the parameters of an `async fn`, which are parts of it: `elab` takes from a lower node what a higher one drops, and `states` splits the whole into its fields, as it does for `DROP`.
The upstream asserts of `async-fn-size-moved-locals` want 1026 where we have 1025, also with unwinding. An async closure that lives on in its future is not dropped if the body panics (`FEND` has no node).

## With `-O`
A call with a node *reads* the places of that chain. A pass that removes stores or keeps a field in a register has to know that; one that moves an instruction that can panic must not move it over a change of the chain. Best as one fn, `reads(call, place)`, that all passes ask.
Checks and calls proven not to panic lose their rows. The other way round nothing gets harder: there are no extra edges in the flow graph, which is what makes unwinding expensive for LLVM.

## As built
- `Unw` (core/src/unwind.rs), one per thread of code generation: a list of `Fr` (offset of the code, word for its frame, where its rows and their references begin), the bytes of the rows, the references. Only `Emit::word`, `glue_word` and the
  linker's part know the machine; the lists are the same for x86-64.
- **x86-64**: `Emit::word` has the saved registers, whether rbp points to the caller's side, and the room; `Tables::eh_frame` makes `.eh_frame_hdr`, `.eh_frame` and the rows of it, behind what the loader reads, where the size need not be known before.
  The stub of a check in a leaf calls with a stack that is off by 8: the panic routine, once the message is written, has a frame of its own over rbp and calls `__unwind_start` from there. The frame of a fn has one size from its prologue on, also that
  of the glue for `clone`, which used to move rsp for fields of packed structs.
- `_Unwind_*` on Linux and FreeBSD: `loaded` in lib/unwind.rs opens `libgcc_s.so.1` when something panics. `dlopen` itself is in libc since glibc 2.34; before that it would take `libdl.so.2` at every start, but until then there was `__libc_dlopen_mode`.
  So these are named as *weak* and without a version, which our ELF writer does for `#[link_name = "name@"]`. A program that names `_Unwind_*` itself, as real std does, gets the library at its start.
- The first byte of a frame's rows is its kind: 0 rows, 1 catches (then a varint: from its beginning to the pad), 2 `extern "C"`, which a panic may not leave. No rows: "go on".
- **"No tables" is decided in `link::order`**: when a batch of code that is reached has a frame with rows, or a call of `attempt`. Only then are `__unwind_start`, `__unwind_main` and `__unwind_personality` (core/src/lib/unwind.rs) reached too.
  Else the program has no tables. Without `-C panic=unwind` neither can happen (`G::unwind`).
- The linker makes `attempt` (`rt_try` above) and the code around `main`, which is the last to catch and gives 101. The panic routine, once the message is written, puts back what it saved and jumps to `__unwind_start`, as if the check had called it.
- `extern "C"` counts as something that sees a panic, so a program with one that is reached has tables. Fns of core and `extern "C-unwind"` do not count.
- An exception of others passes our frames; `catch_unwind` and the start of the program end with "Rust cannot catch foreign exceptions", as in rustc.
- C code *linked into* the program (a static library) has no unwind info here, since the linker drops its `__compact_unwind`: a panic through it ends with "failed to initiate panic, error 5". C of dynamic libraries is fine (`qsort` in tests/unwind/stops.rs).

**What is dropped (step 2)**
- `Body::due`: from which instruction on which of `Body::nodes` is due. `Fx::raw` calls `note_due` behind each instruction that may panic; neighbours share their nodes. `findable` keeps what a node refers to in the frame or in a register
  that calls keep, so a fn with something due is never a leaf (`Cg::homes`): its panic stubs would overwrite the argument registers. `elab` gives the nodes their state as it does to drops, `Cg::node` makes steps of them, `Unw::due` bytes.
- `Fx::unw`: does this body note it? With `G::unwind`, and always in core (`G::unwinds`: the target can), so that one image of core serves both ways to end. The steps and rows are made only with `G::unwind`.
- The order while something is dropped is the subtle part. `Drops::low`: while the temporaries of a `let` go, its variables are due *below* them. `more`: the new value of an assignment goes to its place even if dropping the old one panics
  (`N_TO`, `N_FROM`); the rest of a slice (`N_REST`); a closure called by value (`DF_ONCE`). `Cg::apart`: the other pieces of a value that is partly moved out.
- The personality runs the steps in the second phase, through `__unwind_drop`: a panic that leaves it ends with "panic in a destructor during cleanup".
- Not done: if the own `drop` of a struct with an unsized last field panics, that field is not dropped, the sized ones are. The memory of a `Box` leaks if dropping
  what is in it panics; only an allocator of one's own can tell. An rlib made with `-C panic=abort` can be used with unwinding, which rustc refuses; it unwinds, since it is compiled with the program.

- If a drop panics during cleanup the program ends, but what is printed before that may be more than with rustc. rustc has one cleanup block per variable for all panics in its scope. If a field is moved out anywhere, that block drops the
  fields one by one, each with `unwind terminate(cleanup)` [M: `-Zunpretty=mir`], also for a panic at which the value is still whole; so it stops at the field that panics. We know that it is whole and call its glue, which drops the
  other fields on the way up, as rustc's does for a value that is never taken apart.

**Payloads, hook, count (step 3)**, in core/src/lib/unwind.rs after std/src/panicking.rs
- Which way a panic takes is decided by the linker, so abort programs pay next to nothing. *Plain*: as ever, the runtime prints and the program ends. *Full* (`Order::full`): the program has tables, or calls `unwind_::unwinds`, as `set_hook`,
  `take_hook`, `panic_any` and `resume_unwind` do; then all goes through `panic_with`, which makes the message first, counts, calls the hook and raises. Without tables `raise` ends the program with 101.
- `RPANIC | 3` is `begin`, which `panic_fmt` calls first: a `nop` in a plain program, else `__unwind_begin`. `RPANIC | 4` is `unwinds`: 1 if there are tables.
- A check that has failed: the stub calls `rt_report` with `state | 2`. That prints nothing but gives the text and the place to `__unwind_said`, then `__unwind_start` goes on. Payloads are `&'static str` where rustc's are, else a `String`.
  The text of an `assert!` that is caught is leaked each time, as it is put together at run time and has to be `'static`.
- The harness of `--test` is told the payload by the child through a pipe of its own, so that `should_panic(expected = ..)` does not depend on what a hook prints. Each test is a process of its own: a hook that one test sets is not there in
  the next, other than with rustc.
- Hooks exist only where unwinding does (not on wasm), though programs with abort have them too. There is no `RUST_BACKTRACE`, and no list of frames at a second panic.

`tools/dropfuzz.py --unwind` runs each program with a panic in every place in turn and compares with rustc. Cost of step 2, instructions at `-j 1`: programs with abort +0.4% (r100), +0.3% (k100), +0.7% (r100cd); with unwind r100 +1.4%, r100cd +11%,
whose program is 14% longer. Step 3 costs programs with abort nothing (0.1%); with unwind r100, k100, r1m and m1 are at +0.4 to +0.8%, r100cd at +12.5%. x86-64 takes 0.1 to 0.3% more with abort, r100cd with unwind +15%, and its
program is 24% longer: `.eh_frame` has 28 bytes per fn where macOS has 4.

`tests/unwind.sh` compares stdout, stderr and exit code with rustc. Cost of step 1 at `-j 1`, instructions, with and without the option alike: r100 +0.2%, k100 +0.2%, r1m +0.1%, m1 +0.3%, r100cd +0.2%; programs +0.3% where they are long (r1m, m1).

## Steps
Each can be merged by itself; until 3 is done behind `-C panic=unwind`.

1. **Frames and tables without drops.** arm64 prologue, leaf stubs, `__unwind_info`; `.eh_frame` and header; `rt_try`, personality, stubs for `_Unwind_*`; a catch at the start. *Done when* `catch_unwind` works across fns that own nothing, on arm64 and x86-64; k100 and r1m byte for byte as long as class 1 says so, apart from prologues.
   Done on arm64 macOS and x86-64 Linux. FreeBSD: made in the same way; seven programs of tests/unwind give there what rustc's give here (`FLAGS="-C panic=unwind" REMOTE=HOST tools/freebsd.sh`), the others and `extern "C"` have not been run.
2. **Nodes** from the body pass, `elab`, glue. *Done when* `order.rs` agrees and `dropfuzz --unwind` is quiet: each program counts its events and panics at event n, for all n, against rustc. The generator exists; that one switch tests everything here.
   Done on arm64 macOS and x86-64.
3. **Aborts and std's side**: `extern "C"`, panic in cleanup, hook, payloads, count. Default on. *Done when* the 21 files with `needs-unwind` in tests/ui/panics and the 11 in tests/ui/drop pass or have another reason.
   Built; not the default yet. tools/upstream.py gives `-C panic=unwind` to tests with `needs-unwind`: on macOS 55 of 219 pass, 67 are not for us, 75 want something else that is missing, mostly threads. Not passed because of unwinding:
   `panics/panic-main` with abort, where we end with 101 by decision. `drop/array-partial-move-drop-order` asks for the order of a rustc newer than 1.100.1, which fails it as we do.
4. **Coroutines**: state 2, flags. `asyncfuzz --unwind`. Built.
5. **Real std** over it: threads and `join`. 245 files of tests/ui use `catch_unwind`, `resume_unwind`, `spawn` or the like; 161 have `needs-unwind`.
   Done on arm64 macOS: `tests/realstd/unwind.rs` and `poison.rs` print what rustc's programs print. As built:
   - Panics of both cores take one way: `__unwind_said` gets text and place of a failed check (`rt_report` in its "gives" mode, which prints nothing), `__unwind_start` passes them to `panic_impl`, so hook, count and payload are std's.
   - The reader of rows is `core/src/lib/pers.rs`, for our core and the real one; what it calls differs: `panic_nounwind` and `panic_nounwind_nobacktrace` of the real core for a frame that may not unwind and for a panic in a drop.
   - std has both crates `panic_unwind` and `panic_abort` in its images, with the same symbols. `attr::connect` takes the one that `-C panic` asks for; while a library is compiled neither counts.
   - `tools/realstd.sh` compiles the library with `-C panic=unwind`, as rustc ships it: `std::sync::poison` is under that cfg, and a Mutex would never be poisoned otherwise. Programs without the flag still get `panic_abort`.
   - `eh_personality` is accepted and never called.
6. **`-O`**: `reads` in the passes there are by then.

Measure at 1 (should be 0), 2 (r100cd, drop, async) and 3, with `-j 1` instruction counts.

## Open
- Two threads that panic at once: glibc and libSystem lock while they look up tables; fine but slow.
- `longjmp` and `pthread_exit` over our frames (forced unwinding): rustc calls it undefined where something is to be dropped. We run the nodes and let "abort" frames pass, as rustc does for its own.
- A stack overflow in a drop during unwinding is nearer than in rustc: the personality and the unwinder stay on the stack below each drop, in rustc only `_Unwind_Resume` between them. Some KB [I], not adding up over frames.
