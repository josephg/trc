# The borrow checker

## Where it reads from

The IR has lost what a borrow checker asks for: `let b = a` gives one register two names, pointers fold into addresses, closures that are
arguments are compiled out of order. Keeping it would cost every compilation. So the main pass stays as it is and, for a body that is to be
checked, only *notes* what it decided, by token (`core/src/jot.rs`): the variable a name means, the type of operands, what a method takes, which
steps through `Deref` it made, how a pattern binds, where the expansion of a macro is. When the body is done, a second reading of the same
tokens (`core/src/reread.rs`) makes a graph as rustc's MIR has it: blocks, places, and per statement one use, move, borrow or assignment
of a place. It decides nothing again; a note that is missing makes it accept, and is counted (`-C borrowck=show`). The checks
(`core/src/borrowck.rs`) run on that graph with the rules of `rustc_borrowck` 1.100. Generic bodies are read once, before instances. With
`-C borrowck=no` the cost is one branch per note that is not taken; bodies of the library are never checked in a user's compilation.

## Lifetimes in types (step 2, to be designed)

What identity of types needs even without a borrow checker: which lifetimes in a type are bound by a `for`, and by which one, which are
`'static`, and all others alike, as after rustc's erasure; names of bound lifetimes do not count. Ids must be the same across crates, with
and without images. Tests of tests/ui that fail without it:

- lifetimes/any-lifetime-escape-higher-rank: `downcast_ref` succeeds between `fn(&String) -> Foo<'static>` and `fn(&String) -> Foo`, and
  between `dyn for<'a> AsStr<'a, 'a>` and `dyn for<'a> AsStr<'a, 'static>`: safe code gets a dangling reference. A hole, not only a test.
- unboxed-closures/type-id-higher-rank: also where the `for` stands, `for<'a> fn(fn(&'a isize) -> &'a isize)` or `fn(for<'a> fn(..) -> ..)`.
- type/typeid-consistency: `for<'a> fn(&'a i32) -> &'a i32` and `for<'a> fn(&'a i32) -> &'static i32`.
- type/type-name-basic: the name of `dyn TrL<'_>` has its `<'_>`.
