# Traits with static dispatch

Scope: SPEC 11.3 without closures, `Fn*`, `Drop`, `dyn` and operator traits. Rule for every choice below: a program without traits
must not notice. Bodies are checked once, against bounds; an instance only substitutes types and picks impls.

## Data (frozen before bodies are compiled)
- **A trait is a generic item whose parameter 0 is `Self`**, followed by the trait's own parameters. Its methods are ordinary generic fns:
  `Func::igt` is the trait's list, `self_ty` is `Param(0)`, `Func::tr` names the trait. A provided method is then just a generic fn with a
  body, checked once and instantiated like any other. A required method has a signature and no body.
- `Trait`: parameter count, range of its fns, consts and types (each consecutive in its table, so an item has an ordinal), supertraits.
- `Bound (trait, args)`: `args` is one interned type, `Self` if the trait has no parameters, else the tuple `(Self, params..)`. Comparing or hashing
  a trait reference is comparing two integers. A fn's bounds (its impl's first, then its own) are one range in `bounds`; only generic fns have any.
- `TImpl`: header (trait, args) over its own parameters, bounds, and one word per trait item: the impl's fn, const or type, or 0 for "provided".
- **Impl index**: `(trait, head of Self) -> chain of impls`, in the names table. The head is the outermost constructor (primitive, nominal type,
  tuple of n, array, slice, kind of pointer). Impls for a bare parameter (`impl<T: A> B for T`) have their own chain, tried as well.
- **Method index**: inherent items stay `(nominal type, name) -> definition`, a list only if impls share a name. Trait methods are listed per *name*, because
  a name selects few traits while a type may implement many. Item building marks inherent names that some trait also uses.
- **Scope**: "trait t is in scope in module m" is a names-table entry too, keyed by (m, t). Globs, visibility and `as _` need no further code.

## Method lookup
The present lookup runs first. It is final if it finds an unmarked inherent method. Otherwise (marked, or nothing found) the full probe of SPEC
6.6/11.3 runs: per dereference step, by value, `&`, `&mut`; at each, inherent, then bounds of a parameter, then traits in scope whose impls
may apply. Two traits left at one step: ambiguous. The full probe is out of line.

## Selection
`select(trait, args)` answers no / which impl or where-clause / not yet. Where-clauses in scope (closed over supertraits once per body) win over impls. Impl headers
are matched one way: impl parameters bind, inference variables of the body only make the answer "maybe", so nothing needs undoing. An impl
counts only if its own bounds may hold, recursively, to a depth of 128 and with a step budget: overflow is an error, not a hang.
There are two entry points. Fully concrete types (all of codegen, most calls) go through `G::select`, which reads only frozen tables; its results are shared by all workers.
Types with variables or parameters go through the version in `fx`. That one is slow and most bounds do not need it: `Fx::plainly` first
looks for the bound among those in scope, or asks the cached selection if the type is known. Method probes do the same. `Copy` and `Clone` on concrete types are bits per type, like the "contains a parameter" bit.

## Obligations
Calling a generic fn queues its bounds after the arguments are checked. Each is tried at once; nearly all are decided. The rest wait in a list of
(trait, args, *one* variable). They are looked at again when a type is needed but still open (method call, field, register class), and at the end of the body: once
before integer variables default to `i32`, once after. While the watched variable is unbound an entry costs one comparison. An impl selected for an open
obligation is unified with it, which is how impls drive inference. Still undecided at the end: "type annotations needed".

