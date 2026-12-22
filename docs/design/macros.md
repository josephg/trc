# Macros

What the language has is in SPEC 11.6. Code: `mac.rs` (definitions, matching, writing expansions, built-in macros, macros as items),
`fxmac.rs` (hygiene and calls in bodies, a part of `fx`), a few lines in `lex.rs`. Measurements: EXPERIMENTS 24.

## The choice
**An expansion is a stretch of ordinary tokens at higher positions of the token array; a call moves the cursor there and back.**
Tokens are the syntax tree, so everything that reads code reads an expansion too, and nothing is read twice.

- *Positions.* The source ends at token `x0`; from there to `XMAX` (2^28) is address space for expansions, touched only when used. Each worker
  claims pieces of it. What a fn expands is forgotten when the fn is done, so bodies use the same memory again and again. Expansions of items stay:
  they are made by the one thread that collects items, and later passes find fns, types and constants in them by position, as in the source.
- *`side`.* A parallel array has one word for each token of an expansion: its position in the source (it came from an argument), or its context (it came from the body of
  a macro). A context is two words in front of the expansion: the position of the call, the context of the body's own tokens, and where the macro was
  defined if that was in a fn. Errors, `line!` and hygiene follow these words. Nothing else is stored about the origin of a token.
- *When.* Macros in bodies, types and patterns are expanded by the worker that compiles the fn, when it gets there. Macros as items are expanded while items are
  collected. If the macro is not known yet (it comes through an import), the call waits, and imports and calls are resolved in turns until nothing changes.
- *Generics.* A generic body is parsed once, so its macros are expanded once and not per instance.

## Matching
Each rule becomes two short programs when the macro is defined: one that matches (`Op`), one that writes (`Out`). All errors in definitions are found there, as in rustc.
- The matcher is an NFA like rustc's, so that ambiguities are the same errors. While there is only one way to go on, it runs without lists.
- **Fragments are not parsed, only measured.** `Skim` walks over an expression, type or pattern, jumps over brackets, and says where it ends. The one real parse
  happens where the fragment is used. So an error inside brackets of a fragment that is never used goes unnoticed (a gap).
- **`$x:expr` stays one operand** by invisible brackets (`NTO`, `NTC`) around it, but only where they matter: `Out::Var` knows the tokens around it, and `f($x)`, `= $x;` and
  single tokens go without. Fragments handed to another macro always have them, as rustc lets them match only certain fragments there.

## Hygiene
Only locals and labels are hygienic. A variable bound by a token of a macro's body gets a symbol of its own, one per name and context (`own_sym`). Tokens from the source, and
from arguments, keep theirs. All other code goes on working with symbols. A macro defined in a fn sees the variables in scope at its definition: a use that finds nothing
in its own context looks in the context around it, among the variables that existed then (`scope_x`).
`$crate` is written as `crate`: there is one crate.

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

## Collecting items in chunks, later
Item macros need the textual scope at their position, which depends on all items before. A parallel item pass could collect per chunk, note calls and definitions, and expand
serially afterwards: calls already wait for imports in the same way (`Collect::late`).

## Sharing
See the table in [traits.md](traits.md). Expansions in bodies belong to one worker. Text that macros make (`concat!`, `stringify!`) and its symbols are added with atomic counters,
but no symbol number gets into the output, so it does not depend on scheduling.
