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
