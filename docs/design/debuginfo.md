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
- Tables. `lines::tables` writes them when the program is linked, all threads at once: `.debug_abbrev`, `.debug_info`, `.debug_line`, DWARF 4 (whose line table has the file names in itself). One unit for the program. Variables and types would be more entries.
- Small tables. A fn has an entry in `.debug_info` only if something was taken in, and in it one for each stretch of code of a callee. Its name is not repeated: ELF has `.debug_str` at the same bytes as `.strtab`; on macOS the entry has it itself. Of the others std, addr2line and
  the debuggers take the name from the symbol table. `.debug_line` has one sequence for each share of 128 pieces of code, where the last row of a fn is where the next one begins. The number of a file has two bytes always; the last number stands for all files beyond 16383.
- Sections. A program with a symbol table has section headers for all that is loaded too (`.interp`, `.dynsym`, `.got`, `.eh_frame` and so on): without them `strip` throws those parts away and the program does not start, and gdb cannot walk the stack. tests/strip.sh.
- Positions. With `-g` the lexer keeps where each token is, so that nothing has to be read again to find lines. Without `-g` it does not.
- std. An image has the notes of its bodies in a list of its own, which only a program with `-g` looks at, and for its code the tables, ready but for addresses and the numbers of files and callees (`lines::Ready`): the linker copies and patches them.
  The code is the same with and without.
- The same bytes always. Numbers of files and callees go by their first use in the program: an image does not have its fns in the same order each time it is made. `tools/sameimage.py` compares programs made with images made with 1, 3 and 8 threads, `tools/imagefuzz.py` with as many images as there is time for.
- Macros, as in rustc (`walk_chain_collapsed`): code of a macro of another crate, or of one that is built in, is at the outermost call; that of a macro of the same crate is where the macro has it. For this `G::sources` keeps for each token that a macro wrote where it was written,
  only with `-g`. The place that a panic tells is always the outermost call; so there are two rules.
- What rustc has fns for and we do not is told as if it was there (`lines::Known`): `drop_glue` of each type whose glue we skip; `FnOnce::call_once` and the like for a fn that a generic one was given; `panic_bounds_check`, `panic_const_add_overflow` and so on for checks; our code
  behind the panic routine is `panic_fmt`. What only we have, in our part of core, shows as its caller.
- Differences that are left: the glue of a struct jumps to that of its last field, so its own frame is missing when that panics; a value that was moved in part has no glue; before edition 2021 `panic!("text")` goes through `panic_fmt` here and `begin_panic` there;
  a closure that a vtable has itself is without the frame `{shim:vtable#0}`; frames of std that rustc's optimised std has lost are there.
- With `-C panic=abort` a program has the tables to walk the stack by, if anything in it panics, but nothing to do in a frame (`Order::walk`). rustc has them too, on macOS only with `-g`.

wasm has no lines: std cannot walk the stack there.

Cost, in instructions at `-j 1`, PGO builds, against merge-next76 (k100, m1, r100, r1m; n100 only for the first number):

| | without `-g` | with `-g` |
|---|---|---|
| debug builds | -0.25 to +0.14 % | +38 to +84 % |
| `-O` | -0.8 to -0.65 % | +24 to +52 % |
| program | same size | 2.1 to 4 times as large, with the names |
| image of std | about 15 MB more | |

Plain builds show +0.25 % for debug builds without `-g`. A part of that is not for lines: an expression in parentheses is told at its `(`, as in rustc, for which each place that may panic looks at one more token.

## Variables, parameters and types (design, nothing built)

Wanted: `p x`, `info args`, `info locals`, `bt` with arguments, `ptype`, in gdb and lldb, and `Vec`, `String`, `Option` and `HashMap` shown as what they hold. Rules: nothing of it costs without `-g`, nor with `debuginfo=1` or `line-tables-only`;
with `debuginfo=2` the time to compile counts before the size of the file. **cargo's dev profile passes `debuginfo=2`**, so this is what most people's every build pays, not only that of those who debug.

### What rustc writes, and who needs it

[Counted] rustc (stable, on leaf), a program of 10 lines with a `HashMap`, a `Vec`, three enums and a closure: 47,195 `inlined_subroutine`, 16,060 `subprogram`, 3594 `namespace`, 2285 `formal_parameter`, 903 `variable`, 527 `lexical_block`,
341 `structure_type`, 1154 `template_type_param`. Of `.debug_*` it has 1.2 MB `info`, 2 MB `str`, 0.5 MB each of `line` and `ranges`, and only 2.4 KB of `loc`: in a debug build each variable has one place in the frame. Its std has lines only, no variables; those of generic
fns of std are there, as they are compiled in the program.

