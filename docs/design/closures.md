# Closures and fn values

Scope: SPEC 11.4 without `dyn`, `impl Trait` and `Drop`. As for traits: a program without closures must not notice, and rustc decides what is right.

## The problem
Bodies are compiled in one pass over the tokens, with no tree. But a closure's value is made *before* its body runs, and what goes into the
value is known only *after* the body has been checked:
- What is captured are places (`a.b.0`), not variables. Which ones depends on field types, on autoref in method calls and on patterns.
- How depends on types too: `v` moves `v` or copies it; `x.f()` takes `&x`, `&mut x` or `x`.
- Types flow both ways. The body can settle types of the enclosing fn (`let mut n = 0; let f = || n += g();`), and later code can settle the
  types of the closure (`let f = |x| x; f(1u8)`).

## Four ways
| | Idea | Wrong or impossible | Cost |
|---|---|---|---|
| a | Scan the closure's tokens for captured names, lay out the environment, then compile the body in line | Names say nothing about modes, types or fields: `\|\| s.0`, `\|\| s.len()` and `\|\| s` look alike. The scan must also know shadowing, patterns, struct field names. So all captures would be whole variables of unknown mode, and (b) is needed on top to correct them | scan alone: +1.5% (k1-s1), +1.0% (k8-s2) of compile time |
| **b** | **Compile the body at once into a buffer of its own, derive the captures from the finished IR, create the value last** | Nothing found | capture analysis: 2.7% and 2.5% on the same files |
| c | Compile the body at the end of the enclosing fn, when all types are known | Inference order: `let f = \|\| 1u8; let x = f(); x.count_ones()` needs the body's type at the call. Types that only the body settles come too late for the code after it | not measured |
| d | A tree for closure bodies only | Nothing, but a second front end for every expression, pattern and statement | not measured |

(b) was built. The costs are instructions of plain builds on the M1, measured by adding an equivalent name scan, and by running the analysis
11 times instead of once. Closure-dense files (43 closures per 1000 lines); real code has far fewer closures.

Arguments that are closures are checked after the other arguments of a call, as in rustc, but must be *built* in source order. The code of a late
argument is emitted late and reached by jumps; registers do not live across them.

## How it works (`core/src/clo.rs`)
1. **Expected signature.** From an `Fn*` bound on the callee's type parameter, from pending bounds of an inference variable, or from an expected
   `fn(..)` type. Written types are unified with it before the body is checked, since a written type of one parameter can settle another.
2. **Body.** `closure_with` swaps in a fresh `Body`; scopes, unknown types and pending bounds stay shared with the enclosing fn. `return`, loops and
   the return place are saved and restored. A use of an outer variable emits a placeholder of two instructions and is noted.
3. **Captures.** `captures` walks the IR once and gives each pointer a path from its variable (field, dereference, element). Loads, stores, copies and
   notes (`&`, `&mut`, autoref, pattern bindings, moves) become uses `(place, mode)`. `use_of` applies the edition 2021 rules:
   - without `move`: stop at a move out of a dereference; by-reference use through a `&` captures that reference;
   - with `move`: everything by value, cut off at the first dereference;
   - array elements capture the array; `let _ = s` and unused places capture nothing.
   Places that contain each other merge into one with the stronger mode. Then the placeholders become loads from the environment.
4. **Kind.** The strongest mode used: move out -> `FnOnce`, mutation -> `FnMut`, else `Fn`.
5. **Value.** Back in the outer body, the captures are stored in order of first use. The layout has the most aligned captures first: no padding, and the
   same `size_of` as rustc.
6. **Types.** `Tk::Closure(id, arguments of the enclosing fn)`, `Tk::FnDef(fn, arguments)`, `Tk::FnPtr(signature)`. While the fn is being compiled its own
   closures live in `pclos` with open types. When the fn is finished, `finish_closures` writes final types and a kept body to `clos`.

A closure is compiled like an instance of a generic fn, whose arguments are those of the enclosing fn. So closures in generic fns need nothing else,
and a closure that is never called or passed on costs no code. `callable` answers the `Fn*` bounds for all three types and `F::Output`; there are no
impls to search. A fn pointer to a closure is the address of its instance: a closure without captures has no environment parameter.

**Impls by hand.** Only core may write `impl FnOnce<Args> for T` (`AssertUnwindSafe`). The traits have their methods, with `extern "rust-call"`: the arguments
are one tuple. Everything else goes on asking `callable`, which for a struct or enum looks at the impls (`hand_call`), so a type can be called with one list of
arguments only. A call goes to the shim that also serves boxes; it builds the tuple and calls the method (`call_impl`). Outside of core the methods cannot be named.

**Several threads.** A `Clo` entry is written by the worker that compiles the fn, or under `klock` for a constant. Others can only reach it through
an instance or a constant that is published afterwards. Layouts and offsets use `VArr::publish` and `read`.

## `Drop`
Built; see drop.md, "Closures".

## Differences to rustc
- A captured variable of type `()` takes no space (by reference: 8 bytes in rustc).
- Accepted though rustc rejects them: `let q = r;` with a captured `r: &mut T` counts as mutation, not as a move, so the closure is `FnMut`. The
  statement `x;` does not move `x`, unless the crate has an impl of `Drop`. There is no borrow checking, as elsewhere.
- `FnOnce` of a type of core with an impl of `Fn` as well calls `call`, not `call_once`: a call always takes the least demanding of its impls.