## IR and instances
- No new call instruction. A call of a trait method is the existing `GENF` call: `gcalls` holds (trait's fn, `Self` + trait + method arguments), resolved
  by codegen. One exception, `Fx::direct`: if `Self` is known and the only parameter, and the impl's fn is not generic, the body pass
  calls that fn like any other. That is the most common trait call outside generic code, and it then costs little more than a plain one.
- **Kept IR** (`Kept`) is one block in the arena. Instances read it in place through a view (`Ir`); only the type table `ltres` and the parameter list are their own.
  `ltres` holds each type that depends on parameters once, without its outer pointers; inferred types that do not depend on any are written into the IR when it is kept.
  An instance therefore substitutes only what it needs. Generated code is not shared between instances: tried, see EXPERIMENTS 21.
- Codegen turns (fn, concrete arguments) into a target through its per-worker cache. On a miss for a trait's fn it selects the impl, then yields the
  impl's plain fn, an instance of its generic fn, or an instance of the provided method. So each instance resolves each distinct callee once.
- Arguments and results whose class depends on the instance already use `CALLG`. The impl's signature must equal the trait's after substitution (checked
  with the impl), so both sides agree on registers.
- **Projections** `<T as Tr>::Item` are a type constructor, treated like a parameter: opaque, in memory. Substitution normalises them, through the
  impl if one applies. Over an unsolved variable they become a new variable plus an obligation that unifies it once `Self` is known; values of that
  type are memory locals until then (stage 0b). Results are memoised per interned projection type.
- **Associated consts** with parameters (also inherent consts of generic impls) are checked once and kept as IR, interpreted once per distinct
  arguments. Reading the tokens again with concrete types would be simpler but wrong: names could then find inherent items instead of the bound's.
  In bodies, `ACONST` is the value of a scalar and `ACADDR` the address of the object holding any other.

## Associated types outside bodies
Headers may use them before all impls are known (`impl<T: A<X = u8>> B for W<T::X>`), so there are three states: impls being read, headers and bounds known,
associated types known. A projection stays raw until the last and is normalised when substituted. `T::Item` in a signature finds its trait by scanning the
bounds in the source, as those may not be read yet. What a trait says of its associated type is assumed when the projection first turns up in a body, not
before: `trait A { type X: A; }` would never end. `Tr<Item = T>` is a bound of its own kind, (item, (trait reference, type)), after the one on the trait.

## Coherence and well-formedness
Two impls of a trait overlap if their headers unify and no bound of either rules the result out. "Ruled out" needs more than "no impl": as in rustc,
another crate could add one for its own types, also behind references, and the standard library could make more types `Copy`. Bounds of structs are checked where
a body applies or builds the type, and in one pass over signatures, fields and impls; both only if any struct has bounds.
A goal with variables that comes up while it is being selected, up to names of variables, answers "maybe". `Self` may be unsized in a trait unless
`Sized` or `Clone` is among its supertraits, so provided bodies without that may not hold it by value.

## What several workers share
Everything else belongs to one worker (`Fx`, `Cg` with its cache of resolved callees, thread-locals). Rules: an element is immutable once another worker can find its index,
or it is one atomic word. An index that travels through memory without a lock is stored with `Release` and read with `Acquire`, after what it points to was written.

| Data | Written by | How others get to see it |
|---|---|---|
| `Ids` tables (`tymap`, `instmap`, `selmap`, `kmap`) | whoever adds, holding the lock of the part | A slot is one 64-bit word (hash, id + 1), 0 until stored with `Release`; readers load it with `Acquire`. So who finds an id sees the element. A table that grows is filled before its address is stored with `Release`; the old one stays readable but gets no new entries, so a reader may miss one and then looks again under the lock |
| `tys`, `tylist`, and the first value of `lay` and `gp` | who adds the type | Claimed with an atomic add (16 parts of `tymap` add at once), written, then published by the slot in `tymap`. The length of `tys` may run ahead of its contents: nobody may walk it while workers run |
| `lay` | any worker, on demand | One word (`Layout::pack`), `publish` and `read`. Workers that race store the same. Before, size and alignment were stored apart: a reader could see the new size with alignment 0, and locals overlapped |
| `appoff`, `offs` | who computes a layout, or an associated type | Offsets are written first, then their start is `publish`ed in `appoff`, then the layout. Racing workers may store different starts, of equal contents. For a projection `appoff` is the result, a type id, published likewise |
| `gp` bits 2-4 (`Copy`, `Clone`) | any worker, on demand | One atomic byte. The other bits never change, racing workers store the same, and nothing else is read because of it: `Relaxed` |
| `nds` (does a type need drop) | any worker, on demand | One atomic byte per type, 0 until known. Racing workers store the same and nothing else is read because of it: `Relaxed`. Types with closures are asked only after the body pass; before, `Fx::nd` looks at them itself |
| `dtarget` (what drops a type) | codegen | One word, `publish` and `read`: callee and offset. The callee is an instance, whole before its index is known |
| `sels` | who selects | Whole before the slot in `selmap`; never changed. Two workers may select the same; the second finds the first's |
| `insts` | codegen | Claimed with an atomic add (16 parts of `instmap` add at once), so the length may run ahead of the contents. `depth` + 1 is stored last, with `Release`; `inst_at` waits for it with `Acquire`. Whoever has the id from `instmap` finds the instance whole. Each is claimed by one worker, by compare-and-swap on `next` |
| end of `instances` | | A worker counts itself busy before it looks for work, and adds instances only while busy. So "nobody busy and nothing left" is final |
| `kinsts` | one worker at a time, holding `klock` | Published by `kmap`. Only `obj` of a scalar comes later: one atomic word; outside `klock` it is used as a number only |
| `objs`, `strs` | holding their locks | The index is handed on by one of the above or stays with the worker |
| `clos` | the worker that checks the fn around the closure | Until that fn is done only this worker knows the closure's type; others meet it as instances, after the pass. For the same reason nothing about types with closures may be memoised in shared tables before that: `G::plain`, `Fx::conc` |
| `fnobjs` | holding its lock | Read by the linker, after all workers |
| `gbodies`, `kbodies`, the bodies in `arena` | the body pass, or serial code | Read only after the workers of that pass have ended, or in the same serial phase |
| `names` | in turns: many workers write (`enter`, `settle`, impl headers), or many read | One atomic word for the key and one per namespace, claimed and changed by compare-and-swap, `Relaxed`: what a word refers to is read only after the workers of the step have ended. Grows only in serial code |
| lists of a chunk's items | the worker that walks it | Read after all walks have ended |
| `fns`, `consts`, `adts`, `traits`, `impls` and the like, from the walk | `enter`, each range by one worker | The lengths are set before, in serial code; read after all have ended. An impl's items are written by the worker that reads its header |
| `patsym` | whoever enters a name that patterns may mean | One atomic byte, only ever set |
| `traits`, `timpls`, `iitems`, `adts`, `fields`, layouts of types without parameters | serial code, or the worker that reads the impl's header | Complete before the first body. `fns`: each written by the one worker that reads its signature |
| code, relocations, batch results | their worker | Read after all workers have ended |
| expansions of macros (`toks`, `side` from `x0` on) | the worker that claimed the piece, with an atomic add on `xnext` | Those of a body are read by that worker only. Those of items are complete before the first body |
| `side` behind the source (where names of called macros start) | the lexer of that chunk | Read after all lexers have ended |
| text made by macros, its symbols | who makes it | Room and number are claimed with an atomic add. Only the claiming worker uses them, in serial code everyone does later |
| `mac.offsets`, `mac.lines` | whoever needs them first | `OnceLock`; everyone computes the same |
| `mac.list`, `mac.scopes` | whoever defines a macro between items | Room is claimed with an atomic add. An index leaves its worker only when the worker is done, or in serial code. Macros defined in a fn belong to its worker |
| `mac.log`, `xitems` | serial code, while items are collected | Complete before the first body |
| `SEATS` in `par.rs` | `par` and the workers | The job is stored after it is complete, and lives until the last worker has counted down `left` (`AcqRel`), which also publishes everything the workers wrote. Job and thread handle are stored and read with `SeqCst`: either `par` sees the handle and wakes the worker, or the worker sees the job |

Shortcuts for bounds and calls (`plainly`, `direct`) follow the rule for closures too.

Checks: `tools/race.py` compares many parallel runs with `-j 1`; run it on arm64, whose memory order is weaker than that of x86. ThreadSanitizer (nightly, `-Zsanitizer=thread
-Cunsafe-allow-abi-mismatch=sanitizer`) finds such races in one run; what the standard library synchronises inside itself (`OnceLock`) is reported wrongly, so shared data uses atomics of our own.

## What code without traits pays
About 0.5% more instructions (m1, k100), spread as one to a few per call over all of the body pass, and 0.13M per run for creating empty tables. No new
test does a table lookup on the way of plain code: each sits behind "callee is generic", "name not found", "list is not empty" or a flag. Type and instance
interning lost their global locks; new lookups must not add any. Lookup does not slow down with the number of impls of a trait or of traits in scope.

## Deliberate limits
No GATs, specialisation, negative or auto traits, or `?Sized`. Not supported, and reported as errors:
- provided methods on an unsized `Self` (`str`, `[T]`): `&Self` is one register in the shared body;
- impls whose `Self` is a projection, associated consts in an impl's header, or in an associated type that depends on that type;
- a type given within the arguments of another type that is given (`A<X = impl B<Y = C>>` in some places);
- a left operand whose type only a later statement settles.
A right operand of open type takes the type of the left one at first (`1u8 + x.conv()`). Only the bodies where that happens are read once more, in a pass that
leaves such operands open and fails if nothing else settles them (`Fx::strict`).

`?Sized` and provided methods on `str` and `[T]` come down to one thing: `&T` would need one register or two, depending on the instance. Values of type `T` have this
already (memory in the shared body, `CALLG`, `GRET`), so `&T` could be handled the same way for a `T` that may be unsized, with a new kind of place for `*x` that keeps the
length. But every `&self` of a provided method is such a `&T`: they need a second body, only for traits that `str` or a slice implements, or all of them get slower.

`Copy` and `Clone` **by hand** are ordinary impls; `Adt::derive` has a bit for each. `G::builtin` asks the selection for such types, `G::follows` answers for types with
parameters where nothing may be inferred. As long as a crate has no such impl (`G::hc`), `clone` is a copy of the bits in all bodies, as before. Otherwise, unless the type is
known and `G::flat`, it is a call of `Clone::clone`, which leads to the impl or, for all other types, to code written by `Cg::clone_glue`, as for drops.

## Bounds on associated types, traits in constants
`A<X: B + C>` is noted by `targ_list` with the position of the bounds, which are read when the trait reference is known, as bounds on the projection (`Fx::item_bounds`).
In the list of a trait they count as implied (`Trait::na`): who has the trait may use them, as for supertraits.

Fns of a `const trait` and of a `const impl` are marked as `const fn`, so their bodies are checked like these. `Fx::const_call` rejects a call of a trait's fn in a
constant if the impl is known and not `const`; if it is not known, `ceval` finds out. That a bound is `[const] A` is read and forgotten: `fn f<T: A>` may call `T::a`
in a `const fn`, which rustc rejects. In a crate with `derive_const` all derived impls count as `const`. `Fn` traits do not work in constants.
