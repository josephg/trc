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
There are two entry points. Fully concrete types (all of codegen, most calls) go through `G::select`, which reads only frozen tables and is cached per worker.
Types with variables or parameters go through the version in `fx`. `Copy` and `Clone` on concrete types are bits per type, like the "contains a parameter" bit.

## Obligations
Calling a generic fn queues its bounds after the arguments are checked. Each is tried at once; nearly all are decided. The rest wait in a list of
(trait, args, *one* variable). They are looked at again when a type is needed but still open (method call, field, register class), and at the end of the body: once
before integer variables default to `i32`, once after. While the watched variable is unbound an entry costs one comparison. An impl selected for an open
obligation is unified with it, which is how impls drive inference. Still undecided at the end: "type annotations needed".

## IR and instances
- No new call instruction. A call of a trait method is the existing `GENF` call: `gcalls` holds (trait's fn, `Self` + trait + method arguments). This is so
  even if the body pass knows the impl: callees are resolved in one place.
- Codegen turns (fn, concrete arguments) into a target through its per-worker cache. On a miss for a trait's fn it selects the impl, then yields the
  impl's plain fn, an instance of its generic fn, or an instance of the provided method. So each instance resolves each distinct callee once.
- Arguments and results whose class depends on the instance already use `CALLG`. The impl's signature must equal the trait's after substitution (checked
  with the impl), so both sides agree on registers.
- **Projections** `<T as Tr>::Item` are a type constructor, treated like a parameter: opaque, in memory. Substitution normalises them, through the
  impl if one applies. Over an unsolved variable they become a new variable plus an obligation that unifies it once `Self` is known; values of that
  type are memory locals until then (stage 0b). Results are memoised per interned projection type.
- **Associated consts** of a parameter are an instruction naming (const, arguments), like `SIZEOF`, evaluated per instance.

## What code without traits pays
Nothing per call, path or type: every new test sits behind "callee is generic", "name not found" or "list is not empty". Fixed costs: a few empty tables, a
larger `Fx`, and more code in the binary. Type and instance interning lost their global locks; new lookups must not add any.

## Deliberate limits
No GATs, specialisation, negative or auto traits. Overlapping impls are only found when identical. Trait bounds on struct definitions are not checked at uses.
