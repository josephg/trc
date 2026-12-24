# Names and lines for backtraces and debuggers

## Names (done)

Every program for macOS, Linux and FreeBSD has a symbol table: `core/src/symbols.rs`, written by `macho.rs` and `elf.rs`. `-C strip=symbols` leaves it out.

- Who reads it: std for `RUST_BACKTRACE=1` and `Backtrace`, gdb, lldb, perf, nm. std opens the program's own file with the crates gimli, object and addr2line,
  which are now in our image of std as in rustc's.
- Form: Mach-O `LC_SYMTAB` with its table in `__LINKEDIT` before the signature; ELF `.symtab` and `.strtab` behind all that is loaded, and section headers for them.
  Nothing of it is loaded when the program runs.
- Names are plain, not mangled: `<bt::S>::method::<u8>`. std prints a name that it cannot demangle as it is. They end after about 200 bytes. A `Trait::Item` of a parameter keeps the parameter's name.
- Made at link time, in shares of 256 fns by all threads. wasm has none: std cannot walk the stack there.

Cost at `-j1` (simbox, x86-64), without and with the table:

| program | M instructions | bytes |
|---|---|---|
| hello, real std | 6.8, 10.0 | 910 K, 1043 K |
| r100, own core | 638, 654 | 1.83 M, 2.77 M |
| n100, own core | 1243, 1297 | 5.7 M, 8.8 M |

gimli itself costs each program with the real std 2.1 M instructions and about 600 KB, with and without the table: the panic hook refers to it.
If that is too much for small programs: keep the names of the fns of the image in the image, and copy them.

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
