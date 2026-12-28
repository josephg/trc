# Taking in small fns, splitting locals, known values (`core/src/inline.rs`)

Items 1, 2, 5, 7 and 11 of docs/research/runtime.md in one pass over the finished IR of a fn, just before code is made of it. Only with `-O`, or with the flags
`inline`, `split`, `values`, `cse`, `jumps`, `loops`, `drops`, `select`, `fills` (SPEC 8.5). Without them nothing of it runs. `vectors` is not here either (`vecs.rs`, simd.md). `place` is not here: it only moves the code of small loops, see `nudge.rs` and docs/research/layout-noise.md.

## The walks
| walk | does | cost |
|---|---|---|
| `expand` (A) | copies the body; in place of a call the finished body of the callee, with what is passed in place of its parameters. Folds constants. Addresses stay a base and an offset (`(Ref, u32)`) and become an instruction only where one is needed as a value. Tests and sets of enum tags become loads, tests and stores. Notes every access to a local in memory, and what each loop changes | one visit per instruction |
| `split` | a local whose address is never a value and whose accesses fit in parts that do not overlap becomes one local per part; copies pass parts from one to the other until nothing changes | per access |
| `values` (B) | forwards once: what each local holds, compares that were made before, joins, jumps to a test that is decided. The state goes back by a log, not by copies | one visit per instruction, one per jump |
| `selects` (`select.rs`) | `if c { n = x }` and `if c { n = x } else { m = y }`, with at most 3 cheap instructions that cannot panic and 2 locals to set, become the instructions, the test, `WHEN` and `SET`s that depend on it (`cmov`, `csel`). In a body that is taken in elsewhere `expand` makes a branch of it again. What is computed in vain may be 0, so it must not have the type of a reference | a quick look at each branch, two walks if one of them may do |
| `finish` (C) | backwards: what nobody needs goes. Forwards: writes the result by the rules of ir.rs (uses, ranges, what crosses labels and calls, hints), so the back ends need not know of the pass | two visits |

## Within `values`
- **Nothing twice** (`cse`): a table by operation and operands (256 chains) holds every instruction so far; nothing is pushed out of it, so what is found does not depend on numbers of temporaries. It counts if the operands have not
  changed since (`ver` counts changes per local) and if it is *before* this place on every way here: `runs` is a tree of stretches of code without a label,
  each with the place that all jumps to it are behind. Loads also need that nothing wrote to memory since: any store, copy or call may write anywhere.
  A loop that writes counts as a write at its start. A store passes its value on to loads of the same place and type.
- **Jumps** (`jumps`): at each jump `ahead` reads on at the label, at most 14 instructions, with what is known at the jump. If it comes to a test that is
  decided there, the sets on the way are made here and the jump goes on behind the test, at a label made for that. If the test asks for a comparison made
  just before the jump, the branch is made here. Never over the start of a loop. A branch over a jump is turned around (`turn`).
- **Loops** (`loops`): six free places are kept before each innermost loop. A load goes there if its address is there before the loop and does not change
  in it, and it may be made early: from memory behind a parameter `&T` where `T` has no cell (nobody may write there while the fn runs, and it is there
  as long), or, if the loop writes nothing, from a local, or as long as nothing has happened in the loop yet, a check that may panic included. What may panic itself only in the way of the next point.
- **Tests at the end** (`loops`): a loop that starts with a test leading out of it, which only computes, gets that test before it and at its end, where all
  `continue` go; what is true in both places is noted at the start of the body, for the bounds checks there. So the body is run whenever the loop is, and
  sums, differences, products and checks that are the same in each round go before it as well, as long as no other check or effect comes first.
- **What never happens** (`nowhere`): where `unreachable_unchecked` stands, the branch before it always goes the other way, so it goes, and with it the
  test. A jump that leads there because of what is known counts too, so `checked_add(1).unwrap_unchecked()` is an addition. A short fn that is taken in keeps the test for its caller, at no cost.
- **`Ordering`**: the library makes that of two integers as `(a > b) - (a < b)`; a test of it for -1, 0 or 1 becomes one comparison of `a` and `b` (`ordering`).
- References are never 0: a store of a value of type `&T` notes that. Copies of parts have the type `usize`, since a part of an `Option<&T>` may be 0.

