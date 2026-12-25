# Proc macros

A design, nothing is built. **[M]** measured (Mac laptop under load, 23 Dec 2026, medians; Linux: leaf), **[E]** estimated.

## Who needs them
| [M] `cargo tree`, normal and build dependencies | trees | reach a proc macro | of these with `syn` |
|---|---|---|---|
| `tests/realtrees.txt` (2 to 6 crates), without default features, as the test builds them | 278 | **43 (15%)**, in 33 of them the macro crate itself is the root | 38 |
| the same with default features | 277 | 53 | 47 |
| all crates of the registry here, any size, default features | 798 | 229 (29%) | 208 |
| of those, more than 6 crates | 266 | **180 (68%)** | |

So the small trees hardly wait for them: only 10 of the 278 *use* one, and the other 235 stop at the library. The larger trees do. The most frequent: `serde_derive`, `thiserror-impl`, `zerocopy-derive`, `rustversion`, `displaydoc`, `yoke-derive`.
Of 104 versions of macro crates here 87 depend on `syn` directly. 21 name files, the environment or processes in their code: a sandbox must allow reading files and variables.

## Decision
1. **A macro crate becomes a program of its own**, made for the host by derust with its own linker, not a dynamic library.
2. **One child process per macro crate**, started when the command line names it, before the source is read; it serves all calls of that compilation and ends with it.
3. **`proc_macro` is a crate of ours with rustc's public interface. A `TokenStream` in it is our token array**; no calls back into the compiler while a macro runs, except for the rare ones below.
4. The same protocol is spoken by a **small host program that loads rustc's dylibs**: a tool for tests only, but it lets us work on real trees with derives long before we compile `syn`, and says later whether our `syn` gives what rustc's does.
5. The same program as wasm, run in a sandbox, is a second backend behind the same protocol. Later.

## The ways
| Way | Start, per macro crate and compilation | Per call, on top of the macro's own work | For | Against |
|---|---|---|---|---|
| **Child process, pipe** | Linux 0.35 ms, Mac 1.8 to 3 ms [M: spawn and exit of an empty program of ours]; at the same time as reading the source | 10 to 20 us for a round trip of 4 to 32 KB [M] | A panic, `abort`, stack overflow, endless loop or `exit` ends the child and becomes an error. Needs no unwinding, no dylibs. `static`s of macros do not meet our threads | Mac start |
| Loaded into the compiler | first `dlopen` 0.7 to 2.3 ms on the Mac (its signature is checked), then 23 us [M] | none | fastest per call | Needs dylibs from our linkers with their own runtime, and unwinding, as a panic must not end the compiler. A crash ends the compilation. Impossible in a wasm-hosted compiler |
| wasm, own interpreter | translate the module: ms for a macro crate with `syn` (2 to 3 MB) [E] | 10 to 50 times the macro's own time [E]: 0.4 ms becomes 4 to 20 ms | real sandbox, same everywhere, reproducible | An engine to write, or a large dependency |
| wasm, host's engine (compiler in a browser) | engine's compile time, cached | copy in and out | the only way there | No threads or shared memory taken for granted; files through the host |
| rustc's dylib and rustc's bridge | as "loaded" | several calls back per token group | works today | Bridge changes with each version of rustc; needs a rustc. Tests only |

**What a call costs in rustc** [M], `Serialize` and `Deserialize` for 1,000 structs of six fields, 2,000 calls, per call: 50 tokens in, 1,280 out (5 KB of text).

