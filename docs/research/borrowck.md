# The borrow checker

> **The first borrow checker, which this describes, was deleted on 28 December 2026**; a new one is designed. The last commit with it is tagged
> `borrowck-first`. The rules of rustc that are written down here still hold; the files are gone, but for the solver, which is in `solve/`.

`-C borrowck=yes`, `no` (default while it is written anew, since 28 December 2026: nothing else has to wait for it then), `show` (says what was read, and what was not understood), `trail` (prints the trail of each body).
Bodies of the library are never checked in a user's compilation; generic bodies are read once, before instances.

## From the main pass to a graph (step 1)

The IR has lost what a borrow checker asks for: `let b = a` gives one register two names, pointers fold into addresses, closures that are
arguments are compiled out of order. So the main pass says itself what happens, while it reads.

1. `core/src/trail.rs`: the **trail**, a list of events of 20 bytes. Each is about a *place*: a variable, and steps from it (`*`, a field, an
   element, what a `Deref` that is a call leads to). Places are nodes of a tree, so a way can have any length and the same place is the same
   number. An operand that has a place is *pending* (`Trail::pend`) until somebody says what is done with it: borrowed, looked at, assigned to.
   If nobody does, it is used, which moves it or copies it. Hooks are behind `if self.tl_on`; that is all that `=no` costs.
2. `core/src/graph.rs`: at the end of the body, when all types are known, the trail becomes blocks and statements as rustc's MIR has them.
   `&&`, `||` and `!` keep the ways apart on which they hold and fail. What a pattern moves, it moves after the guard. A closure gets a graph of its
   own, and its captures (the rules of 2021, or whole variables before that) are statements where it stands.
3. `core/src/borrowck.rs`: the checks, with the rules of `rustc_borrowck` 1.100: values that were moved or never set, changes of what is not
   `mut` or behind a `&`, moves out of what cannot be moved out of. The first error in the order of the text is reported.

What is not known is no error (`Maker::gap`, a type of `NONE`).

Ways that end because of types: a call whose type has no values, and a `!` that becomes another type. Not the value of a `?`, nor code after a condition
that is constant: rustc goes on there.

`tools/borrowfuzz.py` changes one thing in a real crate and compares with rustc; it is a mode of `tools/fuzzall.py`.

## Lifetimes in types (step 2, to be designed)

What identity of types needs even without a borrow checker: which lifetimes in a type are bound by a `for`, and by which one, which are
`'static`, and all others alike, as after rustc's erasure; names of bound lifetimes do not count. Ids must be the same across crates, with
and without images. Tests of tests/ui that fail without it:

- lifetimes/any-lifetime-escape-higher-rank: `downcast_ref` succeeds between `fn(&String) -> Foo<'static>` and `fn(&String) -> Foo`, and
  between `dyn for<'a> AsStr<'a, 'a>` and `dyn for<'a> AsStr<'a, 'static>`: safe code gets a dangling reference. A hole, not only a test.
- unboxed-closures/type-id-higher-rank: also where the `for` stands, `for<'a> fn(fn(&'a isize) -> &'a isize)` or `fn(for<'a> fn(..) -> ..)`.
- type/typeid-consistency: `for<'a> fn(&'a i32) -> &'a i32` and `for<'a> fn(&'a i32) -> &'static i32`.
- type/type-name-basic: the name of `dyn TrL<'_>` has its `<'_>`.