## What each brings

25 Dec 2026, compiler 8e207d87, x86-64, the 21 programs of `bench/runtime`: how much more it takes with `-O -C opt=-NAME`, geometric means of counts. One layout, so cycles only where they
are over 5 %. The compiler: instructions of `-O -j 1` for r100 without the pass; a pass that leaves less to do pays for itself. All against `-place`: with any
flag the images are not used, which costs the compiler 19 % here (and sieve takes 10 % more, not looked into). What `place` brings is in docs/research/layout-noise.md.

| off | instructions | cycles | compiler | most |
|---|---|---|---|---|
| inline | 4.13 | 5.58 | 0.61 | vec_matrix 14.86, print 12.88, iter 11.00, grid 8.86 |
| values | 1.71 | 1.48 | 1.15 | print 3.93, vec_matrix 3.42, iter 3.28, format 2.68 |
| split | 1.51 | 2.37 | 0.98 | grid 2.75, iter 2.46, print 2.32, trace 2.22 |
| drops | 1.11 | 1.13 | 1.00 | vec_matrix 2.23, print 1.67, vec_sort 1.67, vec_map 1.29 |
| jumps | 1.08 | - | 1.01 | iter 1.23, print 1.22, matmul 1.16, sieve 1.14 |
| cse | 1.06 | - | 0.99 | nbody 1.55, sieve 1.15, parse 1.15, modular 1.08 |
| modes | 1.04 | - | 1.01 | sha 1.23, sieve 1.17, matmul 1.11, vec_sort 1.06 |
| loops | 1.02 | - | 1.00 | sieve 1.26, matmul 1.20, vec_matrix 1.12 |
| floats | 1.01 | - | 1.00 | trace 1.16, vec_matrix 1.07 |
| fills | 1.00 | - | 1.00 | sieve 1.15 |
| arrays | 1.00 | - | 1.00 |  |
| select | 0.99 | - | 1.00 |  |
| div | 0.99 | - | 1.00 |  |

`div`, `arrays`, `select` and `fills` help few programs, those much (docs/PASSES.md); here they do not show in the mean.

## Who is taken in
- The finished body of a small fn (`callee`) is made once, by the thread that asks first, and kept in `g.done`. Nobody takes in a fn that calls itself, directly
  or through other small ones; those circles are found by Tarjan's algorithm on the way down. So the result does not depend on who asks or on the number of threads.
  A thread waits for another one only while it makes nothing itself, so no two wait for each other; otherwise both make the body, and the first one counts.
  (Before, a fn took in only those before it in an order by length. That left calls where a short fn calls a longer one that is short when finished, as `next` of adapters does.)
- The limits do not count what is only done with `ub_checks()`: fns of the real library such as `ptr::copy_nonoverlapping` are long only by their checks.
- What is taken in while an image is made also gets code there, or programs without `-O` would have to make it, without the pass.
- Limit: 16 instructions after the pass (`-C opt=inline=N`), without labels, jumps, returns and stores into the result, which mostly go; 100 for closures, derived fns, fns of other crates and `#[inline]`. Not: `#[inline(never)]`,
  recursion, variadic and `extern "C"` fns, `read_volatile`/`write_volatile`, bodies of coroutines, the runtime module on wasm (found by name).
- A callee may bring 256 bytes of locals in memory to the frame, all of them together 1,024: an array in a callee does not stay in the frame of its caller.
- A small fn that is taken in everywhere gets no code of its own, unless the linker knows its name. Its errors are reported all the same.

## Bodies of the library

Instances of library fns go through the pass also without `-O` (`-C opt=-lib`: not), unless their body has neither a loop nor a call of something that may be small (`Inl::gains`, from the generic body). To the pass most of them look alike: the same `ptr::add` goes into the same `next` for each type. So `flat.rs` does that part once, on the generic body, when an image is made (or, with `--no-precompiled`, at the first instance):

