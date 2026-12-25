# Drop

`impl Drop`, moves, and what is dropped where: SPEC 11.5, with rustc 1.100 as the judge. Code: `core/src/drops.rs`, drop glue and flags in `cg.rs`.

## The problem
The body pass reads tokens once and emits IR while it reads. Whether a value is still there at the end of a scope depends on all paths to that point,
also on back edges of loops that have not been read. In a generic body it is not even known whether a value needs drop.

## Decision
**While reading, a stack says what is due; afterwards, a dataflow over the finished IR says what is left.**

1. *Schedule* (`Fx::d`). Every variable, parameter and temporary that may need drop is pushed on a stack with its address. The end of a scope emits a
   `DROP` for each entry above its mark and pops it; `break`, `continue` and `return` emit the same without popping. Finished arguments and fields of
   something that is still being built are on the stack too, so an exit in the middle of it drops them; who takes them over removes them.
2. *Moves*. Values that can be moved out of have a *path*: a variable, or a field of a path. `INITP` and `MOVEP` in the IR say where a path gets and loses
   its value; `VARP` says which variant a pattern has found. They are no code.
3. *Elaboration* (`Fx::elab`), once per body, closures separately: a forward dataflow with two bits per path, "may be there" and "may be gone". It runs only if
   the body has a `DROP` and a `MOVEP`. Each `DROP` becomes nothing, a plain drop, a drop behind a flag, or an "open" drop with a state per part.
   A type with a `drop` of its own is never opened: its fields may have paths (they are mentioned), but do not count as parts.
   Only paths whose two bits differ at some `DROP` get a flag, and only their `INITP` and `MOVEP` become stores to it.
4. *Codegen, per instance*. `DROP` of a type that needs none is nothing, nor is its flag. If all calls of a body were such drops, the instance is a leaf
   again. Otherwise it is a call of the drop glue, an instance `(FDROP, type)` made on demand; if a type needs just one `drop` in all, that is called directly.

Everything sits behind `Fx::dr`, "the crate has an impl of `Drop`". Without one, output is byte-identical to that of the compiler before.

## Rejected
| Idea | Why not |
|---|---|
| Flags always, then remove constant ones in one linear pass | One pass cannot remove a flag that a loop changes, so it needs the same dataflow to be as good. How bad a flag for every tracked value is was measured with a build that never decides (all states "unknown"): code of `drop/k1-s1` +10%, `r100cd` +5%, instructions to compile them +5.1% and +2.5%, run time of the program +0.9%. Emitting less code pays for the dataflow |
| Track the state while reading, flag where paths disagree | Correct only with a guess at loop heads: a move later in the body changes the state at the start. That needs a second reading of the loop, or flags for all variables from outside that a loop mentions. State must also be saved and merged at each branch, which costs in the pass every program goes through. Not built |
| Emit drops only after the body, from a table of scopes | IR refers to instructions by index, so nothing can be inserted. `DROP` is therefore emitted at once and at worst turned into `NOP` |
| Drop code inline instead of glue | Each scope end of an enum with payload is a chain of compares; glue is shared by all of them |

## Order of drops
From rustc, by experiment; `tools/dropfuzz.py` checks it.
- A statement's temporaries go at its end, last one first. So do those of a condition, a guard, an arm, a branch, and each operand of `&&` and `||`: these are small
  scopes of their own. The temporaries of a `for` head go when the loop ends.
- Those in the last expression of a block go after the block's variables, and belong to the statement around the block. This is passed on through plain
  nested blocks. A `match` or `if let` at the end of a unit block is its last expression too.
- `let x = &temp` and what counts as such (`Sch::lim`): `&` in struct and tuple fields, constructor arguments, arrays, tails of blocks, arms, below fields
  and casts; and the whole value if the pattern has a `ref`. If the temporary may not be made at all (`if c { &a() } else { b }`), it has a flag.
- A jump out of an expression drops finished operands first, then temporaries, then what lies below: `exit_far` sorts by `lim` and `tail`.
- Bindings of a pattern move only when all of it has matched, guard included (`Drops::pend`). Alternatives inside a pattern remember which one matched.
- Parameters: the bindings of a pattern, then the rest of that parameter, last parameter first.

