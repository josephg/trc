# Names and lines for backtraces and debuggers

## Names (done)

`-g`, `-C debuginfo=1|2` or `-C strip=none` give a program for macOS, Linux or FreeBSD a symbol table: `core/src/symbols.rs`, written by `macho.rs` and `elf.rs`. `-C strip=symbols` wins over all.
rustc's programs have one unless they are stripped; ours only if somebody asks, as cargo does for its dev profile. Who does not ask does not pay: such a program has nothing that reads symbols either.
The image of std has `backtrace_rs::symbolize::gimli::resolve`, the one way to that, marked with `pre::NAMES`, and the linker takes in its place a fn that does nothing. A backtrace then says `<unknown>`, as that of a stripped program of rustc.

- Who reads it: std for `RUST_BACKTRACE=1` and `Backtrace`, gdb, lldb, perf, nm. std opens the program's own file with the crates gimli, object and addr2line,
  which are now in our image of std as in rustc's.
- Form: Mach-O `LC_SYMTAB` with its table in `__LINKEDIT` before the signature; ELF `.symtab` and `.strtab` behind all that is loaded, and section headers for them.
  Nothing of it is loaded when the program runs.
- Names are plain, not mangled: `<bt::S>::method::<u8>`. std prints a name that it cannot demangle as it is. They end after about 200 bytes. A `Trait::Item` of a parameter keeps the parameter's name.
- Made at link time and written straight into the file, in shares of 128 pieces of code by all threads. wasm has none: std cannot walk the stack there.

Cost (`tools/creep.sh`, x86-64, own core), against the same compiler without any of this:

| program | M instructions, `-j1` | ms, `-j1` | ms, `-j8` |
|---|---|---|---|
| r100 | 394, 408 | 55.2, 57.7 | 13.4, 14.6 |
| r1m | 4007, 4162 | 591, 623 | 123, 133 |
| n100 | 863, 908 | 162, 167 | 39.6, 41.4 |

The files grow by half: r100 1.83 to 2.77 MB, n100 5.7 to 8.8 MB, hello with the real std 910 to 1043 KB.

@@COST@@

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