- A callee is taken in if it is known which fn it is (no trait), its code runs straight from start to end in at most 40 instructions, it drops nothing, and it is known how what is passed travels: by its type, or as a value of open type on both sides, which is copied.
- Nothing is folded, not even sizes; types under parameters are substituted by types of the caller. So the outcome depends on the bodies alone, not on who asks and when.
- The result is only for `expand`. Uses, ranges and hints are not right in it, and constants never run it. Bodies that drop something in this instance (`busy`) are compiled from the body itself.
- Its `Kept::open` also has the types that a callee takes pointers to.
- The second body, for arguments without a size (`Fx::wide`), gets its small callees too. Pointers to a parameter that may have none are of open type there. A callee that gets such an argument, or one that has no size for sure (`[T]`), is taken in with its second body, which is right for all types.
- A result of open type without `GRET` is in memory whatever the types are (`emit_call`), so it is copied.
- The bodies of intrinsics in `lib/intrins.rs` should have no drop and no check that can fail: either keeps them from being taken in.

For a program with a `HashMap` on the real std 182 callees are finished in place of 338.

## What stays as it is
- A panic keeps its place in the order: checks are never dropped unless both sides are known, and never moved. An operation that may panic is kept without a use.
- Floats are folded with the same operations as at run time; not if the result is NaN, whose bits differ between machines.
- Unions, transmutes, packed fields, payloads read at another type: two accesses that overlap without being the same part leave the whole local in memory.
- `core/src/verify.rs` checks the code between the walks, and the result, in debug builds and with `VERIFY` in the environment (the fuzzers). What an instruction reads, gives and does stands in `core/src/op.rs`.
- Places of panics (`Ir::at`) go with the instructions. Those of a `#[track_caller]` fn that is taken in tell the token of the call, through any number of levels. All records of a `track_caller` fn mean the place of its caller, so it takes in only fns that say nothing or are `track_caller` too. `Location::caller`, `locate` and `attempt` are never taken in: they look at return addresses.
- Checks for overflow belong to the body (`Body::lib`): what comes from the library has its operators replaced by those that wrap, and amounts of shifts by `n & (bits - 1)`, whose check code generation then leaves out (`Ir::below`).
- A callee with type arguments that have no size is taken in with its second body (`Fx::wide`).
- Values travel as `G::inner` says: a parameter or result of a transparent type is that of its field.
- Code of the library that is in the image is always made with the whole set, for programs without `-O` as well (`G::of_image`), also where `--no-precompiled` makes it again. If something with `DEPENDS` is taken in, the instance depends on the checks of the program too.

- Bodies with opaque types stay calls: what they are is known only when all bodies are checked, and the result may not depend on the order.
- No drafts: a body that needs no work of its own once went to its callers raw, to save its own pass. What a body does not do, each of its callers has to do, and it is taken in several times: the cost follows the instructions that are copied. It made
  `n100` slower, not faster, so each body is finished before anyone takes it in.
- `async`: the pass runs on the state machine. A temporary that is set again where the fn goes on becomes a variable.

## Drops
- `DROP` stays an instruction that counts as a call. Where its glue would be one call or less (`cheap`) it is written out: the fields, a test of the variant, the type's own `drop`, which may be taken in then. A drop with a flag becomes a test of the flag, but not on 32 bits.
- Flags (`DFLAG`) are bytes in memory that nothing else knows of; a flag that starts as set gets a `DSET` at the beginning. What is dropped is in memory and its address is known (`esc`), so nothing is kept in registers across the drop.
- What is due on the way of a panic: each call takes the nodes of its caller along. `node` copies those of a callee and hangs them below what is due at the call (`Walk::up`); `due` is written again in `finish`, only for what can throw. If the address of what is dropped is not fixed, a local in memory holds it from where it is made (`hold`, `N_AT`).
- With `-C panic=abort` the same is done, as the code of the images is made for both.
- With `-drops` such bodies are left alone, as are always those with `N_ENV` or `N_STATE`.

## Open
- `select` cannot help where a filter skips a round of a loop, as that is a jump back and not a choice (`iter`), nor with floats.
- `read_volatile` and `write_volatile` stay calls that the pass does not look into.