## Large fns
A drop per value and way out grows with the square of the size of a fn, and so did the lists of what a panic finds due at each call. Four things keep that near linear; `tools/growth.py` watches.
- *Common ends* (`tails.rs`, `share_ends`, after `elab`): `exit_far` notes each `return`, `?` or `break` with drops as an `Out` and leaves a `NOP` before each drop, except in the first. If the last drops and the jump or `RET`
  of one are those of one of the next four, it jumps into that one: the `NOP` there becomes a label. Always forward, never into a loop, and only with the same values due at each drop for a panic. Not in constants and coroutines.
- *The far chain* (`Body::far`): with more than 32 values due, a `return` puts its result away and jumps to a chain at the end of the body that drops everything there is, the last value first, each behind a label. It enters where its newest value is.
  `elab` gives values that are not there on every way a flag, as anywhere.
- *Nodes are used again* (`Chain`): the nodes above what an exit has dropped come back for the calls after it.
- *Flags for a panic*: `elab` gives a call a chain without what has been moved. If a value far down is gone, all above it is written anew. After 2048 + 8 per event such entries, what is moved anywhere in the body is told by its flag from then on.
  Only in bodies with more than 32 paths, whose state then has a third bit per path: "its flag says nothing", so before the first `INITP` and after a `DROP`; the exact state counts there (`tests/realstd/moved_unwind_flags.rs`).
  Such a value is dropped part by part. If a destructor panics in that, the program aborts as with rustc, but without dropping the other parts first.

2,000 times `let v = g()?;` with a `String` each was rejected before ("this much code with unwinding").
The ways for large fns are hardly seen in tests. To check a change, build a compiler with `MANY` 1, `FEW` 0 and `budget` 0, and let `dropfuzz.py` run with it.

## Closures
Path 0 of a closure's body is what it captured by value; the captured places hang below it. At each exit the body has a `DROP` of all that. When the kind is
known, it stays only in a closure that is no more than `FnOnce`. Any other is dropped by who called it by value (`DF_ONCE`): in a generic fn only
the instance knows. Parts of one variable are ordered by field, variables by first use
(`let _ = x` and `match x { _ => {} }` are none). A move out of a type with `Drop` captures that whole value.

## Constants
Their drops go through the same machinery and are checked by the interpreter: reaching one that would do something is an error (E0493).

## Shared data
`G::nds` and `G::dtarget`: see the table in traits.md.

## Reported errors
E0040 explicit `drop`; E0120, E0366, E0367 impls for other types, for some arguments only, or with more bounds; E0184 and E0204 `Copy`; E0509 move out of a type with
`Drop`; E0493. Use of a moved or uninitialised value falls out of the dataflow, but only partly: when a value that needs drop, of a type known not to be `Copy`,
is *moved* again. Reading or borrowing after a move, values without drops, and moves out of references or elements are not checked.

## Differences to rustc
- A const that drops something on a path it does not take, or whose dropped value no longer holds anything to drop, is accepted.
- A drop in an array length or a discriminant is not noticed.

## Cost
Instructions at `-j 1`, PGO, M1.

| | r100 | r1m | k100 | m1 | r100c | closures k1 | gen k8 | traits l1-k1 |
|---|---|---|---|---|---|---|---|---|
| against main at 96e4e72, both as shipped | +0.5% | +0.6% | +0.9% | +0.9% | +0.6% | +1.2% | +0.2% | +0.4% |
| the same training programs for both | +0.8% | +0.9% | +1.3% | +1.4% | +0.8% | +1.6% | +0.9% | +0.8% |
| against b2e0b12 (before traits), this one as shipped | - | - | +3.9% | +3.5% | - | - | -8.4% | - |

The way from an expression to its operands (`expr1`, `binary_since`, `unary`, `postfix`, `block1`, `let_`) is compiled twice, with and without drops. That took a
third off the overhead; doing it for all of `Fx` would leave about 0.5% (plain build), for twice the code.
Not done: cheaper changes won back more than all features had cost (EXPERIMENTS 26).

Time at `-j 1` on the quietest run, against main: r100 +1.5%, r1m +1.2%, k100 +1.7%, m1 +1.2%; against b2e0b12: k100 +4.6%, m1 +3.9%, close to the limit of 5%.

Programs with drops, against the same program that calls clean-up fns by hand (`target/bench/drop`): 4-5% more instructions to compile and 6-10% more time, code 10%
smaller, 0.5-1.3% fewer instructions when run.
