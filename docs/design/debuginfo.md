# Names and lines for backtraces and debuggers

## Names (done)

`-g`, `-C debuginfo=1|2` or `-C strip=none` give a program for macOS, Linux or FreeBSD a symbol table: `core/src/symbols.rs`, written by `macho.rs` and `elf.rs`. `-C strip=symbols` wins over all.
rustc's programs have one unless they are stripped; ours only if somebody asks, as cargo does for its dev profile. Who does not ask does not pay: such a program has nothing that reads symbols either.
The image of std has `backtrace_rs::symbolize::gimli::resolve`, the one way to that, `gimli::Symbol::name` and the `fmt` of `SymbolName`, which lead to rustc-demangle (74 KB), marked with `pre::NAMES`, and the linker takes in their place a fn that does nothing. A backtrace then says `<unknown>`, as that of a stripped program of rustc.

- Who reads it: std for `RUST_BACKTRACE=1` and `Backtrace`, gdb, lldb, perf, nm. std opens the program's own file with the crates gimli, object and addr2line,
  which are now in our image of std as in rustc's.
- Form: Mach-O `LC_SYMTAB` with its table in `__LINKEDIT` before the signature; ELF `.symtab` and `.strtab` behind all that is loaded, and section headers for them.
  Nothing of it is loaded when the program runs.
- Names are plain, not mangled: `<bt::S>::method::<u8>`. std prints a name that it cannot demangle as it is. They end after about 200 bytes. A `Trait::Item` of a parameter keeps the parameter's name.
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

## Lines (next, only with `-g`)

- What is written: DWARF 4, as its line table has the file names in itself. `.debug_abbrev`; `.debug_info` with one unit for each crate (name, directory, where its line table is) and no fns, whose names
  addr2line then takes from the symbol table; `.debug_line`. ELF: three more sections. macOS: a segment `__DWARF` before `__LINKEDIT`, which std looks for in the program itself, so that no `.dSYM` is needed;
  whether lldb and `codesign` take it is the first thing to try.
- When it is made: `Fx` notes the token of each statement and each call in `Body::at`, where today only what can panic is noted (`At`, a new kind). `inline.rs` already keeps these notes with their instructions.
  `cg.rs` adds a row (place in the code, token) to a list of its worker where such an instruction begins. The linker turns tokens into lines and the rows into the table, each batch a sequence of its own, in parallel.
- Code that was inlined tells the line where it was written, but not the fn that it is in now: that needs entries for fns, which come with variables.
- std: its image has no rows, so its fns have names without lines. With rows the image would grow for all.
- Cost without `-g`: one test for each statement. With it, not measured: a row takes 2 to 4 bytes, and there is about one for every three to five instructions; the guess is 5 to 10 % of the time.

Not planned here: variables, types, `split-debuginfo`.
