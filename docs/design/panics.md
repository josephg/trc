# Panics

What a panic prints is what rustc's std prints, but for the number of the thread:

```

thread 'main' panicked at src/main.rs:3:14:
index out of bounds: the len is 3 but the index is 7
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
```

Then the program ends with 101. Where a program can unwind (unwind.md) it goes up to `catch_unwind` or the start of the program, and what is due is dropped; without it a panic is the end. `--no-panic-messages` leaves the messages out, and so does `-C panic=immediate-abort`, which ends with SIGABRT as `-C panic=abort` does. `tests/messages.sh` compares output, place and exit code of 80 programs with rustc, natively and on wasm.

## What it costs

Nothing on the way that is taken: a check is a comparison and a jump to a call behind the fn, as it was without messages. The call has no arguments. Everything else is in a table that is only read when a program panics, and the reader of it (`rt_report`, 5 to 8 KB) is linked only if there is a table. A program that cannot panic has neither.

## Places

`Fx` notes for each instruction that can panic, and each call of a fn with `#[track_caller]`, the token and a kind (`Ir::at`, by instruction: numbers of instructions never change, but the optimiser must keep the list in step if it copies or inlines code). `Fx::st` is the token where the expression begins that is being made: rustc names the operator's whole expression, for a method call its name, for an index the bracket or the operand as noted in `Fx::index`.

Code generation adds where the operands are when the check fails (`Site`: registers, constants, stack slots). `Sites::end` turns that into records when the fn is done.

Line and column are found when a record is made. `G::offset` must not lex a file again for that: the lexer notes for each 64 bytes of source how many tokens are before them and where the first one starts (`Syms::blocks`, one word). A search there and lexing 64 bytes give the place of any token. A debug build checks it for all tokens of each program. The next place is often a few tokens behind the last one: then lexing goes on from there. Lines are counted in a table with one word for each 128 bytes (`Cut::lines`), which the threads that lex make. A place costs about 1,400 cycles in a program of a million lines, nearly all of it waiting for source that has left the cache: that is most of what messages cost (k100 +3%, m1 +5.5%; nothing with `--no-panic-messages`).

## The table (arm64, x86-64)

Behind the code, made by `places::Table`, one part per fn that has records:

- header: number of parts; offsets of the texts and of the names of files; the architecture;
- per part 12 bytes: how far before the table its code begins, its records, its file and flags;
- records: distance from the last call (varint), kind, line (difference) and column, then operands or a text.

`rt_report` (core/src/lib/routines.rs, compiled into the compiler by tools/routines.sh) looks for the return address of the call of the panic stub. If the fn is `track_caller`, its part says how to find its own return address, and the search goes on with that. So nothing is passed to such fns, and none costs more than others. This only works because we know the frames of all code in between: a `track_caller` fn that is called through a pointer or by foreign code has no record; then the place is that of the fn itself, which stands before its records, as rustc has it by a shim. One that is passed as a closure is called without anything in between, but rustc has a method of `FnOnce`, `FnMut` or `Fn` there, and names that: `Fx::tell_method` notes it at each call of a value whose type is a parameter, and only an instance that calls such a fn makes a record of it (`places::told_place`). In a `dyn FnMut` it is told as in a `dyn Fn`, as both have the same code. Only a pointer to a fn declared in an `extern` block names the definition where rustc names the declaration (rustc's test track-caller-ffi).

`panic::Location::caller` asks the same reader, and keeps each answer, so that it is `&'static`: in a table of 4,096, and behind it as many larger ones from `mmap` as are needed.

A panic while the message of another is being made (`panics/panic-in-message-fmt`) prints a short message and aborts. The flag for that is one per program, not per thread: when there are threads it has to be per thread.

## wasm

No program sees its return address there. A check that fails passes a record to the runtime (`places::record`: an object with the place and the text), and a call of a `track_caller` fn sets a global to the place first, which that fn reads when it begins. That is cheap, but not nothing. The fn sets it back to 0, so after a call through a pointer it takes its own place. What a routine says that may overflow is in two other globals. Only `wasm32-wasip1` prints; on `wasm32-unknown-unknown` a panic is a trap, and `Location::caller` works.

`__trap` in the runtime reports where it was called, `__stop` only stops: what ends a report must be the second.

The runtime of a wasm program is always all there, so an empty program is larger by the part that prints.

## Messages with arguments

`panic!("{x}")` and the like call `Location::panic_fmt`, which is `track_caller`: `panic::locate` prints the first line, the arguments are printed as by `eprint!`, `panic::stop` ends the program. A message without arguments is a text in the table. `assert_eq!` of plain integers and `bool` is one instruction (`CHKEQ`, `CHKNE`) with a record; of other types it formats.

## Raw pointers and `transmute`

Debug builds check, as rustc's do (core/src/ubchk.rs): `*p` that is read, written or borrowed with `p` null or not a multiple of the alignment, and an enum out of `transmute` that has no such variant. A failure aborts: it cannot be caught. A place that is only named (`let _ = *p`, `&raw const (*p).x`) is not checked, nor is null for a type without a size, unless it is borrowed.

- One comparison finds both: the address is rotated right by the low bits that have to be 0, so that these make it too large, and 1 is taken away, which makes null the largest number. The report turns it back.
- The same pointer again, in the same block and not set since, is not checked again (`Fx::good`).
- **Who decides.** The crate of the fn, not the one that uses it: its `cfg(ub_checks)`, which is kept with the crate. The library has none. For overflow the same holds, but in generic and `#[inline]` fns the crate that makes the code must have the checks too (`Fx::checks`, `Body::nochk`): for what a plain fn calls that is the crate of that fn. If crates differ in this, a generic or `#[inline]` fn is there twice, and vtables too (`pre::Other`, `G::checks_of`). `tests/crates/46_*`, `47_*`, `64_*` and `65_*`.
- rustc does **not** check `ptr::read`, `ptr::write` and `write_bytes`.
- What fns of the library ask of `unsafe` code (`slice::get_unchecked requires ..`): all of it, with upstream's messages.
- The column differs in `let ref x = *p` and for a `Box` behind a raw pointer.
- Costs [M]: nothing for code without raw pointers and `transmute`; 80,000 lines full of `*p` take 12% more instructions to compile, and the file is 40% larger.

## Differences

- Panics inside of core that are not `track_caller` name `<core>:LINE:COL`; rustc names a file of its library. `i32::pow` says "attempt to multiply with overflow" there, rustc "exponentiate".
- `RUST_BACKTRACE` has no effect.
- Panic hooks and `PanicHookInfo` exist where a panic can be caught (unwind.md), not on wasm; `#[panic_handler]` does not.