| what | who needs it | we |
|---|---|---|
| parameters, variables, blocks, places | all of the above | write |
| base types, pointers, structs, tuples, arrays, unions, fns | `p`, `ptype`, the printers | write |
| `variant_part` with `discr` and `discr_value` | gdb and lldb know enums by it; the printers look for fields in the variant | write |
| names of types whole and exact: `alloc::vec::Vec<i32, alloc::alloc::Global>`, `&str`, `&[T]`, `(u8, f32)`, fields `__0`, `data_ptr`, `length`, `pointer`, `vtable` | `rust_types.py` finds `Vec` by a pattern for the name, `gdb_providers.py` goes by names of fields | write; `symbols::Writer` has nearly all of it |
| `template_type_param` | the printers of `Vec`, `HashMap` and `Rc` ask for argument 0 (`template_argument(0)`) | write |
| `namespace` | `break sum` without the path; short names inside of a module | names are whole; an alias per module can come later |
| `.debug_gdb_scripts` with `gdb_load_rust_pretty_printers.py` | gdb loads the printers by itself (with rust-gdb, which knows the folder) | write, 34 bytes |
| `accessibility`, `alignment`, `decl_file`, `decl_line` of types, `linkage_name`, `.debug_aranges`, `ranges`, methods as members | nobody of these | leave out |

Printers: none of our own. Since the library is the real one with the real layout rules in it, those of rustc fit if names and fields are the same: `rust-gdb` and `rust-lldb` of an installed toolchain work with our programs, and we can ship the same six Python files (MIT/Apache) beside the compiler.
Our layouts differ from rustc's in the order of fields, which DWARF tells, so nothing depends on that.

### Where a variable lives

Simpler for us than for LLVM, for two reasons.

- Each name is a local of the body. `Fx::push_var` is the one place where all of them come by, with name, type and `V`: `Var(l)`, or a part of the local `l` in memory. A constant has one too (`let c = 5` is `SET l2 = 5`).
- `cg.rs` gives a local one home for its whole life (`homes`): a register or a place in the frame. It never moves. So there is one place for each variable, not a list that must be noted at each move.

What ends early is the register: `homes` gives it to another local after the last use, though the name lives on up to the end of its block. But the value is still in it until something else is written there. So the place holds **from the first instruction that sets it up to the first that puts something
else into this register, at most to the end of its block**. That costs no code and no register: `act[r]` knows it when the next local gets `r` (its `start`); for registers that calls destroy, the first call. Behind that it is `<optimized out>`. If that turns out to be a nuisance in debug builds, a named local can live
up to the end of its block with `debuginfo=2`; that would be the first time that `-g` changes code, so not at first.

- Frame. Places are said from the stack pointer (arm64 and x86-64 have no frame pointer): `DW_AT_frame_base` = `DW_OP_call_frame_cfa`, which the debugger computes from our unwind tables, and `DW_OP_fbreg n` with n = offset - size of the frame. A frame that is realigned has its base in `KEEPSP`: `DW_OP_bregN`.
- An aggregate passed by address, and a variable that is a reference to its place: `DW_OP_fbreg n, DW_OP_deref`.
- Fat values (`&str`, `&[T]`, `&dyn T`) are two locals, both named by `V::F`: `DW_OP_reg a, DW_OP_piece 8, DW_OP_reg b, DW_OP_piece 8`, or one place if they are a pair in the frame.
- What a closure caught is a field behind its environment: name the fields, as rustc does (`_ref__x`), and give each its own entry with `deref` and `plus_uconst`. In coroutines the same with the state; that last.
- Taken-in callees (`flat.rs`, `inline.rs`): a note names the callee it is in (`into`, as lines do), and its local goes through the same map as the instructions'. Variables of a callee hang below its `inlined_subroutine`.
- With `-O` a local that the optimiser took apart is gone. If it is a constant, it says so (`const_value`). The rest is `<optimized out>`, as often with rustc.

