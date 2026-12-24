# Names and lines for backtraces and debuggers

## Names (done)

`-g`, `-C debuginfo=1|2` or `-C strip=none` give a program for macOS, Linux or FreeBSD a symbol table: `core/src/symbols.rs`, written by `macho.rs` and `elf.rs`. `-C strip=symbols` wins over all.
rustc's programs have one unless they are stripped; ours only if somebody asks, as cargo does for its dev profile. Who does not ask does not pay: such a program has nothing that reads symbols either.
The image of std has `backtrace_rs::symbolize::gimli::resolve`, the one way to that, `gimli::Symbol::name` and the `fmt` of `SymbolName`, which lead to rustc-demangle (74 KB), marked with `pre::NAMES`, and the linker takes in their place a fn that does nothing. A backtrace then says `<unknown>`, as that of a stripped program of rustc.

- Who reads it: std for `RUST_BACKTRACE=1` and `Backtrace`, gdb, lldb, perf, nm. std opens the program's own file with the crates gimli, object and addr2line,
  which are now in our image of std as in rustc's.
- Form: Mach-O `LC_SYMTAB` with its table in `__LINKEDIT` before the signature; ELF `.symtab` and `.strtab` behind all that is loaded, and section headers for them.
  Nothing of it is loaded when the program runs.
- Names are plain, not mangled: `<bt::S>::method::<u8>`. std prints a name that it cannot demangle as it is. They end after about 200 bytes, with `-g` 4000. A `Trait::Item` of a parameter keeps the parameter's name.
- Made at link time and written straight into the file, in shares of 128 pieces of code by all threads. wasm has none: std cannot walk the stack there.

Cost, x86-64 Linux, real std, `-C borrowck=no`:

| program | M instructions, `-j1`: without, with `-g` | ms, `-j1` | file, KB |
|---|---|---|---|
| empty `main` | 3.0, 6.7 | | 310, 1030 |
| r100 | 408, 426 | 59.5, 63.6 | 2399, 4066 |
| r1m | 4207, 4377 | 617, 656 | |
| m1 | 3293, 3373 | 426, 444 | |
| n100 | 1432, 1478 | 269, 278 | 5511, 8991 |

An empty `main` has 720 KB more with `-g`: its own names, and what of std reads them (gimli, addr2line, object).

Without symbols the work for them is not done. What remains is a larger image of std (its new instances are in it for `-g`): 0.2 M instructions for each program.

## What cargo passes, and what rustc writes

cargo 1.100.1 (`cargo build -v`): dev `-C debuginfo=2 -C split-debuginfo=unpacked` (the second on macOS only), release `-C strip=debuginfo`; with `debug = 1` or `"line-tables-only"` in the profile the same with these; `debug = 0` nothing.

- Linux, FreeBSD: rustc's program has `.debug_*` in itself. macOS: rustc leaves the lines in the `.o` files (or packs them in a `.dSYM`), and the program only names these; std follows the names. But std, lldb and `codesign` also take a
  segment `__DWARF` in the program itself, which is what we write: that was tried first.
- `-C debuginfo=line-tables-only` and `1`: files, lines and inlined fns, no variables. Names are then short (`f`); ours are whole always. `line-directives-only`: rustc's backtraces show names and no lines; so do ours.
- Without `-g` rustc's backtraces still tell the lines of std's own frames, as its std has them. Ours do not: that would be paid by all.
- `-C strip=debuginfo` takes the lines away and leaves the names, `strip=symbols` both.

## Lines (done, only with `-g`)

With `RUST_BACKTRACE=1` a program tells the same fns, files, lines and columns as one of rustc: tests/realstd/backtrace_lines.rs has the text of both compared, for 28 panics.

- Notes. A body has `Ir::lines`: from instruction i on the code is from this file, line and column, and in this callee; and `Ir::into`: the callees that were taken in, each with its type arguments, where it was called, and in which other one.
  `Fx` notes each statement, each call, each check that may panic, and the end of a scope for what is dropped there. `inline.rs`, `flat.rs` and `coro.rs` carry the notes along.
- Rows. `cg.rs` makes rows of them (`lines::Lines`): place in the code instead of instruction. What is made without a body gets its row there: glue that drops a value, calls of the panic routine.
- Tables. `lines::tables` writes them when the program is linked, all threads at once: `.debug_abbrev`, `.debug_info`, `.debug_line`, DWARF 4 (whose line table has the file names in itself). One unit for the program; an entry for each fn, in it one for each
  stretch of code of a callee that was taken in. Numbers of files and names go by the order in the program, so the bytes do not depend on the number of threads. Variables and types would be more entries within those of the fns.
- std. An image has the notes of its bodies in a list of its own, which only a program with `-g` looks at, and the rows of its code. The code is the same with and without.
- Macros, as in rustc (`walk_chain_collapsed`): code of a macro of another crate, or of one that is built in, is at the outermost call; that of a macro of the same crate is where the macro has it. For this `G::sources` keeps for each token that a macro wrote where it was written,
  only with `-g`. The place that a panic tells is always the outermost call; so there are two rules.
- What rustc has fns for and we do not is told as if it was there (`lines::Known`): `drop_glue` of each type whose glue we skip; `FnOnce::call_once` and the like for a fn that a generic one was given; `panic_bounds_check`, `panic_const_add_overflow` and so on for checks; our code
  behind the panic routine is `panic_fmt`. What only we have, in our part of core, shows as its caller.
- Differences that are left: the glue of a struct jumps to that of its last field, so its own frame is missing when that panics; a value that was moved in part has no glue; before edition 2021 `panic!("text")` goes through `panic_fmt` here and `begin_panic` there;
  a closure that a vtable has itself is without the frame `{shim:vtable#0}`; frames of std that rustc's optimised std has lost are there.
- Open: with `-C panic=abort` a program has no tables to walk the stack by, so its backtraces are empty. rustc makes the tables all the same (`default_uwtable`, on Linux and macOS).

wasm has no lines: std cannot walk the stack there.

Cost, in instructions at `-j 1`, PGO builds, against merge-next76 (k100, m1, r100, r1m; n100 only for the first number):

| | without `-g` | with `-g` |
|---|---|---|
| debug builds | -0.25 to +0.14 % | +38 to +84 % |
| `-O` | -0.8 to -0.65 % | +24 to +52 % |
| program | same size | 2.1 to 4 times as large, with the names |
| image of std | about 15 MB more | |

Plain builds show +0.25 % for debug builds without `-g`. A part of that is not for lines: an expression in parentheses is told at its `(`, as in rustc, for which each place that may panic looks at one more token.

Not planned here: `split-debuginfo` (accepted, and nothing to do for it). Later: variables and types.