| | macro crate optimised | not optimised (cargo's default) |
|---|---|---|
| the macro's own work (`syn`, `quote`) | 0.16 ms | 0.4 to 0.55 ms |
| calls back over the bridge | 0.18 to 0.23 ms | 0.19 to 0.27 ms |
| rest of expansion in rustc: call, parsing the result | 0.35 ms | 0.35 ms |

The bridge costs more than the macro's work if that is optimised, and we do without it. Of rustc's 0.35 ms we need the time to copy 1,280 tokens; reading them happens as for all code. So 1,000 such structs would cost us about 0.8 s of macro time on one core at our present quality of code,
against 1.5 s in rustc; with 8 children at once (below) 0.1 s. That is still more than all else in such a crate, by far: `r1m`, 50 MB, takes 67 ms. **What makes derives fast is the speed of our code for `syn`**: inlining, then optimisation of macro crates only.

**Compiling the macro crates**: `syn`, `quote`, `proc-macro2`, `serde_derive` are 68,000 lines, 2.2 MB, half of `r100` in bytes: under 10 ms at `-j 8` [E: from `r100`; generics of the library come on top]. rustc needs seconds. So nothing need be cached.

**More than one call at a time.** Most of our expansion happens in several workers. rustc promises nothing about the order of calls or shared state, but macros with a counter in a `static` exist. Derives of items are independent in practice: the worker that comes to one sends it to a free child of
that crate, and starts another if all are busy, up to `-j`. Order of output does not depend on that. `-j 1` has one child. A crate that keeps state (a list, or found by an attribute) gets one child and calls in the order of the source.

## The protocol
A frame is a header and arrays of `u32`; both sides map them, nobody parses. All in one write, one read.

**In:** which macro (name, kind: derive, attribute, bang), one or two token arrays, their positions, the text of the names and literals that occur.
- *Tokens* are ours as they are: kind and payload in one word, brackets with the distance to their partner. `TokenStream` is a range of such an array, so clone, walking and `Group::stream` copy nothing, and `into_iter` over 50 tokens makes no calls.
- *Names* are numbers of our table; the frame has a list "number, text" of those that occur, in the order of first use, and the tokens carry its indices. The child keeps the list from call to call, so that `Serialize`, `self`, `fn` are sent once.
- *Literals*: our tokens hold values, but `Literal::to_string` must say `0xFF_u8`. The text comes from the source, by position. Strings are interned with their text already.
- *Positions*: a `Span` is a `u32`, the position of the token, or one of `call_site`, `mixed_site`, `def_site`. Line, column, file and `source_text` come from the compiler by a request, as mostly errors ask for them [E; not counted].

**Out:** a token array with the child's own list of new names and literals (text; interned and lexed on our side once each), and for each token its `Span`.
- That goes into an expansion as macros by example write one: tokens at positions from `x0` on, `side` holds for each token its place in the source or a context. `call_site` is "from the caller", `mixed_site` is a context like that of a `macro_rules!`. Nothing in `Fx` or `collect` need know that a proc macro wrote it.
- It is one copy with a renumbering of names: about 1 ns per token as when we transcribe, 1 to 3 us per call [E].

**Three places where our tokens are not rustc's:**
1. *Punctuation*: `>>=` is one token of ours, for the macro it is `>`, `>`, `=` with `Joint`, `Joint`, `Alone`. The iterator takes it apart; the writer on the way back joins what is `Joint` and a token of ours. Between two `Punct`s in our array "joint" is a bit in the array of positions.
2. *Lifetimes* are `'` (`Joint`) and a name; doc comments are already attributes with us; `-1` as a `Literal` becomes two tokens in invisible brackets.
3. *Invisible brackets* (`$x:expr` handed to a derive or attribute) are our `NTO` and `NTC`: `Group` with `Delimiter::None`, whose use is already in the parser.

**Requests while a macro runs**: `env::var` and file reads that must be noted (`tracked`), text of a position, `Diagnostic`s (unstable), `expand_expr` (unstable, left out). Same pipe, rare.
**Parsing text**: `TokenStream::from_str` and `Literal::from_str` need our lexer in the child: `lex.rs` compiled into our `proc_macro` crate, which has few ties to the rest (its names table). `quote!` without `syn` does not need it; `paste`, `strum` and `clap_derive` do.
**Failure**: the child writes a panic's text into a frame and exits; we say "proc macro panicked", start a new child for the next call, and go on to report more. Time limit as for constants. `compile_error!` in the output needs nothing.

## As built: step 1
`core/src/pm.rs` (the compiler's side), `core/src/lib/proc_macro.rs` (the crate that macros use, with the child's loop), `tests/procmac.py`, `tools/pmfuzz.py`. Where it differs from the text above:

- **Names first, program later.** A macro crate holds a table as text, on a multiple of 16 bytes: `derive Name helpers..`, `attribute name`, `bang name`. The compiler reads it from the file, so `use`, globs, re-exports and images know every macro without a process; the child starts at the first call. A crate that is named and not used costs a read of its file.
- **One child per macro crate**, calls one after the other. Several children are step 5.
- **Each call is made once, in the order in which rustc makes them**, whatever `-j`: macros count, make unique names and read files. rustc has one queue for the whole crate, items and bodies alike, from the start of the source on and depth first (all derives of an item, each with the calls in what it makes, then those in the item); a call whose macro is not known goes to a list, which is gone through from its end once imports have been resolved anew. `core/src/order.rs` does the same with a walk over the tokens, on one thread, in the rounds of `collect`. It expands only macros that may lead to a foreign one, going by names. Programs without foreign macros never come there.
- **Everybody else only looks answers up**, by the token that the call is at and the macro (`X::place`: for a token in an expansion, which call made that and how far from its start; so two expansions of one `macro_rules!` have two answers). Bodies are read more than once, and by any thread. A call that the walk has not seen is an error ("unsupported: a call of the foreign macro .. here"), never a second call.
- **Words of their own** and not our tokens: one per name, literal, bracket and character of punctuation. Our kinds of tokens can change without the macros being compiled anew.
- **Lexing by request**: `from_str` sends the text to the compiler; `lex.rs` is not in the child.
- **Invisible brackets** that a macro made count for nothing in what it returns, as with rustc; those of `$x:expr` stay as long as nobody takes the group out of its stream.
- **Nothing in a frame is trusted**: lengths, numbers of texts and spans, partners of brackets, and each name and literal are checked. An answer has 60 s (`DERUST_MACRO_SECONDS`) and at most 64 MB of text and 32 M words. A child is stopped and waited for when the compiler ends, also with an error; if the compiler itself is killed, the child sees within a second that it has another parent and ends.
- `DERUST_MACRO_HOST` names the program of step 2: it is started in place of a `.so` or `.dylib`.

Not there: `def_site` is `mixed_site`; `located_at` and `resolved_at` keep only what decides names; an attribute macro that is imported under the name of a builtin attribute is taken for that (rustc: E0659; for `test`, which rustc does call, the item goes away without `--test` in any case); `r#` before a name that is no keyword is lost in what a macro returns.

Measured on simbox (Ryzen 5800X, 23 Dec 2026, medians of 12; `SUBT=1` prints the split): 1,000 structs with `Serialize` of the real `serde_derive`, compiled by rustc -O against our `proc_macro`.

| | whole | in the macros | pipe, encoding, checking | walk | all else |
|---|---|---|---|---|---|
| `-j 1` | 113 ms | 65 | 17 | 5 | 25 |
| `-j 8` | 103 ms | 65 | 17 | 5 | 16 |
| eight compilers at once, each an eighth of the structs | 35 ms | | | | |

A call of a macro that does nothing costs 10 µs. So with `-j 8` the compiler mostly waits for macros, as rustc does. Two ways to change that, neither built:

1. **Overlap, for every macro crate**, order untouched: the walk with its child gets a thread of its own, while the others do what does not depend on answers yet (bodies outside of what waits, other files, the answers that are there). Here at most the 38 ms that are not in macros, so about 70 ms instead of 103; a gain only for crates with much code besides, and `collect` would have to go on with holes in it for longer.
2. **Several children, only for macro crates without state**: 35 ms here. Once derust compiles macro crates (step 3) it knows which statics a crate and its dependencies have; with none that can change, order cannot be seen, except through files, the environment and the time. Before that no list by name: `syn`, `quote` and `proc-macro2` have statics of their own.

Recommended: the second, with step 3; the first only if a real crate shows a need. `syn` 2.0.119, `quote` and `proc-macro2` compile unchanged against our `proc_macro` (by rustc), and `Serialize` of `serde_derive` 1.0.228 gives a program with the same output as rustc's.

## As built: step 2
`tools/macrohost.rs` loads a macro crate as rustc made it (`dlopen`) and is rustc's side of `proc_macro::bridge` for it. Our `proc_macro` is a module in it and does everything else: rustc's `Server` is a page of conversions, so the frames, the checks and what tokens mean are the same as for programs. `tests/procmac.py` builds it and runs every case through it as well.

- For tests alone. The interface is not stable (hence `RUSTC_BOOTSTRAP` when it is built), and it refuses a file that was not made by the very rustc that built it.
- The functions are behind a symbol, their names and helper attributes only in rustc's metadata. The host reads just those records, and checks them against the number of functions and the list of distances behind them. If that does not fit, it says so and stops.
- By hand: `DERUST_MACRO_HOST=macrohost tools/realcrates.py COMPILER --trees`. Without it derust takes no dylib, and cargo projects with macros from rustc do not build.

## As built: step 3
`--crate-type proc-macro`: a program on the real `proc_macro` crate, unchanged. The images of `getopts`, `test`, `rustc_literal_escaper`, `proc_macro` and `derust_macros` are made next to that of std when a program first needs them (`realstd::more`): `test` with `--test`, `derust_macros` for crates of macros, and what is named by `extern crate` or `--extern NAME` in another go. Those of `proc_macro` and `derust_macros` hold optimised code, as that of std does: 60 to 75 % of the time in the derives of serde and clap was the bridge and its two sides, compiled without optimisation in each crate of macros.

`derust_macros` is ours: `lib/proc_macro.rs` (frames, tokens, the loop) as a module, `lib/pm_server.rs` (rustc's side of `proc_macro::bridge`, shared with `tools/macrohost.rs`) and `lib/pm_main.rs`. The `main` that the compiler makes (`Fx::macros`) calls `derive(f, "Name")` and so on for each macro, then `serve`. The table that `pm.rs` looks for is a constant of the program. So calls go over the real bridge within the child; what that costs has not been measured yet.

Compiling such a crate of four macros takes 17 ms on the Mac, 13 of them for instances of the library. `tests/procmac.py` runs all cases this way, too.

## What the library must have
In order, by what is named in the code of the four crates (lines of 2.0.117 and its companions), without comments:

| Crate | Lines | Needs of `alloc` and `std` |
|---|---|---|
| `proc_macro` (ours) | 1,500 [E] | `Vec`, `String`, `Rc`, `Display`, `Extend`, `FromIterator`, `FromStr`; reading and writing two file descriptors |
| `quote` | 2,700 | iterators, `Cow`, `String`, `format_args!`; almost only macros by example |
| `proc-macro2` | 6,000 | `Vec`, `String`, `Rc`, `RefCell`, `format!`, 17 `Display` and 21 `Debug` by hand; `BTreeMap`, `thread_local!`, `Once`, `CStr`, `PathBuf`; `catch_unwind` only to ask whether the compiler is there, never taken with `is_available` |
| `syn` | 50,000 | `Box`, `Vec`, `Rc`, `Cell`; 200 uses of `map`, `filter`, `collect`; `dyn` and closures; `Hash`, `Debug` (features that derives leave off); `thread::current().id()`; much `cfg`; `unsafe` casts in `buffer.rs` |
| `serde_derive`, `thiserror-impl` | 9,000 / 2,400 | the same, `BTreeSet`, `HashSet` (rarely), `format!`, `to_string` |

Not needed: threads, unwinding, async, `asm!`, networks. So the order is **fmt, Vec and String, Box and Rc, iterators with `collect`, str methods, BTreeMap, thread locals (one thread: a static), Hash**, which is the order of the measure `realcrates.py --lacks` anyway (fmt 111 crates, vec 79, string 61, str 48, boxed 44). Proc macros ask for nothing first
that the library work does not do already. `rustversion`, `paste`, `seq-macro` and the 126 helper crates of rustc's own tests (all but 4) do without `syn`, so `proc_macro` with fmt, Vec and String is a first goal of its own.

What `syn` needs of the language is not known yet: compiled alone it stops at the imports from `proc-macro2`, and that at `proc_macro`. (A `$` at the end of a macro's pattern was missing, now done.) With a `proc_macro` crate that has only signatures the list can be made, before the library is there.

## Steps
| | What | Needs | How we know |
|---|---|---|---|
| 1 | Frames, `side` for foreign tokens, `derive`, attribute and bang calls in `collect` and `fxmac`; helper attributes of derives; `--extern` names macro crates | nothing | a child in rustc's Rust with our `proc_macro` |
| 2 | Host program for rustc's dylibs (`tools/`, needs the installed rustc's `proc_macro::bridge`, unstable) | 1 | trees with `serde_derive` and `thiserror`; expansions equal to `rustc -Zunpretty=expanded`; time per call |
| 3 | `--crate-type proc-macro` with derust, our `proc_macro` crate, runtime loop | Vec, String, fmt | helper crates of `tests/ui/proc-macro`, `rustversion`, `paste` |
| 4 | `quote`, `proc-macro2`, `syn`, `serde_derive` by derust | rest of the table | the same calls through both hosts, bytes compared |
| 5 | several children, new measure, then optimising macro crates | 4 | 1,000 structs with serde |
| 6 | wasm backend | 4 | the same tests |

Steps 1 and 2 can be done now, and give most of what users see as long as they have a rustc. Cargo needs nothing: it asks for `--crate-type proc-macro` and hands the file that comes out to `--extern`; that may be a program under the name of a dylib.

## Open questions
- Cross compilation: the macro crate is for the host, the library as well. The compiler has both libraries, as it is one binary for all targets; two libraries in one process are tried nowhere yet, but the macro crate is compiled by a run of its own.
- On the Mac 2 to 3 ms per macro crate is as much as a small crate takes. If that hurts: one child for all macro crates of a compilation, linked from their `.rlib`s once and kept by cargo's hash; or a resident process.
- `mixed_site` for items: a name that a proc macro writes with it is seen under its plain name, the same gap as with `macro` (macros.md).
- `r#a` in what a macro returns becomes `a`; seen only by `stringify!` and by rules that name one of them.