Notes: `Ir::vars`, one entry for each name: name, type, local, offset, kind (value, place, fat, parameter), first and last instruction, `into`: 28 bytes, written only with `debuginfo=2`. `cg.rs` makes an entry of places in the code of it at the end of a body: `homes`, `labpos`-like
positions of the first and last instruction, and the end of the register.

### Types

Numbered like callees now: each share of the linker phase meets types as numbers of its own, one merge gives them their numbers in the program, then all threads write the entries, each once, with places (`ref4`) that are known when the lengths are. From a type one comes to others (fields, pointee), which is a walk over the graph: serial it would be the one long piece.
So: one pass over the merged list finds what is missing, by waves in parallel, with a bit for each type; `G::layout`, `field_off` and `enc` have all the numbers already, also for types that nobody laid out (that is asked for here, and must not fail: `GENERIC`).

An enum: `structure_type` with `variant_part`; the tag or the niche as an artificial member with its integer type and offset, `discr_value` for each variant, none for the one that holds the others' values (`Some` of `Option<Box>`). Our `enc` tells which it is. A C-like enum is an `enumeration_type`.

Images: `lines::Ready` gets the entries of std's own code only if they have variables. rustc's have none. So std's fns in the image stay as they are, and only the types that the program's variables name are written: an empty `main` gets nothing. The largest saving of all, and nobody misses it.

### Stepping

`prologue_end` in `.debug_line` behind the pushes and the parameters' moves: a breakpoint on a fn stops where its arguments can be shown and the unwind table is right. One flag for each fn. Then `is_stmt` at the beginning of a statement only, or `next` stops several times in one line: to be looked at with rustc's tests.

### Split DWARF on Linux

- `off` (Linux default of rustc and cargo): in the program.
- `packed`: `PROGRAM.dwp`; `unpacked`: `.dwo`. We have one unit and no `.o`, so both are one file with the entries, types and names, while the program keeps a skeleton with an id, `.debug_line` and `.debug_addr` (DWARF 5: `DW_FORM_addrx`, `strx`). The same writer with other forms for addresses and strings; the second file is written by the same threads as the first.
- What it gives here: a smaller program, not a shorter link, since nothing is relocated anyway. On macOS the same is `PROGRAM.dSYM`. Hence it comes last.
- std's backtraces read only `line` and `info`: with `unpacked` they need our `inlined_subroutine`s, so these stay in the program (as with `-fsplit-dwarf-inlining`).

### Cost

[Counted] now, with lines and names: +38 to +84 % instructions with `-g` against without, debug builds.
[Estimated] for variables: a program has about one for each 6 to 10 instructions of `Ir`. A note about 30 instructions in `Fx`, 40 in `cg.rs`, an entry of 14 bytes about 100: some 170 for a variable, against 2000 to 3000 that the compiler spends for the code around it: +5 to 8 %. Types: n100 has some 6000 that a variable can reach, 1000 to 1500 instructions each: 1 %, in parallel.
File: 14 bytes for each variable, 60 to 150 for each type.
If it is more than 10 %: write nothing but the lines at first, and the rest when a debugger asks. Our output is the same bytes each time, so `derust --debug-file PROGRAM` can make the entries later from the same sources and options, which the program names; the sources must still be the same (a hash says so). A way out, not the plan.

### Order of building

1. Notes in `Fx`, places in `cg.rs`, base types, pointers and structs; `prologue_end`; gdb on x86-64: `info args`, `info locals`. Measure.
2. Enums, slices, `dyn`, unions, closures, the gdb section: the printers of rustc work.
3. `flat.rs` and `inline.rs`; lldb; arm64 with macOS.
4. Split DWARF. Coroutines.

Tests: `tests/debuginfo` of rustc 1.100.1 (167 programs, 139 with commands for gdb, 109 for lldb, and what these must print): a runner in tools/ for gdb and lldb on Linux, counted as the ui tests are; a few of our own in tests/; `llvm-dwarfdump --verify`; the same bytes for every `-j`; programs without `-g` unchanged by a byte.

## Also later

- **Frames** that are right within the pushes and pops too: ours describe a frame as it is in the body, enough for panics, backtraces and a debugger behind `prologue_end`, not for one that steps by instructions (`stepi`) or a profiler that stops anywhere.
- **Namespaces**, see above: every fn needs an entry then (1.7 MB in n100).
- **Start of the debugger.** gdb reads through all entries at first unless there is an index (`.debug_names`, `.gdb_index`). Only when there are many.
