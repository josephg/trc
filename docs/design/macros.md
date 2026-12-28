# Macros

What the language has is in SPEC 11.6. Code: `mac.rs` and the folder `mac/`, whose files the top of `mac.rs` lists; `fxmac.rs` (hygiene and calls in bodies,
a part of `fx`); a few lines in `lex.rs`. Where a token of an expansion is from: `side.rs`, `origins.rs`. Measurements: EXPERIMENTS 24.

## The choice
**An expansion is a stretch of ordinary tokens at higher positions of the token array; a call moves the cursor there and back.**
Tokens are the syntax tree, so everything that reads code reads an expansion too, and nothing is read twice.

- *Positions.* The source ends at token `x0`; from there to `XMAX` (2^28) is address space for expansions, touched only when used. Each worker
  claims pieces of it. What a fn expands is forgotten when the fn is done, so bodies use the same memory again and again. Expansions of items stay:
  later passes find fns, types and constants in them by position, as in the source. Which worker made them, and so where they are, does not matter for the output.
- *`side`.* A parallel array has one word for each token of an expansion: its position in the source (it came from an argument), or its context (it came from the body of
  a macro). A context is two words in front of the expansion: the position of the call, the context of the body's own tokens, and where the macro was
  defined if that was in a fn. Errors, `line!` and hygiene follow these words. Nothing else is stored about the origin of a token.
- *When.* Macros in bodies, types and patterns are expanded by the worker that compiles the fn, when it gets there. Macros as items are expanded while items are
  collected. If the macro is not known yet (it comes through an import), the call waits, and imports and calls are resolved in turns until nothing changes.
- *Generics.* A generic body is parsed once, so its macros are expanded once and not per instance.

## Matching
Each rule becomes two short programs when the macro is defined: one that matches (`Take`), one that writes (`Put`). All errors in definitions are found there, as in rustc.
- The matcher is an NFA like rustc's, so that ambiguities are the same errors. While there is only one way to go on, it runs without lists.
- **Fragments are not parsed, only measured.** `Skim` walks over an expression, type or pattern, jumps over brackets, and says where it ends. The one real parse
  happens where the fragment is used. So an error inside brackets of a fragment that is never used goes unnoticed (a gap).
- **`$x:expr` stays one operand** by invisible brackets (`NTO`, `NTC`) around it, but only where they matter: a rule knows for each of its variables the tokens around it (`Place`), and `f($x)`, `= $x;` and
  single tokens go without. Fragments handed to another macro always have them, as rustc lets them match only certain fragments there.

## Hygiene
Only locals and labels are hygienic. A variable bound by a token of a macro's body gets a symbol of its own, one per name and context (`own_sym`). Tokens from the source, and
from arguments, keep theirs. All other code goes on working with symbols. A macro defined in a fn sees the variables in scope at its definition: a use that finds nothing
in its own context looks in the context around it, among the variables that existed then (`scope_x`).
`$crate` is written as `crate`: there is one crate.

## `macro`
A `macro` is compiled like a `macro_rules!`; `define` tells them apart by the keyword before the name. It is an item of its piece (`walk::Piece::macros`) and entered in the names table under
`MACSYM | name` in its module with its visibility: those written in the source before the marks are walked (`scopes`), so their order does not matter, those made by macros when their piece is.
The contexts of its expansions do not say `DefinedIn::Items` but `DefinedIn::Module`. From a token, `G::site` goes along the calls to the first such context: that is the module from which the name is seen. What a
`macro_rules!` writes counts as written where it is called, as in rustc. `G::near` decides for the first name of a path: the module of the `macro` if it has the name; else the place of the call, but only for names that
a `macro` wrote there (`Shared::own`, noted when expansions are entered); else that is an error. While `Fx` reads such a path, `module` is that of the `macro` and `home` the real one (`at_site`), so the rest of the path
and its privacy need nothing else; arguments in it (`Vec::<$t>`) go by their own tokens. Imports ask the same two questions. Programs without a `macro` pay one comparison per path (`sited`).

Not done: names of items that a `macro` writes are entered under their plain name, so code outside can see them and two calls clash. That needs a symbol per name and context as for locals.

A macro with `#[rustc_builtin_macro]` is only its name (`Native::Item`); its rules are not read. When it is called, the prelude of macros is asked for that name.

## Metavariable expressions
`$$` is a run that starts at the second `$`. The others are steps of their own (`Put::Count`, `Index`, `Len`, `Concat`); `count`, `ignore` and `concat` count as uses of their variables, which decides how often a repetition
repeats. The writer keeps a stack of the repetitions around it (`Lists::rounds`). `concat` can make names that nobody has seen, also in bodies, where the tables per symbol have their
size (`G::nsym`). Such a name always comes with a context, and variables with a context have slots of their own, so `Fx::scope` need not grow.

## Unstable features
Chunks are read in parallel and `#![feature]` may be in another one, so uses are noted (`G::needs`) and looked at when all items are collected (`check_features`); from then on the answer is known at once. Our core is exempt.
Other features are not checked.

## Scopes
Textual scope is a linked list of definitions; a log says from which position on which entry holds. Path-based names (`#[macro_export]`, `use m as n`) are in the names table, in a
namespace of their own. Local macros are linked the same way and end with their block. In a fn, what a name means is remembered per textual scope.

## What programs without macros pay
Everything hangs on two facts. The lexer turns an identifier before `!` into a kind of its own (`MACID`), so nobody has to look for a `!`; and without a `MACID` in the crate, `side` is
null and `macs` false. The hot path of variables asks one question for macros and closures together (`p < fast`). What is left is 0.4-0.5% of the instructions.

## Rejected
| Alternative | Why not |
|---|---|
| Rewrite the tokens of a body with its macros expanded, then parse that | r100m +1.6% instructions, +0.9% for the copy alone (prototype that copies bodies with macros; it does not even splice). Statements still need to know where an expansion ends, and all tokens lose their position in the source |
| Expand the whole crate into a new stream before collecting items | Not built. Costs the same copy for all code and is serial, as textual scope is; item macros need name resolution anyway |
| Read the macro's rules at each call instead of compiling them once | r100m +4.7%, stress tests +18 to +32% (prototype: compiles at each call). It pays only for macros used about once |
| Parse fragments for real to find their end | Not built. `Fx` cannot parse without checking types and emitting code, so it would need a second parser, and every argument would be parsed twice, once more for each macro it is handed to. All of matching, with `Skim`, costs 1.4% of r100m |
| Expression fragments always in invisible brackets | Not measured alone; decided per place when the macro is defined, which costs nothing per call |
| A context on every token | Would double the memory traffic of lexing for all programs; `side` exists only behind `x0`, and for names of called macros |

## Macros between items
They are expanded in parallel, each with the textual scope of its place: see [collect.md](collect.md).

## Sharing
See the table in [traits.md](traits.md). Expansions in bodies belong to one worker. Text that macros make (`concat!`, `stringify!`) and its symbols are added with atomic counters,
but no symbol number gets into the output, so it does not depend on scheduling.
