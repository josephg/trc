# Collecting items

From tokens to tables: which items there are, what numbers they have, what each name stands for. Code: `collect.rs` has the steps and says what is in its modules; `imports.rs`; impl headers in `impls.rs`.
This used to be one walk over the whole crate by one thread. Now all long steps are parallel, and nothing in the result depends on how many threads there are or on
where the source was cut.

## Steps
1. **Walk** (parallel, `walk`). Whoever lexed a chunk lists the items in it. All numbers count from the start of the chunk: "the 5th fn here". A module that was already open
   where the chunk begins is "n levels out from here". Nothing outside of the chunk is read or written, but for symbols.
2. **Join** (serial, start of `collect` and `scopes`, 0.1 ms on r1m). Goes through the modules of all chunks in order, which gives each its number and parent, and through the marks:
   definitions of macros, calls, ends of modules. After this each call knows its textual scope.
3. **Expand** (parallel, `expand`). A macro call between items is a *hole* in the list of its chunk. It is filled by a small walk of its own, over the expansion.
4. **Enter** (parallel, `enter`). Adding up the lengths of the lists gives the first number of each list; then each is copied to its place in the tables of `G` and its
   names are entered. The numbers are those that one walk over the source would give, and late holes come after all others.
5. **Imports** (parallel, `Imports::resolve`), in rounds. What waited for a macro that is imported then goes through 3 and 4, and imports get another turn, until nothing changes.
6. **Impl headers** (parallel, `each`). Items of inherent impls are entered under their type. Trait impls are put in their lists afterwards, by one thread in the order of the source,
   because the order of a list matters.

## Cutting anywhere
A chunk may end after any `}` in column 0. That may be within modules, but not within anything else; the lexer notices (a bracket that is open and not that of a module). So the walk needs no
stack: `mod x {` is an item that opens a module, and `}` one that closes it. If a cut was wrong, or if there is any error at all, everything is done again in one
piece. That is why errors do not depend on the cuts: they always come from the uncut source.

`CHUNK=n` in the environment sets the size of chunks in bytes. `tests/chunks.sh` compiles with sizes from 1 up and compares; `tests/run_chunks` has programs made for it.

A file ends where the chunk that names it is cut too: `mod x;` closes a chunk, the file's chunks follow, and the next begins with the module still open (docs/design/crates.md, "As built").
A module that is off and not closed in its chunk cannot be skipped, so that file is done in one piece.

## Names
`Names` is one open-addressed table, (owner, symbol) -> type and value, each one atomic word (definition, visibility). The visibility is the module in which the name is visible, 0 for everywhere: module 0 stands above the root. Before a parallel step `reserve` makes room for all that the step can add, so the
table never moves while several threads write. An entry is claimed by compare-and-swap on its key and defined by compare-and-swap on the word. Whoever finds the word taken has
found a duplicate. Which of the two came first is chance, so the message is made afterwards, by one thread, from the lists (`twice`).

A new table is at most half full. The estimate is good (2% too high on r1m), and tables that are fuller cost more later than they save here, see EXPERIMENTS 28.

## Imports in rounds
An import may depend on another one, a glob may supply a name or be hidden by one. In each round, all open imports first look up what they name, and only then all enter what they found. So what
is found in a round does not depend on the order within it.

A name that an open import may still define is marked in the table (`IMPORT`, with a count). In a *strict* round, who meets such a mark, or a module with open globs that lacks the name, waits. If a strict round achieves nothing,
one *lenient* round takes what there is; this is what makes cycles of globs work. r1m needs 4 rounds for 69K imports, the second only for 8K.

## Macros between items
The scope of `macro_rules!` is textual, so a call sees what was defined before it, wherever the chunk began. Two things make this parallel:
- The scope is a linked list of definitions (`Shared::scopes`): a scope is one number, and a hole keeps that of its place.
- Most calls do not define macros. Those that may are known beforehand: `macro_rules` is in the arguments, or in the rules of the macro or of one that these call (`Macro::makes`). They are expanded at once, while the
  marks are read, and all others in parallel afterwards.

`makes` goes by names and may be wrong. If a call that was put off does define a macro, all are done again in order. So the guess costs time at worst.

## Alternatives
| Design | Result |
|---|---|
| A separate parallel pass over the tokens after lexing instead of a walk in the lexer's worker | The same within 1%. The gain comes from the threads, not from tokens that are still in the cache. Kept in one because the cuts are handled in one place |
| One walk, but names entered in parallel | Not built: entering names was only 1 of 12 ms |
| All item macros one after the other | +1.0 ms of 16 on r100m, +0.8 of 4.1 on macros/k8, at `-j 8` |
| A names table that grows | +1.8 ms on r1m |
| Expanding all macros in rounds and checking the guesses | Not built: code that defines macros one after the other would need a round for each |

## What is still serial
On r1m, in ms: fields and discriminants 2.7, consts 4.8, lists of trait impls and associated types 1.2, joining and `settle`ing globs 0.3.
