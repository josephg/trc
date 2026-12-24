# Mini language specification

Mini is the first target of the derust compiler: a strict subset of Rust 2021, small enough for a full compiler in a few
thousand lines, but with the compile-time profile of ordinary Rust.

**The subset rule.** Every valid Mini program compiles with `rustc --edition 2021` and behaves identically (§9). Where
this document is silent, valid Mini means what Rust means. Where this document and rustc disagree about a program both
accept, this document is wrong.
- **Tier 0** (§1–§10): the whole non-generic language. Implement first.
- **Tier 1** (§11): generics, traits, closures, `Drop`, macros.
- §12: what is left out and why. §13: measured Rust statistics and the workload generator.
- Tests: `tests/run/*.rs` (Tier 0), `tests/run_tier1/*.rs`, `tests/panic/*.rs`.

"Error" means a compile error. "Unchecked" means rustc rejects it but Mini need not; compiling such a program has no
defined result, except that the compiler itself must not crash or hang.

## 0. Targets

derust must produce programs for all of these. A program accepted for one target means what `rustc --target` of the same name means.

| Target | Output | Pointer width | Compiler runs there | State |
|---|---|---|---|---|
| `aarch64-apple-darwin` | signed Mach-O executable | 64 | yes | works |
| `x86_64-unknown-linux-gnu` | ELF executable | 64 | yes | works for Mini; needs glibc 2.17 or later (docs/design/targets.md) |
| `x86_64-unknown-freebsd` | ELF executable | 64 | yes | works for Mini; tested on FreeBSD 15.1, meant for 12.0 or later (docs/design/targets.md, "FreeBSD") |
| `wasm32` (WASI preview 1 first, for testing; also plain `wasm32-unknown-unknown`) | wasm module | **32** | not asked for | works for Mini, with a small libc of ours for WASI |

- **One compiler binary contains all targets** and writes working programs for each of them, chosen at run time (`--target`), as Zig does.
  It needs nothing else on the host: no linker, assembler, SDK, sysroot, target libc or separately installed library per target.
- Every host can compile for every target. The default target is the host. For a given target the output is byte-identical on every host
  and for every `-j`.
- `usize`/`isize`, pointers, references, layouts, `size_of`, constant evaluation and overflow checks follow the target's pointer width.
  Wherever this document says that `usize` has 64 bits, read "on 64-bit targets".
- `cfg(target_arch, target_os, target_pointer_width, target_family, ..)` follow the target, never the host.
- Speed limits hold per target: a target must not slow down compiling for the others.

## 1. Program

A program is a tree of UTF-8 files (4.7); the one given to the compiler is the crate root module. It must contain `fn main()` with no parameters and no return type.
Of the standard library there is a small core with its prelude (docs/design/core.md); macros are in §11.6. IO and allocation go through `extern "C"` libc functions.
`extern "C"` fns, declared or defined (only free fns can be defined so), follow the C ABI of the target, with aggregates of any size. Fat pointers in the signature of one that is defined or called are errors. `"system"`, `"cdecl"`, `"sysv64"`, `"efiapi"` and their `-unwind` forms are called as C's, but fn pointers with different ones are different types.

What is written has the names that rustc gives (tests/names.py): without `-o` the program is `x` (`x.wasm`) for `x.rs`, a library `libx.rlib`, after the name of the crate if that is given (`--crate-name`, `#![crate_name]`), in the
directory of `--out-dir`, with `-C extra-filename` behind it. With several kinds of output, `--emit`, only the stem of what `-o` says counts. The source is never written over.

Declared fns, and with the real library `unsafe` ones with a body (`mut ap: ...` is a `VaList`), may be **variadic**, `fn printf(f: *const c_char, ...) -> c_int;`, and so may pointers to them, `unsafe extern "C" fn(*const c_char, ...) -> c_int`. Behind the parameters a call passes any number of integers of 32 or 64 bits, `char`s, `f64`s, enums like C's, thin pointers and references;
`f32`, `bool`, integers of 8 and 16 bits and fn items are errors as in rustc (E0617), which wants casts, not promotions. Unsupported, though valid: other types there (128 bits, aggregates), and
defining them (unstable in rustc).

```rust
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn main() {
    let msg = b"hi\n";
    for i in 0..msg.len() {
        unsafe { putchar(msg[i] as i32); }
    }
}
```

The only names known without declaration are the primitive types, `Clone`/`Copy` inside `derive`, the builtin methods
and constants of §6.6, and the path `core::mem::size_of`.

## 2. Lexical grammar

- **Whitespace**: as rustc: space, `\t`, `\r`, `\n`, and the Unicode characters of `Pattern_White_Space`. **Comments**: `//` to end of line; `/* */`, nesting. Doc comments
  (`///`, `//!`, `/** */`, `/*! */`) must be where an attribute may be and be followed by what they are about; in the arguments and rules of macros they are `#[doc = ".."]`.
- **Identifiers**: XID, compared in NFC; `r#name` for any but `crate self super Self _`. Names directly before `"`, `'` or `#` are reserved prefixes, but for those of literals.
- **Keywords** (never identifiers): `as async await break const continue crate dyn else enum extern false fn for if impl
  in let loop match mod move mut pub ref return Self self static struct super trait true type unsafe use where while`,
  and reserved: `abstract become box do final macro override priv try typeof unsized virtual yield`. With `forced_keywords`, from 2021 on, `k#fn` is the keyword; of another word it is something nothing can begin with, which is what the real core
  needs. Macros do not tell `k#type` from `type`, and rustc does. The feature must be named in the same file.
- **Lifetimes / labels**: `'` identifier, not followed by `'`. `'a'` is a char literal; `'a` is a lifetime.
- **Integer literals**: decimal, `0x`, `0o`, `0b`; `_` allowed between digits; optional suffix `i8 .. i128 isize u8 .. u128 usize`,
  and `f32 f64` for decimal ones. The value must fit in 128 unsigned bits.
- **Float literals**: `1.`, `1.5`, `1e9`, `1_0.5E-3_f32`; rounded to the nearest value, ties to even. `1..2`, `1.foo()` and `t.1.0` are read as rustc does.
- **Char** `'x'`: one Unicode scalar. **Byte** `b'x'`: ASCII, type `u8`.
- **String** `"…"`: type `&'static str`, UTF-8, may contain newlines. **Byte string** `b"…"`: ASCII source characters,
  type `&'static [u8; N]`.
- **Escapes**: `\n \r \t \\ \0 \' \"`; `\xHH` (≤ `7F` in char and string; any in byte forms); `\u{H…}` with 1–6 hex
  digits (char and string only). A `\` at the end of a line in a string skips all white space that follows. CR LF in a string is one LF; a bare CR is an error.
- **Raw strings** `r".."`, `r#".."#`, `br".."`. **C strings** `c".."`, `cr".."` are of type `&'static CStr`, with a 0 behind the text; they take the escapes of both, `\0` in them is an error.
- **Punctuation**, longest match first: `<<= >>= ..= && || == != <= >= += -= *= /= %= ^= &= |= << >> -> => :: .. + - * /
  % ^ & | ! = < > @ . , ; : # ( ) [ ] { }`. The parser splits `&&` where it expects `&`, and `>>`, `>=`, `>>=` where it
  expects a closing `>`.

## 3. Grammar

Notation: `x?` optional, `x*` repeated, `x,*` comma-separated with optional trailing comma. Upper-case names are tokens.
Productions tagged *[T1]* belong to Tier 1.

### 3.1 Items

```ebnf
Crate       = InnerAttr* Item*
InnerAttr   = "#" "!" "[" AttrBody "]"
OuterAttr   = "#" "[" AttrBody "]"              (* any balanced token sequence; see 4.5 *)
Vis         = "pub" ( "(" ( "crate" | "self" | "super" | "in" SimplePath ) ")" )?
Item        = OuterAttr* Vis? ( Mod | Use | Fn | Struct | Enum | Impl | Const | Static
                              | TypeAlias | ExternBlock | Trait[T1] )
Mod         = "mod" IDENT ( "{" InnerAttr* Item* "}" | ";" )       (* ";": from a file, 4.7 *)
Use         = "use" UseTree ";"
UseTree     = SimplePath ( "as" ( IDENT | "_"[T1] ) )?
            | ( SimplePath "::" )? ( "*" | "{" UseTree,* "}" )
SimplePath  = PathSeg ( "::" PathSeg )*
PathSeg     = IDENT | "crate" | "self" | "super"
Fn          = "unsafe"? ( "extern" STRING? )? "fn" IDENT Generics? "(" Params ")" ( "->" ( Type | "!" ) )? Where?[T1] Block
Params      = ( SelfParam ( "," Param )* ","? )? | Param,*
SelfParam   = "mut"? "self" | "&" LIFETIME? "mut"? "self"
Param       = PatNoAlt ":" Type
Struct      = "struct" IDENT Generics? ( "{" ( OuterAttr* Vis? IDENT ":" Type ),* "}"
                                       | "(" ( OuterAttr* Vis? Type ),* ")" ";" | ";" )
Enum        = "enum" IDENT Generics? "{" Variant,* "}"
Variant     = OuterAttr* IDENT ( "(" Type,* ")" | "{" ( IDENT ":" Type ),* "}" )? ( "=" Expr )?
Impl        = "impl" Generics? Type "{" ( OuterAttr* Vis? ( Fn | Const ) )* "}"
Const       = "const" IDENT ":" Type "=" Expr ";"
Static      = "static" "mut"? IDENT ":" Type "=" Expr ";"
TypeAlias   = "type" IDENT Generics? "=" Type ";"
ExternBlock = "unsafe"? "extern" STRING? "{" ( ExternFn | ExternStatic )* "}"    // after `unsafe extern`, `safe` or `unsafe` may stand before `fn` and `static`
ExternStatic = "static" "mut"? IDENT ":" Type ";"
ExternFn    = OuterAttr* Vis? "fn" IDENT "(" ( ( IDENT | "_" ) ":" Type ),* ")" ( "->" ( Type | "!" ) )? ";"
Generics    = "<" LIFETIME,* ">"                (* Tier 0: lifetimes only; extended in 11.1 *)
```

`Fn` and `Const` in an `Impl` are the associated forms; only an associated `Fn` may have a `SelfParam`. The impl type
must resolve to a struct or enum.

### 3.2 Types

```ebnf
Type      = TypePath
          | "&" LIFETIME? "mut"? Type
          | "*" ( "const" | "mut" ) Type
          | "[" Type ";" Expr "]"               (* length: constant expression of type usize *)
          | "[" Type "]"                        (* only directly behind "&" or "&mut" *)
          | "str"                               (* only directly behind "&" *)
          | "(" ")" | "(" Type ")" | "(" Type "," Type,* ")"
TypePath  = ( PathSeg | "Self" ) GenericArgs? ( "::" PathSeg GenericArgs? )*
GenericArgs = "<" LIFETIME,* ">"                (* extended in 11.1 *)
```

`str` is lexically an identifier. Lifetimes are parsed and discarded everywhere (after bodies and headers are read, `life.rs` checks their names). They exist because rustc requires them,
for example on `fn pick<'a>(a: &'a T, b: &'a T) -> &'a T` and `struct P<'a> { s: &'a str }`.

### 3.3 Patterns

```ebnf
Pattern   = "|"? PatNoAlt ( "|" PatNoAlt )*
PatNoAlt  = "_"
          | LitPat
          | RangeEnd ( "..=" | ".." ) RangeEnd | RangeEnd ".." | ( "..=" | ".." ) RangeEnd
          | "[" PatList "]"                      (* an element `X..` needs parentheses *)
          | "ref"? "mut"? IDENT ( "@" PatNoAlt )?
          | PathExpr                            (* const, unit struct or unit variant *)
          | PathExpr "(" PatList ")"
          | PathExpr "{" ( FieldPat ( "," FieldPat )* ( "," ".."? )? | ".."? ) "}"
          | "(" PatList ")"                     (* one Pattern without a comma = parentheses *)
          | ( "&" | "&&" ) "mut"? PatNoAlt      (* operand may not be a bare range *)
PatList   = ( Elem ( "," Elem )* ","? )?       (* one ".." at most *)
Elem      = Pattern | ".." | "ref"? "mut"? IDENT "@" ".."      (* the last form only in "[ ]" *)
FieldPat  = IDENT ":" Pattern | "ref"? "mut"? IDENT
LitPat    = "-"? INT | CHAR | BYTE | STR | BSTR | "true" | "false"
RangeEnd  = "-"? INT | CHAR | BYTE | PathExpr
```

`..` is allowed only in last position. In `let`, `for` and parameters a top-level `|` needs parentheses.

### 3.4 Statements and blocks

```ebnf
Block     = "{" Stmt* Expr? "}"
Stmt      = ";"
          | "let" PatNoAlt ( ":" Type )? ( "=" Expr ( "else" Block )? )? ";"   (* `else`: the pattern may fail; the block has type `!` *)
          | BlockLike                           (* no ";" needed *)
          | Expr ";"
BlockLike = Block | "unsafe" Block | "try" ( "bikeshed" Type )? Block | If | Match | ( LIFETIME ":" )? ( While | Loop | For )
```

**Block-like statement rule.** When a statement starts with a `BlockLike`:
1. Parse the block-like expression.
2. If the next token is `.`, it is an ordinary postfix chain: continue parsing a full expression (`match x {…}.f() +
   1;`).
3. Otherwise the statement ends there. A following `-`, `*`, `&`, `(`, `[`, `||` … starts a *new* statement. So `if c
   {…} else {…} -x;` is two statements.
4. If it is immediately followed by `}`, it is the block's tail expression and gives the block its value. Otherwise,
   without a `;`, its type must be `()` (or it diverges).

### 3.5 Expressions

From tightest to loosest:

| Level | Operators | Associativity |
|---|---|---|
| 1 | postfix: `e.f` `e.0` `e.m(…)` `e(…)` `e[…]` | left |
| 2 | prefix: `-` `!` `*` `&` `&mut` | – |
| 3 | `as Type` | left |
| 4 | `*` `/` `%` | left |
| 5 | `+` `-` | left |
| 6 | `<<` `>>` | left |
| 7 | `&` | left |
| 8 | `^` | left |
| 9 | `\|` | left |
| 10 | `==` `!=` `<` `>` `<=` `>=` | none: `a < b < c` is an error |
| 11 | `&&` | left |
| 12 | `\|\|` | left |
| 13 | `=` and `op=` | right |
| 14 | `return` `break` (and closures *[T1]*) | operand extends as far right as possible |

```ebnf
Primary   = INT | CHAR | BYTE | STRING | BYTESTRING | "true" | "false"
          | PathExpr
          | PathExpr "{" StructBody "}"         (* not in a no-struct context *)
          | "(" ")" | "(" Expr ")" | "(" Expr "," Expr,* ")"
          | "[" Expr,* "]" | "[" Expr ";" Expr "]"
          | BlockLike
          | "return" Expr? | "break" LIFETIME? Expr? | "continue" LIFETIME?
StructBody = FieldInit,* | ( FieldInit "," )* ".." Expr
FieldInit = IDENT ( ":" Expr )? | INT ":" Expr
PathExpr  = ( PathSeg | "Self" ) ( "::" PathSeg )* ( "::" "<" Type ">" )?   (* turbofish: size_of only *)
Assignee  = "_" | "(" Assignee,* ")" | "[" Assignee,* "]" | PathExpr "(" Assignee,* ")" | PathExpr "{" .. "}" | ".." | Expr   (* left of `=` *)
Postfix   = Primary ( "." ( IDENT | INT ) | "." IDENT "(" Expr,* ")" | "(" Expr,* ")" | "[" Index "]" )*
Index     = Expr | Expr? ".." Expr? | Expr? "..=" Expr
If        = "if" Cond Block ( "else" ( If | Block ) )?
Cond      = ExprNS | "let" Pattern "=" ExprNS ( "&&" Cond )* | ExprNS "&&" Cond   (* chains with `let`: edition 2024, in guards everywhere; what `let` looks at ends at && and || *)
While     = "while" Cond Block
Loop      = "loop" Block
For       = "for" PatNoAlt "in" ( ExprNS ( ".." | "..=" ) ExprNS | "(" Range ")" ) Block
Match     = "match" ExprNS "{" InnerAttr* Arm* "}"
Arm       = Pattern ( "if" Expr )? "=>" ( BlockLike ","? | Expr "," )       (* last "," optional *)
```

- **No-struct context** (`ExprNS`): in the head of `if`, `while`, `match` and `for`, a path followed by `{` is *not* a
  struct literal; the `{` starts the body. The restriction is lifted inside any `()`, `[]` or `{}`.
- After `as Type`, a `<` belongs to the type, so `a as usize < b` is an error; write `(a as usize) < b`.
- A match arm body follows the block-like statement rule (§3.4): a block-like body ends at its `}` unless `.` follows,
  and then needs no comma. `1 => if c { 1 } else { 2 } + 1,` is therefore an error.
- Ranges are not values: they occur only in `for` heads and in index position (§6.5).

## 4. Names

### 4.1 Modules and namespaces
Items are visible throughout their module regardless of order. Each module has a **type** namespace (modules, structs,
enums, aliases, primitive types, traits) and a **value** namespace (fns, consts, statics, tuple- and unit-struct
constructors). A tuple or unit struct is in both. Enum variants live in their enum, in both namespaces. Two definitions
of one name in one namespace of a module: error. Functions contain no items.

### 4.2 Path resolution
`crate` is the root, `self` the current module, `super` the parent (repeatable; of the root: error). `::x` names a crate: one given with `--extern x=file`, named by `extern crate`, or `core`, `std`, `alloc` (with `--std own` all our own core). `Self` is the impl's type. Otherwise
the first segment is looked up as in §4.3; each later segment is looked up in the module, enum or type named so far.
`Type::name` finds a variant first, then an associated fn or const from any inherent impl. For a multi-segment path the
first segment uses the type namespace.

### 4.3 Lookup order for a single name
1. Value namespace only: local bindings, innermost scope first.
2. The enclosing module's own items and explicit `use` imports (a clash between these is an error).
3. The module's glob imports. Two globs supplying *different* items: error only if the name is used (E0659), also in a longer path. (Not checked yet in `use` and for macros.) The same item by several ways is no clash.
4. The prelude, unless the module or one around it has `#![no_implicit_prelude]`; then no trait of the prelude is in scope there either, and of the macros of the library only those that are built in, but in edition 2015 all. 5. Primitive types, and other crates. Lookup does **not** continue into the parent module.

### 4.4 `use`
Paths in `use` resolve like other paths, including through other imports, so resolution is a fixpoint over the crate. An
import binds the name in every namespace in which the target exists. `use a::b::{self}` imports only the type-namespace
`b`. An import is itself an item with its own visibility: `pub use` re-exports, plain `use` is private to the module and
its descendants. It cannot make something visible further out than it is: `pub use` of a name that no namespace allows is an error (E0364, E0365), a glob leaves it out. `use Enum::*` and `use Enum::{A, B}` import variants. Globs form cycles legally (`mod a { pub use
crate::b::*; }` and vice versa).

### 4.5 Visibility and attributes
Every item, field, inherent method, associated fn and const is visible in one module and all below it: that of its definition, or with `pub` everywhere, `pub(crate)` the
root, `pub(super)` the parent, `pub(in path)` the module named, which must be an ancestor (its path may go through imports, where rustc wants that the item comes out of a macro; not through one that renames it); `pub(self)` says nothing new. Using what is not visible is an error, as in rustc:
- each segment of a path, `use` included; a glob import brings in only names visible from the importing module;
- fields in `x.f`, struct literals, patterns; all fields with `..base`. A private field is passed over in autoderef if a further type has a visible one;
- methods and associated items; a private method is passed over if a trait or a further type has a visible one of that name;
- the constructor of a tuple struct is visible where all its fields are, at most where the struct is. With a name in both namespaces only what is visible is taken;
- variants, their fields and the items of traits are as visible as the enum or trait; writing `pub` on them, on an `impl` or an `extern` block is an error;
- a value whose type is less visible than the place where it is used (rustc: "type `P` is private").
A `macro_rules!` has no say in this: a name is checked as seen from the module in which the expansion stands. What a `macro` writes is seen from its module (11.6).

`#[cfg]`, `#[cfg_attr]`: docs/design/crates.md. Inner attributes `#![..]` stand before all else in a file, module, block, `impl`, `trait` or `extern` block, elsewhere they are an error.
`#![cfg(..)]` that is off takes out the module or file it is in; in blocks, impls and the like it is unsupported.
Attributes stand before items, fields, variants, statements, expressions, arms, elements of lists (arguments, arrays, tuples but for the first element, fields in literals and patterns), parameters and generic parameters.
`#[cfg]` that is off removes what follows it, but not an expression that is no element of a list. A name that rustc does not know is an error, also after a tool other than `rustfmt clippy diagnostic miri rust_analyzer`. What it does (`attr.rs`):
- *nothing*: lints, hints, `deprecated`, `must_use`, `non_exhaustive` (also for users of the crate, where rustc rejects), `target_feature`, `no_std` and others, see `IGNORED`. `no_std` counts on the real std: neither the name `std` nor methods of alloc and std on primitive types;
- `test`, `bench`: the fn does not exist. `derive(...)` accepts `Clone` and `Copy`. `recursion_limit`: for macros as rustc; instances may nest at least 128 deep; auto traits count neither async blocks nor opaque types as a step, as rustc's next solver does and its old one does not;
- `no_mangle`, `export_name` (also in `unsafe(..)`): a declaration in an `extern` block of the same name, or `link_name`, is this fn, which must be `extern "C"`. Two of one name: error. Executables export nothing, so the name has no other effect;
- `link(name = .., kind = ..)`, and `-l [KIND=]NAME`: dynamic and static libraries and, on macOS, frameworks (docs/design/targets.md, "Other libraries"; not with wasm). `c m pthread dl rt util System` are there anyway; `crate_type`: `bin`, `lib`, `rlib`;
- most `rustc_..` that rustc's own library uses (`RUSTC_IGNORED`), with the feature `rustc_attrs`: nothing. Not those that change layout, calls, symbols or which method is found (`rustc_layout_..`,
  `rustc_paren_sugar`, `rustc_scalable_vector`, `rustc_pass_indirectly_in_non_rustic_abis`, `rustc_std_internal_symbol`, `rustc_legacy_const_generics`, `rustc_skip_during_method_dispatch`), nor `marker`, `may_dangle`: "unsupported".
  `rustc_macro_transparency`: `opaque` and `semiopaque`, of a `macro`. `lint::..` with the feature `register_tool`: nothing;
- `feature` is refused as by a stable rustc (E0554), and so is `-Z`, unless `RUSTC_BOOTSTRAP` is `1` or a list of crate names with that of `--crate-name`. Then: any name, except the few that change what a program means without any syntax of their own. What a feature allows and we lack is an error where it is used;
- `crate_name`: what `module_path!` begins with;
- `repr`: `C`, `Rust`, `packed`, `packed(N)`, `align(N)` up to 128 (a frame with more than 16 is aligned at entry; what is there is reached from the stack pointer, parameters on the stack from the frame pointer), `transparent` on structs and enums (such a type is passed and returned as its only field with a size, in Rust fns and C fns; what else the docs of fn pointers promise to be compatible is too: `Box` and pointers, and `Option`, or an enum like it, around a reference, `Box`, `NonNull`, fn pointer or `NonZero`), integer types on enums. `C` keeps structs in declaration order.
  The tag of an enum has the integer type that `repr` names, with `C` at least the size of an `int`; fields follow the tag, with `C` all variants at one offset. Without either see 5. A reference to a field that may not be aligned is an error (E0793); `&raw const|mut place` is there for that.
  `simd` (needs `repr_simd`): a vector, one field that is an array of numbers or pointers; its size is that of the array, up to the next power of two (with `packed` as it is), its alignment the size, at most 128.
  "Unsupported": larger alignment; in signatures of C fns, by value: `packed`, `align` and `simd`; addresses of statics and fns at an unaligned place of a constant;
- all others that rustc knows: "unsupported". Those accepted without effect cannot change what a program does, as we have nothing that shows it.
Not checked: whether an attribute fits the kind of item (but for `repr`), its arguments if it does nothing, feature gates but for those in `mac::FEATS`.
`impl(crate) trait T` (`impl_restriction`) and `final fn` in traits (`final_associated_functions`) are read, but nobody checks who implements the trait or overrides the fn.
`extern crate name as x;` works for all crates and `self`. An `extern "C" fn` may be in impls and traits too.

### 4.6 Patterns and locals
An identifier pattern without `ref`, `mut` or `@` that resolves in the value namespace (§4.3 steps 2–3) to a const, unit
struct or unit variant is a path pattern, not a binding. So each such identifier costs one module-scope lookup. A
binding may shadow a fn. Shadowing a static or tuple struct is an error. `let` bindings are in scope from
the *end* of the `let` statement. All alternatives of an or-pattern bind the same names with the same types. Otherwise a
name may occur once in a pattern, and once in a parameter list.

### 4.7 Files
`mod x;` stands for `mod x { .. }` with the text of a file.
- The file is `x.rs` or `x/mod.rs` in the directory of the module; both or neither: error. For the root, for a `mod.rs` and for a file named by `#[path]` that is where the file is; for another file `d/y.rs` it is `d/y`. An inline module adds its name.
- `#[path = ".."]` names the file: relative to the directory of the file it stands in, or within inline modules to the directory above. On an inline module it names the directory instead of the module's name. Also in `cfg_attr`. The first of several counts.
- A module that `cfg` leaves out is not read. With `#![cfg(off)]` in the file, the module does not exist, nor do its files.
- `mod x;` may come from a macro. The directory is that of the call. Not in fn bodies: there are no items there yet.
- `macro_rules!` go through files as if the text stood there: `#[macro_use]` on `mod x;` or `#![macro_use]` in it lets them out.
- A file that contains itself: error. One file may be several modules.
- A file may begin with a BOM and then a first line `#!..`, unless the next token after `#!` is `[`. Both count for columns and lines as in rustc.
- `file!` is the path as the compiler opened it; `line!` and `column!` count in the file.
`--dep-info FILE` writes the list of all files read as a rule for make.

## 5. Types and layout

- `i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize` (`isize`/`usize` are as wide as pointers but distinct types; `i128` and `u128` are aligned to 16 on all targets), `f32`, `f64`, `bool` (1 byte), `char`
- `f16` and `f128` (features of the same names, not with `--std own`): literals, constants, patterns, casts and all operators, exact as in rustc. The routines of compiler_builtins compute, `f16` by way of `f32`. An error, though valid in rustc: either of them, also within a struct, in the signature of an `extern "C"` fn, and thus `f128::sin` and what else std takes from the C library.
  (4 bytes).
- `&T`, `&mut T`, `*const T`, `*mut T`: 8 bytes. `&[T]`, `&mut [T]`, `&str`: 16 bytes, pointer and length.
- `()`, tuples and `[T; N]` have structural identity; structs and enums nominal identity.
- `!` occurs only as a fn return type; it is also the type of diverging expressions.
- Layout of `repr(Rust)` types (docs/design/layout.md): field order and padding are the implementation's choice, but what Rust guarantees must hold:
  `Option<T>` (and any enum of the same shape) of `&T`, `&mut T`, fn pointers, `Box`, `NonNull` and `NonZero*` has the size,
  alignment and C ABI of `T`, with `None` all zero. Beyond that sizes and offsets are those of rustc 1.100 (fields ordered by alignment, invalid values
  of `bool`, `char`, references and enums hold the tag, also through several levels), because programs and upstream tests assert them.
- A type containing itself without indirection is an error and must be detected, not looped on. Same for cycles among
  type aliases and among consts.
- Enum discriminants count up from 0, or from the previous explicit `= constant` plus 1. Explicit discriminants are
  allowed only if every variant is a unit variant.

## 6. Typing

### 6.1 Inference requirements
Signatures, fields, consts and statics are fully annotated, so **each fn body is checked independently**. Inside a body
only local variable types and literal types are inferred.

One forward pass over the body in source order with unification suffices:
- Type variables come in two kinds: *general* (from `let x;`, `let x = …`, `[]`) and *integer* (from unsuffixed
  literals). Union-find over variables is enough. An integer variable unifies only with integer types and integer
  variables.
- Expected types are pushed down: `let` annotations, parameter types, field types, return type, the other operand. This
  matters for coercions (§6.3) and lets most literals be typed at once.
- These operations need the type to be known **at that point**, else error: field access, method call, deref, indexing
  (base), calling. `let x = 5; x.wrapping_add(1)` is therefore an error, as in rustc.
- At the end of the body, unresolved integer variables become `i32`. Unresolved general variables: error.
- Checks that depend on final types are deferred to the end: cast validity, and negation of unsigned (error).
- A general variable that only values of type `!` were given to becomes `!` (rustc 1.100.1, all editions).
- `_` in a type written in a body is a fresh variable; in signatures, fields, consts and aliases it is an error.
- The right side of an arithmetic operator does not get its type from the left one if it is a general variable: something
  else must settle it, else error (`1u8 + x.conv()`). Comparisons do pass it on.
- `let x;` with later assignment is allowed. (`tests/run/11_inference.rs` covers all of this.)

### 6.2 Expression types
- `if` without `else`: `()`. `if`/`match` arms: a common type; diverging arms are ignored.
- `loop`: type of its `break` values (`()` for a bare `break`, `!` if there is none). `while`, `for`, `=`, `op=`: `()`.
- `derive(Default)` on an enum: the variant with `#[default]`, exactly one and without fields. Parameters get no bounds from it.
- `offset_of!(T, a.0.b)`: a constant if `T` is known. In core it is `builtin # offset_of(..)`, as in the real one. With `offset_of_enum` also fields of variants (`offset_of!(E, B.x)`). Unstable there and here an error: slices.
- `union`: laid out as a struct with all fields at offset 0. `union` is a keyword only before a name where an item may begin. Fields must be `Copy`, `ManuallyDrop`, references, or tuples and
  arrays of these. Exactly one field in an expression or pattern, no `..`. Reading a field is unsafe, also by a pattern other than `_`, but not `u.a = x`, `u.a.b = x` or
  `&raw const u.a`. What is in a union is never dropped; it may implement `Drop` itself. Only `Copy`, `Clone` (if it is `Copy`) and `Eq` can be derived. For exhaustiveness
  every field counts on its own, and none is known to hold a valid value. A closure captures all of a union. By value in C fns: as clang does it.
  Not checked: `u.a.b = x` through the `DerefMut` of a `ManuallyDrop` in `unsafe` (rustc wants it written out).
- `'a: { .. }`: the type of its tail and of the values of `break 'a x`, which must name the label. A `break` or `continue` without a label whose nearest loop or labelled block is such a block is an error (E0695), even if there is a loop around it; `continue 'a` as well (E0696).
- `return`, `break`, `continue`, calls to `-> !` fns: `!`, which coerces to any type. A block in which an expression of type
  `!` is always evaluated, and which has no tail expression, has type `!`. This goes by types, not by values: the right side
  of `&&` and `||` and the body of `while` and `for` do not count (also of `while true`), an `if` or `match` only if its head or
  all arms diverge, a `loop` only if it has no `break`, even one that is never reached.
- `let p = e else { .. };`: `e` must not end in `}` nor be a `&&` or `||`. If `p` does not match, the temporaries and then the value (unless `e` is a
  place) are dropped before the block runs, in which the names of `p` are not known.
- `_ = e` evaluates `e` and drops it at once, unless it is a place, which is not touched. `(a, s.x, _) = e` evaluates `e`, takes it
  apart as `let` would, then assigns to the places from left to right, evaluating each just before.
- `[e; N]`: `e` is a constant or has a `Copy` type; `N` is a constant expression.
- Fn names and tuple constructors appear only in call position (or as patterns); they are not values in Tier 0.
- Struct update `S { a: e, ..base }`: `base` has the same type `S`; remaining fields are copied from it.

### 6.3 Coercions
At `let` with annotation, call arguments, struct/variant fields, array elements, assignment right-hand sides,
const/static initialisers, fn results and `return`, and through the tails of blocks, `if` and `match` in those
positions, when the expected type is known:
- `&mut T` → `&T`; `&[T; N]` → `&[T]`; `&mut [T; N]` → `&mut [T]` or `&[T]`
- `&T` → `*const T`; `&mut T` → `*mut T` or `*const T`; `*mut T` → `*const T`
- `!` → any type

Nothing else is implicit. In particular Mini does not accept Rust's `&&T` → `&T` deref coercion; write `*r`.

What is expected of the result of a call of a generic fn or method says what is expected of its arguments, as in rustc: in `let c: Cell<&dyn T> = Cell::new(&1u8)` the argument becomes a `&dyn T` and the parameter is that type.
A type without a size, for an argument passed by value, is only a hint: `Box::new(|x| x + 1)` for a `Box<dyn Fn(u8) -> u8>`. More is accepted than by rustc: where the expected type would make a parameter
a type without a size that must have one (`let s: &[u8] = f(&[1])` with `fn f<X>(x: &X) -> &X`, E0277), the result is coerced instead; and where the
result is of the parameter's type and expected to be a number, that is only a hint too.

### 6.4 Operators
Operands are never references (rustc accepts `&i32 + i32`; Mini does not).

| Operator | Operand types | Result |
|---|---|---|
| `+ - * / %` | same integer or float type | that type |
| `& \| ^` | same integer type, or `bool` | that type |
| `<< >>` | any two integer types, independent | left type |
| `-` / `!` | signed integer or float / integer or `bool` | same |
| `== != < <= > >=` | same integer or float type, `bool`, `char`, same raw pointer type | `bool` |
| `&& \|\|` | `bool` | `bool` |
| `op=` | place on the left; as `op` | `()` |

Casts `e as T`:

| From | To | Meaning |
|---|---|---|
| integer | integer | truncate, or extend by the *source's* signedness |
| `bool`, `char`, all-unit enum | integer | 0/1, code point, discriminant; then as integer |
| `u8` | `char` | |
| integer | float | nearest, ties to even; too large for `f32` is infinite |
| float | integer | towards zero; the nearest value the type has; 0 for NaN |
| float | float | nearest |
| integer ↔ thin raw pointer | | address |
| raw pointer | raw pointer | address unchanged, any pointee |
| `&T` / `&mut T` | `*const T` / `*mut T` (or `*const T`) | same `T` |

If the operand is an unsuffixed literal and the target is an integer type, the literal takes the target type
(`3000000000 as i64`); for `char` it is `u8`, for pointers `usize`. `-1 as u32` is an error (negation of unsigned);
write `-1i32 as u32`.

### 6.5 Places, fields, indexing
Places: locals, statics, `*e`, `e.f`, `e[i]`, and temporaries holding any other value.
- `&e` / `&mut e` of a non-place stores the value in a fresh temporary that lives to the end of the enclosing block, or
  at least as long as rustc's; without `Drop` the difference is invisible, so function-long slots work.
- `e.f` and `e[i]` dereference `e` automatically through any number of `&`/`&mut`, never raw pointers.
- `e[i]`: base is an array or slice, `i: usize`, bounds-checked.
- Lengths of arrays are any `usize`. A type of 2 GiB or more is an error (rustc allows more on 64 bits) unless its elements have no size.
- `&e[a..b]`, `&mut e[a..b]`, also `a..`, `..b`, `..`, `a..=b`: the result is a slice reference. Range indexing must be
  directly under `&`/`&mut`, or be the receiver of a method call. `str` cannot be indexed or sliced.
- A static of an `extern` block is the static of this program with that name for the linker (`no_mangle`, `export_name`, `link_name`), else one of a library that is there when the program starts; on wasm that is an error. Constants
  may take its address, not read it.
- Imports that only code refers to that `main` does not get to are left out, so they need not exist; not on wasm, where they are imported all the same.
- An error while a constant is evaluated is reported at the statement of its initialiser that was running.
- `static mut` is an ordinary place. Any use but `&raw` of all of it needs `unsafe`, and so for statics of `extern` blocks that are not `safe`. Mutability is unchecked.

### 6.6 Method calls
To resolve `e.m(args)` with `e: T`, build the candidate types: `T`, then repeatedly strip one `&`/`&mut` (not raw
pointers); if the last one is an array `[U; N]`, append `[U]`. For each candidate `C` in order, find a method `m` of `C`
whose receiver type is, in this order, `C`, `&C`, `&mut C`. The first hit wins; the receiver is dereferenced and
re-referenced accordingly. Inherent methods come from all impls of the type anywhere in the crate. Two inherent
associated items of the same name on one type: error.

Builtin methods and constants:

| On | Members |
|---|---|
| `[T]` (hence arrays) | `len(&self) -> usize` |
| `str`, `char`, `u8` | those of core, see 7.2 |
| integers | `wrapping_add`, `wrapping_sub`, `wrapping_mul` `(self, Self) -> Self`; `wrapping_neg(self)`; `MIN`, `MAX` |
| `*const T`, `*mut T` | `is_null(self) -> bool`; `add(self, usize) -> Self` (scaled, unchecked, `unsafe`) |

`core::mem::size_of::<T>() -> usize` is a constant expression.

### 6.7 Patterns
Matching uses Rust's **default binding modes**. The mode starts as *move*. When a non-reference pattern (struct, tuple,
variant, literal, range, path) meets a value of type `&U` or `&mut U`, the reference is stripped (repeatedly) and the
mode becomes *ref* or *ref mut*; once *ref*, it stays *ref*. A plain binding then has type `U`, `&U` or `&mut U`
according to the mode. `ref`, `ref mut` and `mut` before a name set the mode for it, `mut` to *move*, and what is behind `&p` starts with *move* again (edition 2021). `_`,
bindings, `&p`, constants and string literals do not strip references: a string literal has type `&str`, a byte string `&[u8; N]` or, if a `&[u8]` is matched, that.
- Literal and range patterns take the type of the scrutinee. Ranges are ordered per that type, must not be empty, and may lack either end.
- `[..]` matches arrays and slices. Of a slice it tests the length; an array must have a length that fits. `x @ ..` binds the rest: a slice, or an array of what is left. Elements of an array
  can be moved out one by one, unless `x @ ..` takes them together. What is left goes from the last to the first, where a run of elements that nothing takes out counts as one value.
- Const patterns are taken apart: numbers, `bool`, `char`, references, tuples, arrays, slices and text. Structs and enums must derive `PartialEq`, or it is an error. So are constants
  that depend on type parameters; one from an impl for all types would do for rustc if it does not, here it is "unsupported".
- Arms are tried top to bottom, first match wins; guards are evaluated after their pattern matches.
- A `match` must be exhaustive, and patterns in `let`, `for` and parameters irrefutable, by the rules of rustc: arms with guards do not count, `usize` and `isize` end nowhere (only `0..` covers all), variants with a
  field of an empty type may be left out if the place surely holds a value (not behind a reference or pointer, nor in a static). Unreachable arms are fine. `exh.rs`; an error comes after those of types.

## 7. Constants and statics

A constant expression consists of: literals, other consts, unary and binary operators, casts between non-pointer types,
`size_of`, array/tuple/struct/variant constructors, field access and indexing of constants, parentheses, and `&` of a
constant expression. `if`, blocks, `match`, calls, and struct update are excluded.
- A const is substituted at each use: every use is a fresh value, also behind `&` if there is an `UnsafeCell` or something that needs drop in it, and dropped as a whole. What counts is the value (`ceval::holds`): `&NONE` of an `Option<Cell<_>>` or `Option<Vec<_>>` is `'static`.
  Of constants that depend on type parameters each instance decides (`op::PICK`), also of those of traits, where rustc goes by the type: it rejects programs that we accept. A static is one object with a stable address.
- `&constexpr` within a const or static initialiser refers to anonymous read-only static data, so statics may contain
  pointers and need relocations: `static T: &[&str] = &["a", "bc"];`.
- Overflow, division by zero or out-of-bounds indexing during constant evaluation is an error.
- Static promotion: `&` before a constant expression in a body refers to a static of its own (`return &5;`, `&[N, 1]`, `&None`). The expression may consist of literals, consts, constructors and operators on numbers
  The same holds where such an expression is borrowed without `&`: by a method (`[1, 2].iter()`) or by a `ref` in the pattern of a `let`, `if let` or `match`.
  A macro call counts as what it expands to, a block (`unsafe` or not) as its last expression if all in it is constant, `const { .. }` as a constant whatever is in it. So do ranges, casts to numbers and pointers, `..BASE` in a struct, division by a constant that is not 0 (or -1), and calls of `size_of`, `align_of`, `null` and `null_mut`.
  (`/` and `%` only by a literal that is not 0), not of statics, calls or anything with `Drop`. `&mut` only extends the life of a temporary.
- `const { .. }` in a body is read with it, for inference, and evaluated on its own: at once, or in a generic fn for each instance, also if nothing uses it. Variables cannot be named in it.
- A constant may refer to statics, and statics to each other in circles. Only reading a value that is being computed is a cycle. A const cannot read a `static mut`; no constant can write to a static.
- What a constant computes on the way counts even if its value is known without it: `const _: () = assert!(..)`.
- A `const { }` in a branch that is not taken because its condition is known (`if false`) must have a value; one after a `return` need not. (rustc also wants that of fns that only such a branch calls: not done.)
- A const, or a static but a `static mut`, contains no `&mut` or `*mut` to a temporary (E0764). Not checked in constants with type parameters. A const that refers to a `static mut`, or to itself, is no pattern.
- A static of another crate whose address a constant takes gets its value when that is read, or when the evaluation under way is over (`ceval::outer`).
- Undefined behaviour in constants is an error where a program could see it (E0080): computing with bytes that are not set, a condition that is neither `true` nor `false`, reading or writing outside of an object. Moving such values is fine.
  The final value, and what it refers to, must be one of its type: numbers are set, `bool`, `char` and the variant of an enum exist, a reference is not null, aligned, and to as many bytes as it says, a fn pointer is to a fn, and no pointer is to a
  variable of the initialiser. An object is checked by the type that its vtable is for. In unions and `MaybeUninit` anything goes, in `ManuallyDrop` references may dangle. Reading a part of an address is unsupported. Not checked: `add` and `offset` out of bounds, `match` on an enum without such a variant, writes through `&`, `NonZero` and `NonNull` of 0.
- Not checked: `Sync` of statics.

7.1 to 7.3 are about our own core, `--std own`. The real library, the default, does what its documentation says; what of it is missing is in `core/src/lib/std.patch`.

### 7.1 Numbers and atomics in core
- `f32`, `f64`: constants (also in `core::f32`, `core::f64::consts`) and methods as in core, `sqrt floor ceil round trunc mul_add powi ..` too, which rustc has in std. `mul_add` is exact, but slow: no target uses its instruction. `sin exp ln powf cbrt ..` are those of the target's libm, as with rustc; `cbrt` on Linux and FreeBSD, and all of them on wasm, are those of rust-lang/libm (`core/src/lib/libm.rs`, written by `tools/libm.py`, with its license). On wasm the last digit can differ from rustc's, which takes wasi-libc's. Missing: `gamma`, `ln_gamma`, `erf`, `erfc` (unstable), `f16`, `f128`.
- All integer types: the stable methods of core; those that are `const fn` in core can be used in constants.
- `NonZero<T>` and its names are from the real core (7.2), with `Option<NonZero<T>>` as large as `T`. For `u128` and `i128` the `Option` has 32 bytes, with rustc 16: niches of 16 bytes are missing.
- `core::sync::atomic`: `AtomicBool`, `AtomicPtr`, `AtomicI8` to `AtomicU64`, `AtomicIsize`, `AtomicUsize`, `fence`, `compiler_fence`, `Ordering`. Loads, stores and fences are as strong as asked; operations that read and write are always sequentially consistent.
  wasm32 has no threads and gets plain operations. Not in constants, except `new`. Orderings that make no sense (a load with `Release`) panic; rustc rejects them if they are constant.
- `#[rustc_intrinsic]`: fns with the names in `glob::INTRINSICS` are made by the compiler if their parameters fit, others are what their bodies say. Without a body (`fn name(..);`) the name means the fn of `core::intrinsics` or, in core itself, the one in `crate::intrinsics_`; only the compiler's own can be called if there is none. In a program it must be one that rustc knows, with the same safety and numbers of generics, parameters and results (`intrinsics.txt`, made from the real core); types are not compared, and the bounds are those of our fn. Atomic ones take the ordering as a const parameter, `AtomicOrdering`, as in the real core; if it is not known where the body is read, the strongest is used.

### 7.2 Taken from the real core
`core::str`, `slice`, `char`, `ascii`, `unicode`, `num` (`NonZero`, `Wrapping`, `Saturating`, errors, `FromStr` of integers and what our own integer methods lack), `mem::SizedTypeProperties` `time::Duration` and `ops::range` are, for the most part, the files of rust-lang/rust, `library/core`, at the commit named at the top
of `core/src/lib/real.rs`, so they do what they do there. Also `core::fmt` (7.3), `FromStr` of floats, `CStr`, `pin`, `task`, `future`, `ops::ControlFlow` and the traits behind `?`. Also `net`. Missing: `Error`, `advance_by` and `TrustedLen`, sorting, `Context::ext`, `any`. Where the real core has one path for constants and one for running programs, ours takes that for constants.
Messages of panics are the full ones.

### 7.3 Formatting and printing
- `format_args! write! writeln! print! println! eprint! eprintln!`, `#[derive(Debug)]` and all of `core::fmt`, with the text that rustc's give. `format!` and `ToString` come with `String`. Format strings: a literal, or what `concat!`, `stringify!` and macros make of literals;
  arguments by position, by name and from the scope (`{x}`), all kinds (`{}`, `{:?}`, `{:x?}`, `{:X?}`, `x X o b e E p`), fill, alignment, sign, `#`, `0`, width and precision, also `$` and `.*`. Mistakes that rustc reports are errors: too few or unused arguments, unknown kinds, a type without the trait.
- `print!` and `eprint!` behave as in std, though there is no `std::io` yet: standard output is buffered by lines, also into a file or pipe, and flushed at the end of `main` and by `process::exit`, not by `abort` or a signal; standard error is not buffered. A write error of standard output panics, but one of a file that was closed
  before is ignored. On wasm32-wasip1 through `fd_write`; on wasm32-unknown-unknown nothing is printed. The buffer has no lock: there are no threads yet.
- `main` may return what implements `Termination`: `()`, `!`, `ExitCode`, `Result<T, E>` with `E: Debug`, whose error is printed as `Error: {e:?}`, exit code 1.
- **Panics** print what std does, with the place, also those that the compiler makes and with `#[track_caller]`: docs/design/panics.md, with the few differences (places in core, pointers to fns of `extern` blocks, no hooks, no backtrace). `--no-panic-messages` turns it off;
  in editions up to 2018 `panic!(value)` says `Box<dyn Any>` also for a `&str`.
- **`--remap-path-prefix`** changes what `file!()` and the places of panics say, for the text of the crate that is compiled with it; not what the compiler's own messages say. `--remap-path-scope` without `macro` or `object` turns it off.
- **`#[non_exhaustive]`** on an enum with one variant: a closure that matches on it captures the fields that it uses, where rustc captures all of the value (closures/2229_closure_analysis/match/partial-move-drop-order).
- Different from rustc: the size of a slice behind a wide raw pointer prints as `usize`; a name from the scope is also accepted in a string made by `concat!`; libc's `exit`, called directly, flushes standard output. Before `main` ours does what rustc's std does (ignores `SIGPIPE`, opens files 0 to 2 that are closed on `/dev/null`, tells of a stack that overflows and aborts), except that on macOS the thread is not called `main` for debuggers. An overflow is a fault in the 1 MB below the stack, not only in the first page, as we do not touch the pages of a large frame in order; a frame larger than that gets the plain signal.

## 8. Evaluation

### 8.1 Order
All of these are exercised by `tests/run/12_eval_order.rs`.
1. Operands, call arguments, tuple/array elements: left to right. Struct literal fields: **source** order, then the
   `..base` expression.
2. Method calls: receiver (with auto-ref), then arguments.
3. `lhs = rhs`: **rhs first**, then the place `lhs` (its index expressions, derefs and bounds checks), then the store.
   `a[i()] = r()` calls `r` before `i`.
4. `lhs op= rhs`: the same, rhs first; then the place, load, operation (may panic), store.
5. `a[i]`: `a`, then `i`, then the bounds check, before anything to its right.
6. `&&`, `||` short-circuit. `for` bounds are evaluated once, start then end.
7. An operand's **value is read when the operand is evaluated**. In `x + { x = 5; x }` the left operand is the old `x`.
   An implementation that keeps `x` as a register reference in its operand stack must copy it if a later operand can
   assign it.
8. An aggregate right-hand side is complete before the store: `p = P { x: p.y, y: p.x }` swaps. Building in place needs
   an alias check.
9. The `match`/`if let` scrutinee, if a place, is matched in place, not copied first.

`for i in a..b` binds a fresh `i` per iteration; `a..=b` must terminate when `b` is the type's maximum. Whether a guard
on an or-pattern arm runs once per matching alternative is unspecified. (`core` does as rustc: once for each, also for alternatives inside a pattern.)

### 8.2 Values and process
Passing, assigning and returning copy bytes. Without `Drop`, move and copy are the same operation. The 8 MiB main-thread
stack limits recursion; overflow is undefined. When `main` returns, the process exits with status 0 after flushing stdio
(return 0 from C `main`, or call `exit(0)`). Executables link only against libSystem.

### 8.3 Panics
These conditions panic, checked at run time:

| Condition | Operation |
|---|---|
| result not representable | `+ - *`, unary `-`, and their `op=` forms, at the operand width (including 8/16-bit) |
| divisor is 0, or `MIN / -1`, `MIN % -1` | `/ %` |
| amount negative or ≥ bit width of the left type | `<< >>` (bits shifted out are fine) |
| `i >= len` | `e[i]` |
| `start > end`, or `end > len` | range indexing (`..=e`: also `e == usize::MAX`) |

Casts and `wrapping_*` never panic. A program must also avoid undefined behaviour as Rust defines it (invalid raw
pointer access and so on).

**Panic action**: control goes to a cold `noreturn` runtime routine that writes the message and unwinds (docs/design/unwind.md); a program in which nobody could see that ends at once with libc's `exit(101)`, as those do that
cannot unwind (wasm). `exit` flushes stdio, so all output before the panic is observable. With `-C panic=abort` it is `abort()`: no destructors, and what stdout still holds is lost, as with rustc. The
message on stderr is that of rustc (7.3). Where a check is and what it says is in a table, see docs/design/panics.md.

### 8.4 Foreign functions
C ABI. `printf` declared without `...` prints garbage on arm64 macOS, which passes variadic arguments on the stack. Parameter and return types are integers up to 128 bits, floats, `bool`, thin raw
pointers, structs, `()` and `!`. On arm64 macOS the *caller* must sign- or zero-extend arguments narrower than 32 bits, and stack
arguments are packed at natural alignment. The internal calling convention between Mini fns is free.

### 8.5 Options that change the code

Optimisations change how fast a program runs and nothing else: output, panics with their message and place, and the order of effects stay.
Each has a name and can be switched alone.

| Option | Meaning |
|---|---|
| `-O`, `-C opt-level=N` | `N` from 1 to 3, `s` or `z`: the whole set; 0: only what is on by default. The last one counts, as in rustc |
| `-C opt=+NAME,-NAME,..` | on top of that, from left to right; `all` stands for every name. Without it, bodies of the library are made with the whole set, whatever `-O` says, as rustc's are; with it, it counts for them too |
| `--std own\|real` | the library of a program. `real`, the default: the real core, alloc and std, whose text is in the compiler, unchanged but for core/src/lib/std.patch and without comments (docs/design/shipping-std.md). `own`: ours, which is smaller and goes away. All libraries of a program need the same one. Compiled at the first use for each target into a cache, `DERUST_CACHE` or that of the user; `--make-std [TARGET..]` does it ahead, `--rust-src DIR` takes another place for the text, `--licenses` prints the notices. On arm64 macOS, x86-64 Linux and FreeBSD, wasm32-wasip1 and wasm32-unknown-unknown. On WASI below it is a small libc of ours, core/src/wasi/libc.rs, tested against wasi-libc: files, folders, the environment, arguments, stdio, clocks, `sleep`, random numbers; no sockets, no threads (`spawn` returns an error). Without WASI all that needs a system does what rustc's does there: `println!` prints nothing, a panic is `unreachable` |
| `-C opt=+lib`, `-lib` | generic fns of the library, whose code is made with the program, get the whole set also without `-O`. By default, but not with `--std own`; with `-O` all fns have it. What the image of the library has ready is as before. `all` does not mean it |
| `--no-precompiled` | code of the library that its image has ready is not used; the program must be the same, byte for byte (docs/design/precompiled.md). For tests |
| `-Z crowd-items=N`, `-Z crowd-impls=N` | from how many entries on lists of trait items with one name, and lists of the impls of a trait for one kind of type, are searched sorted (crowd.rs); 64, 0 for all, 4000000000 for none. Programs and errors are the same. For tests and timings; every other `-Z` is read over |
| `-Z layout-seed=N` | the same code in the same order, but with 0 to 63 bytes in front of each fn, others for each N (link.rs, `Gaps`): for timings, as the places of code alone change how fast a program is. Without it nothing changes. An error for wasm |
| `-C overflow-checks=on\|off` | `off`: `+`, `-`, `*` and unary `-` wrap, shifts take the amount modulo the width. Without it they are where the debug assertions are. The body of a constant, a static, a length and an inline `const` always has the checks; a const fn that it calls has those that are given. As with rustc the bodies of the library are without these checks whatever is given, and without debug assertions; only its fns with `#[rustc_inherit_overflow_checks]` (`x.add(y)`, `pow`, `abs`, `sum`, `count`, `enumerate`, ...) and what `intrinsics::overflow_checks()` decides follow the option. `/`, `%` and indices always panic. The value of a constant is always checked |
| `-C debug-assertions=on\|off` | `off`: `cfg(debug_assertions)` is not set, `debug_assert!`, `debug_assert_eq!` and `debug_assert_ne!` check the types of their operands and do not run them, and the checks for overflow go too, unless `-C overflow-checks=on` keeps them. As with rustc on by default, but off with `-O` and every `opt-level` other than 0. The checks of the library for what `unsafe` code promises (`ub_checks()`) follow it too, and those of raw pointers and `transmute` (docs/design/panics.md): null or misaligned `*p`, and an enum without such a variant, end the program with `abort` |
| `--test` | the program runs the `#[test]` fns and prints what rustc's does (docs/design/cargo-test.md): `#[ignore]`, `#[should_panic]`, `expected`, the usual arguments of libtest. Each test runs in a process of its own, one after the other; on wasm all in one, where `#[should_panic]` tests are ignored and the first that fails ends it. Unsupported: `#[bench]`, doc tests, JSON |
| `-C panic=unwind\|abort` | `unwind`: `catch_unwind` works, and what is due is dropped on the way up (docs/design/unwind.md). By itself so on arm64 macOS, x86-64 Linux and x86-64 FreeBSD, as in rustc; an error on wasm. `abort`: a panic ends the program with SIGABRT after its message, and nothing is dropped. A program that unwinds cannot use a library made with `abort` |

| Name | Without `-O` | What it does |
|---|---|---|
| `floats` | on | a float that lives across a jump or a call waits in a float register, or in the frame, and not in an integer register |
| `div` | off | `/` and `%` by a constant by a multiplication (arm64, x86-64; engines for wasm do it themselves) |
| `arrays` | on | an array literal of four or more constants (numbers, structs and tuples of them, `&'static str`) is data that is copied as a whole, not stored element by element; one that is only read, and whose address goes nowhere, is not copied at all |
| `inline` | off | the body of a small fn takes the place of a call. `inline=N`: up to `N` instructions (16); fns with `#[inline]`, closures, derived fns and those of other crates up to 100. Never fns with `#[inline(never)]` |
| `split` | off | a local struct, tuple, enum or array of up to 8 elements whose address goes nowhere is kept as one local per part, so in registers |
| `values` | off | what is known at a place takes the place of what is read, computed or tested there. `cse` and `jumps` need it |
| `cse` | off | what was computed, checked or loaded before and is still the same is not done again |
| `jumps` | off | a jump that leads to another jump, or to a test whose outcome is known on that way, goes on at once |
| `loops` | off | the test of a loop comes at its end; what is the same in every round of an innermost loop is loaded or computed before it; with `cse`, memory behind a parameter `&T` without cells is loaded once |
| `modes` | on | an element of an array is read and written by base and index in one instruction, a constant is written without a register, temporaries use free registers of arguments and saved ones before the frame |
| `drops` | off | the pass also changes and takes in bodies with something to drop; a drop that comes to one call or less is written out |

## 9. Conformance and differential testing

Oracle build:

```sh
rustc --edition 2021 -A warnings -C opt-level=0 -C debug-assertions=on -C overflow-checks=on t.rs -o t
```

For a program that we compile with `-O` and without `-C debug-assertions`, both are `off` there (`tests/oracle.sh`).

Run both executables with stdout captured to a file and a timeout, then compare:
- Oracle exits 0: Mini must exit 0 with byte-identical stdout.
- Oracle exits 101, or is killed by SIGABRT (shell: 134), and its stderr contains `panicked at`: Mini must end in the same way with byte-identical
  stdout. Do not compare stderr.
- Anything else: the test is invalid (UB, stack overflow, …).

For wasm the oracle needs `-C panic=abort`, as an unwinding one runs destructors, which may print, and Mini exits with 101 there. macOS `abort` was observed to
flush stdio (rustc 1.100.1, macOS 27); glibc's does not, so there the oracle's stdout may be only a prefix of Mini's.

**rustc rejects some programs through deny-by-default lints.** They are not valid Mini, so tests and the generator must
avoid them:
- `arithmetic_overflow`, `unconditional_panic`: overflow or out-of-bounds that rustc can see by local constant
  propagation, even through `let`. Route values through a fn call (`hide(x)` in `tests/panic`).
- `overflowing_literals`: `300 as u8`, `let x: i8 = 200`.
- `dangerous_implicit_autorefs`: `(*raw).field.len()` or `(*raw)[1..]` on arrays. Write `(&(*raw).field).len()`. Calling
  a user method, `(*raw).method()`, is fine.

**Diagnostics.** On an error, print at least one message with line number to stderr, produce no output file, and exit
with status 1. Recovery and message quality are out of scope.

## 10. Accepted but not checked

A Mini compiler may accept these although rustc rejects them. Programs in the tests and workloads never do this.
- Borrow rules and what lifetimes mean (that they are declared, and there where they cannot be left out, is checked, see `life.rs`, but not in macros in place of a type), use after move, `Copy`-ness, use before
  initialisation, mutability.
- Reachability of patterns.
- With the real std and without checks for overflow, a constant in which a fn of the library overflows that asks `intrinsics::overflow_checks()` (`20u8.pow(3)`): in a constant rustc answers that with `true`, as it
  does `ub_checks()`, but the body was lowered with the answer for the program.
- That a constant or `const fn` calls a type parameter only through a bound with `const` or `[const]`: it is asked if there is any such bound in the heads around the body. The rest shows when the call is evaluated.
- Literals out of range are rejected unless the program names the lint `overflowing_literals` anywhere;
  atomic orderings that make a call panic (`invalid_atomic_ordering`) likewise, if the ordering is written as the name of the variant, in the calls that rustc looks at;
  `&` to a cell in the final value of a const or static, if it is not a static's (E0492). What counts is the value: `&None` is fine, and so is a cell that was overwritten with `None`,
  which rustc rejects. Of `*const T` and in constants with type parameters it is not checked. Fns of `core::intrinsics` need `core_intrinsics` named somewhere;
  the deny-by-default lints of §9.

Everything else a program can get wrong (unknown names, type mismatches, wrong arity, missing fields, bad casts, missing
return value, duplicate definitions) **is** checked. It costs what a real compiler's checking costs, and skipping it
would flatter the benchmark.

## 11. Tier 1

All of Tier 0, plus the following. Tier 1 is monomorphised: no run-time generic representation.

### 11.1 Syntax

```ebnf
Generics    = "<" ( LIFETIME | IDENT ( ":" Bounds )? ),* ">"        (* lifetimes first *)
Bounds      = Bound ( "+" Bound )*
Bound       = TypePath | FnBound
FnBound     = ( "Fn" | "FnMut" | "FnOnce" ) "(" Type,* ")" ( "->" Type )?
Where       = "where" ( Type ":" Bounds ),*                         (* on fn, struct, enum, impl, trait *)
GenericArgs = "<" ( LIFETIME | Type ),* ">"
Type        = … | "<" Type "as" TypePath ">" "::" IDENT | "unsafe"? ( "extern" STRING? )? "fn" "(" Type,* ")" ( "->" Type )?
PathExpr    = … each segment may carry "::" GenericArgs; prefix "<" Type ( "as" TypePath )? ">" "::"
Trait       = "unsafe"? "trait" IDENT Generics? ( ":" Bounds )? Where? "{" TraitItem* "}"
TraitItem   = "type" IDENT ( ":" Bounds )? ";" | "const" IDENT ":" Type ( "=" Expr )? ";"
            | fn signature followed by ";" or Block
Impl        = "impl" Generics? ( TypePath "for" )? Type Where? "{" ( "default"? ImplItem )* "}"   (* adds "type" IDENT "=" Type ";" *)
Closure     = "move"? ( "||" | "|" ( PatNoAlt ( ":" Type )? ),* "|" ) ( Expr | "->" Type Block )
MethodCall  = "." IDENT ( "::" GenericArgs )? "(" Expr,* ")"
```

### 11.2 Generics
- Type parameters on fns, methods, structs, enums, impls and aliases. Types and traits may have defaults. Impls may
  target one instantiation (`impl Pair<u8, u8>`), and methods are selected by unification.
- Bodies are type-checked **once**, generically: a value of parameter type `T` supports only what its bounds provide.
  Moving, taking references and `size_of::<T>()` need no bound. Operators do not work on `T`.
- At each use, generic arguments are fresh inference variables, fixed by arguments, expected type, turbofish or *later*
  use. They may still be open when a method is called on the value, as in `let mut b = Buf::with_capacity(3);
  b.push(1u8);`, as long as the head constructor is known.
- Instantiation is keyed by (item, concrete type arguments), collected transitively from `main`. Non-generic fns
  unreachable from `main` need type checking but not code. Polymorphic recursion without bound: error at a depth limit
  (rustc's is 128), not a hang.
- **Constants as parameters** (`const N: usize`): of an integer type, `bool` or `char`; with `adt_const_params` also an enum without fields (that it derives `ConstParamTy` is not checked). An argument is a literal, with `-` or not, a block, or a name; a name
  that is also a type means the type. A parameter may be used alone (`N`, `{ N }`) as a length or argument, and anywhere in bodies and in associated constants; `[T; N + 1]` in a type is an error, as in rustc. Lengths and arguments may be `_` in
  bodies, also in `[x; _]`, and patterns on arrays say how long these are. Two instances with the same value are one type, whatever expression it came from.
  Unsupported: a macro that expands to a parameter as argument (`Buf<{ n!() }>` with `N`), and in generic items lengths that mention other parameters without needing them (`[0; Self::ASSOC]`), against which rustc warns.

### 11.3 Traits
- Required and provided methods, static methods, associated types, associated consts, supertraits, type parameters on
  traits (`Conv<T>`). Impls for any type, including primitives, references, tuples and blanket `impl<T: A> B for T`.
  `Self`, `Self::Item`, `T::Item` and `<T as Tr>::Item` denote what they do in Rust.
- Bounds on associated types where a trait is named: `Iterator<Item: Copy + Into<u64>>`, in all places of bounds. In a supertrait they hold for all that has the trait.
- `const trait`, `const impl`, `T: [const] A`, `T: const A`, `derive_const` (unstable; `const_trait_impl`, `derive_const`): their fns run in constants, and so do operators,
  `==` and `*` of types with `const impl`s. Not checked: that a bound in a `const fn` is `[const]`. Closures in constants can be called if they are `const |x| ..` (feature `const_closures`), as fn items can.
- **`impl Trait`.** As the type of a parameter of a fn, also within it (`&[impl A]`): a type parameter without a name. Such a fn takes explicit arguments
  for its named parameters only. In the result of a free fn or an inherent method, also within it (`Option<impl A>`): an opaque type, one for each fn, place and
  list of the fn's generic arguments. Users of the fn see its bounds and nothing else, but for auto traits: it has those of the type behind it, also if
  that is in another crate. The body must return one type per `impl`, which meets the bounds. A fn may call itself: that value has the opaque type, or that behind it where it is used as such;
  if nothing else tells the type it is `()`, and a type that would hold itself is an error.
  `impl A + use<'a, T>` must name all type and constant parameters; what it says of lifetimes is not checked. `impl A + ?Sized` may only stand behind a pointer.
  In the result of a trait's fn each `impl` is an associated type without a name, whose parameters are those of the fn. An impl gives it by the result of its
  own fn: a type of the same shape, with any type that meets the bounds in the place of the `impl`, or again `impl A`. Who calls the fn of a known impl sees that
  type. A provided fn defines an opaque type for each impl that does not have the fn. `use<..>` must name `Self` there.
  Unsupported, with an error: in one expression both a value of the opaque
  type and one of the type behind it (`if n == 0 { 5u8 } else { f(n - 1) }`; with `return` it works).
- **`type A = impl Trait`** (feature `type_alias_impl_trait`), also with parameters, in a body, and `type Assoc = impl Trait` in an impl (`impl_trait_in_assoc_type`). The type is defined by the fns, constants and statics with `#[define_opaque(A)]`, for an associated type by those of the impl that have it in their signature, for an alias in a body by that body.
  All must say the same type, with distinct parameters as arguments. Everybody else sees only its bounds and auto traits. A fn sees behind its own only where types are compared. Not checked: lifetimes as its arguments (E0792, E0700).
- **Associated types with parameters** (`type Item<'a> where Self: 'a;`, `type Of<T: Copy, const N: usize>: Bound;`): the impl must give as many type and
  constant parameters of the same kinds, and its bounds must follow from those of the trait. Each use gives all arguments, and must meet the bounds;
  constraints may too (`X: Fam<Of<u8> = u16>`). For a type parameter `X`, `X::Of<A>` and `X::Of<B>` are the same type exactly if `A` and `B` are.
  Not checked: that the number of lifetimes agrees, and that `where Self: 'a` is written where rustc asks for it.
- **`dyn A + Send`**: at most one trait that is no auto trait, all of its associated types (also those of supertraits) given unless they have `where Self: Sized` or a supertrait bound fixes them.
  The trait must be fit for it by rustc's rules (E0038, checked where the type is written). A pointer to it is an address and the address of a vtable. Pointers to a type that
  implements all of it coerce to it, `dyn B` to `dyn A` if `A` is a supertrait, structs by their last field, and auto traits can be dropped. `dyn A` has the methods of `A` and its supertraits
  without `where Self: Sized`, inherent impls (`impl dyn A`), and can implement other traits. `dyn Fn(A) -> B` and the others can be called. `self` may have another type if it
  leads to `Self` by `Deref` through pointers, `Pin` and other types with `LegacyReceiver` (E0307, E0658); in an object it must be one that converts. A fn with `self` by value makes no trait unfit, but it cannot be called on an object (E0161).
  An object has its trait only if its associated types satisfy the bounds that the trait has for them.
- **Casts between raw pointers of two words**: if the one does not coerce to the other, both must end in the same kind of type: `str` or a slice, the same parameter, or objects of the same trait
  with the same arguments, where the target has no auto trait that the source lacks (E0606, E0607, E0804). To a pointer of one word always.
- **`Box<T>`**, `T` with or without a size, is in the prelude. `*b` is a place that `b` owns: it can be moved out of, whole or in parts, and be given a value again; only what is still there is dropped, the memory is freed always.
  `Box<T>` to `Box<dyn A>` and `Box<[T; N]>` to `Box<[T]>` coerce. `self: Box<Self>`; a `Box` of something callable can be called, `Box<dyn FnOnce(A) -> B>` once.
- **`Vec<T>`**, `vec!`, `Cow`, `ToOwned`, `Box<T, A>`, `std::alloc` with `#[global_allocator]`, sorting and the other methods of slices that allocate are those of the real library (rust 1.103.0, commit df51ae0817a, written by `tools/takealloc.py`). `Debug` of them is an impl without a method until there is formatting.
- **Coercion of structs**: `S<T>` to `S<U>` with an impl of `CoerceUnsized`: the one field that differs is coerced, the others are copied.
- No higher-ranked bounds except in `dyn` and `Fn`.
- **`where` at an associated type**, with or without parameters: must hold of the impl, which may say it again but not ask for more, and wherever the type is named. An item `where Self: Sized`, type or fn,
  is only there for types with a size: impls for others leave it out, and there nobody can name it.
- **Well-formed items.** Outside of bodies too, a type that applies a struct or names `<X as Tr>::A` needs what these ask for, and a bound `T: Tr<U>` needs what `Tr` asks for besides its supertraits
  and besides bounds on its own associated types and on theirs, `<Self::A as B>::C: D` (both follow from the bound). As in rustc, nothing is asked of a bound with `for<'a>`, written or implied by `Fn(&T)`. An impl must prove the supertraits
  of its supertraits too, and an associated type's `where` clauses that do not name its own parameters. Bounds of type aliases are ignored. Not checked: anything about lifetimes (E0195, E0276 for `'a: 'b`,
  "missing required bound" on associated types with lifetimes: they need the regions of the borrow checker), and the type in a bound `X: Sized`.
- **Selection.** To prove `T: Tr<..>`: use matching where-clauses of the enclosing item (including supertraits of those
  bounds), else find the unique impl whose header unifies with it, then prove that impl's own bounds recursively. If
  inference variables leave more than one impl possible, defer and retry as types become known; error if still ambiguous
  at the end of the body. Overlap between impls is unchecked.
- **Projections** `<T as Tr>::Item` normalise to the impl's type once an impl is selected; under a where-clause they
  stay opaque.
- **Method lookup** extends §6.6: at each candidate and receiver step, inherent methods are tried first, then trait
  methods from bounds (for parameters) and traits **in scope** in the module (defined, imported, glob-imported or
  imported `as _`). The scope rule cannot be skipped, since an out-of-scope trait must not cause ambiguity.
- Builtin traits: `Copy` (a bound; holds structurally for primitives, `&T`, raw pointers, fn items/pointers and
  tuples/arrays/closures of `Copy`; via `derive` for nominal types if the type arguments are `Copy`); `Clone`
  (`clone(&self)`, bitwise for `Copy` types, field-wise when derived, except that deriving both on a type without parameters
  copies the bits); `Drop`; `Fn*`. `Copy` and `Clone` may be implemented by hand for structs and enums; a type that is `Copy`
  must be `Clone`, have no `Drop`, and only `Copy` fields (the last is not checked when derived). `Fn*` may be implemented with the features `unboxed_closures` and `fn_traits`: `impl FnOnce<(u8,)> for S { type Output = u8; extern "rust-call" fn call_once(self, a: (u8,)) -> u8 {..} }`.
  Values of such a type are called as closures are, also behind `dyn`; `f.call((1,))` works on whatever can be called. A fn with `extern "rust-call"` has one parameter besides `self`, a tuple.
- **Trait aliases** (feature `trait_alias`): `trait A<T> = B<T> + C where T: D;`. As a bound it means all that is written, the `where` too; whatever satisfies that has the alias, so it cannot be implemented by hand. `use A;` brings the methods of `B` and `C`. `dyn A` is `dyn` of what is behind it, if `Self` is not named in the arguments. No `unsafe`, `auto`, supertraits or `?Sized`.
- Raw pointers gain `read(self) -> T` and `write(self, T)`: bitwise, no drop of the old value.

### 11.4 Closures and fn values
- Each closure expression has its own type, implementing `FnOnce`, plus `FnMut` if it does not move out of captures,
  plus `Fn` if it also does not mutate them. It is `Copy` if it captures only `Copy` values and shared references.
- Capture mode per place, from its uses in the body: moved → by value; mutated or `&mut` → by unique reference;
  otherwise by shared reference. With `move`, all by value. Before edition 2021 a closure captures all of each variable
  that is in it, even if only in `let _ = x`. Since then captures are disjoint places: `|| s.a.0`
  captures only that field, array elements capture the array, `let _ = s;` captures nothing. This is observable in
  `size_of::<F>()` and in whether the closure is `Copy`.
- Parameter types come from annotations, or from an `Fn*` bound on the callee's type parameter, which must be consulted
  *before* checking the closure body, or from an expected `fn(..)` type, or from later use. A type that the body needs
  at once (`|s| s.a`, `|a, b| a + b * 2`) must be known by then. `return` inside a closure returns from it.
- `f(x)` works on closures, `F: Fn*(..)` parameters, `&F`, fn names and `fn(A) -> B` pointers. Named fns and
  non-capturing closures coerce to `fn` pointers. Named fns satisfy `Fn*` bounds as zero-sized types. `f(x)` also works
  for `&mut F` and `&&F`. Constructors, methods and trait methods (`T::zero`) are fn values too. Different fn items or
  non-capturing closures in the arms of `if`/`match` or in an array get a common `fn` pointer type.

### 11.5 Drop
`impl Drop for S { fn drop(&mut self) {…} }`. A type *needs drop* if it implements `Drop` or contains one that does.
Dropping a value runs its own `drop`, then its fields in declaration order (elements in index order, the active
variant's fields for enums). References and raw pointers never drop.
- Locals drop at scope exit in reverse declaration order; parameters after all other locals, also in reverse. Of a parameter
  that is a pattern, the bindings drop first, then the rest; `_` drops in its place. Every exit path (`break`, `continue`,
  `return`, fallthrough) drops what it leaves. The return value is computed first.
- A moved-from place is not dropped. If moved or initialised on only some paths, a run-time **drop flag** decides. Moves
  are tracked per *move path*: a local, or a field path of one through structs and tuples (not through references or out
  of a type implementing `Drop`, which is an error). Matching by value moves only what is bound; `_` moves nothing.
- `x = v`: evaluate `v`, drop the old `x` if initialised, then store. `*p = v` always drops the old `*p`.
- Temporaries drop at the end of their statement, in reverse creation order; those in a block's **tail expression** drop
  after the block's locals (edition 2021). A `match` or `if let` without `;` at the end of a unit block is its tail. Plain
  nested blocks pass this on; the blocks of `if`, arms and loops do not. Conditions of `if` and `while`, guards, and each
  operand of `&&` and `||` drop theirs at once; `match` and `if let` scrutinee temporaries live to the end of the
  statement; those in the head of a `for` until the loop ends. `let x = &temp;` extends the temporary to the block.
  `let _ = value();` drops at once.
- **Labelled blocks**: what the tail of `'a: { .. }` borrows for a `let` lives on as for any block, but not what `break 'a &x()` borrows. Before edition 2024 the other temporaries of the tail live as long as
  those of the statement around the block, also if a `break 'a` in the tail leaves it after they were made; one before that means that they never are.
- **Specialization** (`#![feature(specialization)]` or `min_specialization`, which only allows `default` before fns). Two impls of a trait may overlap if one is for a part of the types of the other, by its header and its bounds
  (`Copy` is part of `Clone`), and not the other way round. For types that both fit, the special one is taken, also while inference is not done, which may settle a variable. What an impl leaves out it has from the impl right above, and so on,
  and last from the trait. It may only replace what the impl right above has itself and marks `default` (E0520). In generic code a `default` associated type or const is not known, as another impl may have another.
  An impl for a trait and one against it (`!Trait`) may never overlap. `default impl` is unsupported.
  A `const` impl can only be specialized by one that is `const` too. With `min_specialization` alone the special impl must not depend on lifetimes: no `'static` in its head that the other does not have, no
  parameter twice in what it puts for those of the other, at least one item, and no bounds but those of the other, those its own types ask for, and on traits with `#[rustc_specialization_trait]` (whose
  impls are held to the same) or, without items, `#[rustc_allow_lifetime_dependent_specialization]`. With `specialization` nothing of this is checked, as in rustc.
- **`?`** takes any type with `Try` (`Option`, `Result`, `ControlFlow` and, with `try_trait_v2`, those of the program) and gives what `FromResidual` of the result of the fn or block makes of its residual.
- **`try` blocks** (unstable; core uses them; not in edition 2015): `try { .. }` is `Some` or `Ok` of the block's value, `?` in it leaves the block. All errors in it have the type of the block's (no `From`), and the first `?` says whether it
  is an `Option` or a `Result` if nothing else did; `try bikeshed TYPE { .. }` converts them as fns do. A type that only later code tells is unsupported ("type annotations needed"). `break` and `continue` go past it. No `let` extends what its tail borrows.
- **Edition 2024** (`--edition 2024`): temporaries of a block's tail expression drop before the block's variables, whatever is around the block, and what the
  condition of an `if let` leaves (temporaries and bindings) drops before the `else` part begins.
- **`let` in conditions.** `if`, `while` (edition 2024 only) and guards (all editions) take a chain `a && let P = e && b`, read from left to right; `||` cannot
  stand beside a `let`, and `e` ends at `&&` or `||`. If a part fails, what those before it left is dropped, last first, then what `else`, the next arm or the
  end of the loop does follows. In an arm, what a `let` in the guard binds drops before what the pattern binds. Behind alternatives of which
  several may match a value, guard and body are compiled once for each of them (`Again` in fx.rs), as the variables of the guard have one place.
- An exit in the middle of an expression drops finished owned operands first, then temporaries.
- By-value captures are fields of the closure: dropped in the order of first use, parts of one variable in field order. With
  `move`, a `Copy` field is copied and its owner stays outside. Moving out of a type with `Drop` captures all of it.
- A const whose evaluation would drop a value is an error.
- A panic runs no destructors (§8.3).

### 11.6 Macros
`macro_rules!` as in Rust 2021, with all fragment specifiers (`block expr expr_2021 ident item lifetime literal meta pat pat_param path stmt tt ty vis`), repetitions, `$crate`,
macros that define macros, and calls as expressions, statements, patterns, types and items, also in impls, traits and `extern` blocks.
- **Tokens** that only macros may contain: `$`, `?`, `~`. An identifier directly before `!` is a macro call.
- **Matching** is that of rustc: rules in order, no going back into a fragment, "local ambiguity" and "no rules expected" are errors, as are
  tokens that may not follow a fragment. An error inside a fragment ends the compilation; the next rule is not tried. A matched `expr`, `ty`, `pat`, .. is opaque to further macros and one operand. At most 128 nested calls.
- **Hygiene**: locals and labels from the body of a macro are separate from those of its caller. Everything else (items, fields, methods, types, lifetimes) is not, but see `macro`.
- **`macro` items** (`decl_macro`): `macro m(..) { .. }` and `macro m { (..) => { .. }, .. }`, found by path like other items, with a visibility, also before they are defined and in fns. The first name of a path in the body
  is looked up in the module of the `macro`, and private items and fields that this one sees may be used.
- **Metavariable expressions** (`macro_metavar_expr`, `macro_metavar_expr_concat`): `$$`, `${count($x, depth)}`, `${index(depth)}`, `${len(depth)}`, `${ignore($x)}`, `${concat(..)}`, `${concat_str(..)}`.
- **`#[rustc_builtin_macro]`** (`rustc_attrs`) on a `macro_rules!` or `macro` without `#[macro_export]` or with it: the macro that the compiler has under this name. It is an error to call one that it does not have, not to define it.
- Without its `#![feature]` each of these three is an error.
- **Scope**: textual, `#[macro_use]` on modules, `#[macro_export]` to the crate root, `use` of macros, paths.
- **Statements**: `m!{..}` and `m!(..);` are statements, `m!(..)` at the end of a block is its value; a `;` after the call goes to the last expression of the expansion. A macro in statement position may
  bind variables for the statements after it.
- **Built in**: `stringify! concat! line! column! file! module_path! cfg! cfg_select! compile_error! matches! assert! assert_eq! assert_ne! debug_assert! debug_assert_eq! debug_assert_ne! panic! unreachable! todo! unimplemented!`,
  also as `std::m!` and `core::m!`. A panic exits like any other (8.3).
- **Messages** (of `panic!`, `assert!`, ..): a string literal, whose `{}`, `{:?}`, `{name}`, .. are matched against the arguments. With `--no-panic-messages` arguments are checked and evaluated, but not formatted.
- **Formatting**: 7.3.
- **Proc macros** are programs that the compiler starts and asks over a pipe; `--extern m=FILE` takes one as it takes a library. Derives (with helper attributes), attributes and calls work on items, on items and statements in bodies, and calls also as expressions, patterns and types. derust cannot compile a macro crate itself yet: docs/design/proc-macros.md, "As built".
- **`asm!`** (not on wasm): `in`, `out`, `lateout`, `inout`, `inlateout` with classes and registers by name, `const` (also of generics), `sym` for fns and own statics (jumps, `adrp` with the `add` behind it, `lea` and `mov` from `rip`), `clobber_abi`, `options`, names, numbers and modifiers; `naked_asm!` with `#[unsafe(naked)]`. Our own assembler (core/src/asm*.rs) knows the instructions that crates use, those of vectors in part; another one is an error. "Unsupported": `label`, `att_syntax`, `may_unwind`; `global_asm!`. The patterns of the parameters of a naked fn are not checked. The errors of rustc for operands and options are there; that an operand is initialised or may be changed is for the borrow checker.
- **Not there**: `format!`, `vec!`, `include!`.

**Differences from rustc.** Accepted, though rustc rejects it:
- errors inside the brackets of a fragment that is not used; `(1)` and the like as `ty` or `path`; `macro_rules! x {}` as an `expr` or `ty` fragment; a lifetime as `block`;
- `$p { .. }` in an expression with a `path` fragment `$p` that came through `tt` fragments, or with a `ty` fragment; `|| -> T $b` with a `block` fragment; `{ $e[0] }` with an `expr` fragment that is a block;
- outside of a `macro` names of items that it wrote itself, and in it private fns and types of its module where rustc says that their type is private; raw identifiers in `${concat(..)}`; `#[macro_export] macro`;
- an import of a macro that clashes with an exported macro of the root (E0255), a name that is both in textual scope and in a module (E0659), `#[macro_use(name)]`.

Different result: literals in matchers are compared by value, so `00` matches `0` and `'\x61'` matches `'a'`. `stringify!` does not break long lines.

Rejected, though rustc accepts it: what Mini lacks anyway (items and `use` in fns, attributes on blocks, comparing `()`); `...`, `<-`; `#![macro_use]` inside a file; `macro_export(local_inner_macros)`; `{:1$}` and `{:.*}` in messages;
a macro as an item whose definition arrives by import and that defines macros for the text after it.

### 11.7 `async`
Design and reasons: docs/design/async.md. From edition 2018. `async { .. }`, `async move { .. }`, `async fn`, `e.await`, `async |x| e`, `AsyncFn*`.
- A block has a type of its own that implements `Future`, never `Unpin`, `Copy` or `Clone`. It captures as a closure does (11.4), by reference without `move`; the body runs from the first `poll` on. An `async fn` returns
  `impl Future<Output = T>` whose body owns all arguments, also those that it does not name.
- In a trait an `async fn` is a fn `-> impl Future<Output = T>`: an impl may write it either way, or name another type that is such a future; the trait is then not dyn compatible, and generic code cannot know if the future is `Send`.
- `e.await` is `IntoFuture::into_future(e)` in a temporary, polled until it is ready, and allowed only in an `async` body, not in a closure within one (E0728). `return` and `?` leave the block; `break` and `continue` cannot (E0267).
  No `async` in constants, no `async fn main`; `async` stands before `unsafe`. Polling a future again that is done traps.
- A future dropped before its first `poll` drops its captures in their order; one that waits drops what is alive there as a `return` would, the awaited future first; one that is done nothing.
- **Auto traits** (`Send`, `Sync`) hold if they hold for the captures and for all that is there at some `.await`: a variable from its initialisation to where it is moved out whole on all paths or its scope ends, and temporaries of the statement.
  A variable that a reference was made to counts to the end of its scope if the reference may still be used. It is meant to be what rustc says; for an `async fn` it is asked when all bodies are known, as for any `impl Trait`.
- A future that holds itself is an error (E0733); behind a pointer (`Box::pin(f(n - 1)).await`) it is fine.
- **Closures.** `async [move] |x| e` is a closure (11.4) whose result is a future that owns the arguments. Without `move` the future captures by itself what `e` uses, as a block would. With `move` the closure owns that and the future refers to it;
  but if `e` moves something out, all goes into the future, and the closure is `FnOnce`. A closure whose future refers to it, or has a `&mut` of its, is `AsyncFn` or `AsyncFnMut`, but of the others only `FnOnce`: called by value, it lives on in the future, and is dropped after the body.
  `AsyncFn(A) -> R`, `AsyncFnMut`, `AsyncFnOnce` hold for anything callable whose result is a `Future<Output = R>`. No `dyn` of them, no impls by hand. Accepted here and not by rustc: `F: AsyncFn()` used as `F: Fn()`, and a `Box<dyn Fn() -> Future>` as `AsyncFn`.
- **Size.** Not guaranteed by Rust, and ours is not always rustc's. What only one `.await` needs shares its room with what only others need. A captured argument *is* the variable, where rustc makes a second one: `async fn f(x: [u8; 100])` that uses `x`
  after an `.await` has about 100 bytes here and 200 there. rustc also keeps drop flags that only matter when a call unwinds, more of them than we do with `-C panic=unwind`. So the asserts in upstream's async-fn-size-moved-locals (1026, 6157; ours 1025, 6151) and
  -uninit-locals (3, 3078; ours 2, 3074) fail; `tools/upstream.py` counts both as relevant and not passed, with the status `known-size`.

## 12. Left out, and why

| Omitted | Why it is safe to omit, or what it costs |
|---|---|
| Macros | 27 call sites per kLOC, with nested ones and those that make items 32 (13.4); their arguments are 5% of all tokens. **A real phase Mini does not represent**: expansion is interleaved with name resolution in Rust. The resolver should allow items to arrive in rounds. |
| `?`, iterators, `Option`/`Result`, operator traits | Desugar to `match` and calls. The generator emits the desugared form (§13.3). They need lang items rather than new machinery. |
| `dyn Trait`, `async` | Large and separable; after Tier 1 (`async`: 11.7). |
| Borrow checking | A per-fn analysis on an IR that parallelises trivially. It will add time to a real compiler; benchmark conclusions should allow for that. |
| Items in fn bodies, `const fn` | Each rare (≤ 2.4 per kLOC) or a small desugaring. |
| Incremental builds, debug info | not there yet. Several crates: docs/design/crates.md. |
| Checks for overflow per crate | A library gets those of the program that uses it, also in constants. With rustc its fns have those that it was itself compiled with. Cargo does that only with a profile per package (`[profile.dev.package.x]`). |
| Very large fns | "function too large" on arm64 if a conditional jump goes further than 1 MB, on wasm from 7.6 MB of code or 50,000 locals on. Each exit of a fn drops all that is alive by itself, so 800 variables with destructors and a `?` after each are too many for arm64; rustc shares that code. |

## 13. Representativeness

### 13.1 Corpus and method
Measured with a `syn`-based tool over the `src/` trees of 36 crates from crates.io, latest cached version of each:
regex-automata, regex-syntax, syn, hashbrown, indexmap, petgraph, serde_json, clap_builder, cranelift-codegen,
regalloc2, wasmparser, wasmi, wast, datafusion-physical-plan, datafusion-optimizer, polars-core, sqlparser, parquet,
tokio, hyper, h2, rustls, quinn-proto, reqwest, oxc_parser, oxc_transformer, oxc_semantic, toml_edit, jiff, gimli,
goblin, ruzstd, ropey, sysinfo, tower-http, pulley-interpreter.

Excluded: `tests`, `benches` and `examples` directories, `cfg(test)` items, `@generated` files and Unicode tables.
Result: 2,702 files, 790,072 code lines, 5.56 M tokens, 52,046 fns, 1.16 M expression nodes. A **code line** has at
least one token that is not a comment. Multi-character operators count as one token, each delimiter as one. Arguments of
macros that parse as expression lists (92% of calls) are counted as expressions; other macro bodies, `macro_rules!`
bodies and items inside item-position macros are not analysed. Averages are weighted by size, so large crates dominate.

### 13.2 Measurements

**Text.** Per code line: 7.04 tokens (crate range 6.4–9.8), 35.5 bytes including newline, of which 9.0 are indentation;
1.47 expression nodes. In addition, per code line, about 0.43 comment lines (mean 47 bytes) and 0.17 blank lines. Token
mix: punctuation 32%, identifiers 30%, delimiters 25%, keywords 10%, literals 2.1%, lifetimes 0.5%. Identifiers average
7.2 bytes; 72 k distinct in 1.67 M occurrences (23 uses each).

**Items per 1000 code lines (kLOC).**

| fn | with `self` | with return type | generic fn | trait impl | inherent impl | struct | enum | trait | const | static | alias | `use` | files |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 65.9 | 48.5 | 58.5 | 6.1 | 13.5 | 6.3 | 6.9 | 2.0 | 0.9 | 4.6 | 0.4 | 0.8 | 22.6 | 3.4 |

Only 10% of fns are free fns; 89% are in impls; 28% of impls are generic. About 78% of code lines are inside fns.

**Distributions.**

| | mean | p10 | p25 | p50 | p75 | p90 | p95 | p99 | p99.9 | max |
|---|---|---|---|---|---|---|---|---|---|---|
| code lines per fn | 11.8 | 3 | 3 | 6 | 11 | 24 | 38 | 88 | 287 | 2824 |
| tokens per fn | 84 | 18 | 26 | 44 | 84 | 169 | 263 | 621 | 1865 | 19328 |
| expression nodes per fn | 22.3 | 3 | 4 | 8 | 21 | 49 | 82 | 202 | 615 | 6207 |
| calls per fn | 5.0 | 0 | 1 | 2 | 5 | 11 | 18 | 46 | 150 | 1019 |
| statements per fn | 4.1 | 1 | 1 | 1 | 4 | 9 | 15 | 36 | 104 | 914 |
| bindings per fn | 3.1 | 0 | 0 | 1 | 3 | 7 | 11 | 25 | 74 | 1888 |
| block nesting per fn | 1.5 | 1 | 1 | 1 | 2 | 3 | 3 | 5 | 7 | 10 |
| parameters per fn | 1.7 | 1 | 1 | 2 | 2 | 3 | 4 | 5 | | 19 |
| fields per struct | 3.0 | 1 | 1 | 2 | 3 | 6 | 9 | 19 | 37 | 89 |
| variants per enum | 5.2 | 2 | 2 | 3 | 4 | 10 | 16 | 39 | 105 | 135 |
| arms per match | 4.3 | 2 | 2 | 2 | 3 | 6 | 10 | 34 | 129 | 725 |
| items per impl | 3.2 | 1 | 1 | 1 | 3 | 6 | 11 | 30 | 83 | 574 |
| code lines per file | 292 | 21 | 58 | 141 | 326 | 710 | 1039 | 2046 | 4178 | 17180 |

Small fns dominate by count, large ones by volume: fns of ≤ 10 lines hold 31% of fn lines, > 50 lines 27%, > 200 lines 7%. **Expression nodes** are given per 1000 in the "Rust" column below. Calls of all kinds are 23% of nodes and arithmetic
under 1%: real Rust is mostly paths, calls and field accesses, so argument passing, method lookup and aggregate copies
matter far more than arithmetic selection. Variant payloads: 51% unit, 35% tuple, 14% struct-like. Only 4% of `let`s
have a type annotation.

### 13.3 Generator parameters (Tier 0 target)

"Rust" is measured. "Target" is a design choice: features Mini lacks are replaced by what they desugar to, and iterator
chains by loops and indexing.

| Node, per 1000 | Rust | Target | | Node, per 1000 | Rust | Target |
|---|---|---|---|---|---|---|
| local/one-segment path | 352 | 336 | | `match` | 9.4 | 20 |
| multi-segment path | 64 | 60 | | `return` | 7.9 | 16 |
| method call | 148 | 135 | | `?` | 19 | 0 (→ `match` + `return`) |
| call of a fn | 45 | 60 | | macro call | 12 | 0 (→ fn call) |
| call of a constructor | 33 | 30 | | closure | 9.6 | 0 |
| field access | 72 | 80 | | struct literal | 9.0 | 10 |
| literal | 56 | 60 | | tuple | 8.5 | 7 |
| block | 23 | 22 | | index | 7.4 | 14 |
| `&` / `&mut` | 21 | 24 | | unary `*` | 6.2 | 8 |
| `if` | 17 | 18 | | cast | 5.8 | 8 |
| `if let` | 4.4 | 6 | | `&&` `\|\|` | 5.1 | 6 |
| comparison | 12 | 15 | | bit operators and shifts | 4.4 | 6 |
| `=` | 9.9 | 12 | | `for` / `while` / `loop` | 3.4 / 0.8 / 0.5 | 5 / 1.5 / 0.5 |
| `op=` | 2.5 | 4 | | everything else | rest | rest |
| `+ - * / %` | 6.9 | 12 | | | | |

Structure, per kLOC of code lines:

| Parameter | Value |
|---|---|
| Modules | 3.4; code lines per module drawn from the "per file" row, clipped to 10–4000; nesting depth 1–4, fan-out ≈ 8 |
| `use` declarations | 22 (≈ 6.5 per module): 70% single, 25% group, 5% glob |
| Fns | 66: 10% free, 90% in impls; 74% with `self` (`&self` 60, `&mut self` 30, `self` 10 — assumed); 89% return a value |
| Fn size | inverse-CDF sampling from the "code lines per fn" row, log-linear between points, minimum 1, cap 1000 |
| Body | ≈ 0.35 statements, 0.26 bindings and 1.9 expression nodes per fn line; block nesting from its row; 4% of `let`s annotated |
| Impls | 17, inherent only, mean 3.5 fns; 20% in a different module from their type |
| Structs / enums | 7 / 2; sizes from their rows; 51/35/14% unit/tuple/struct variants, 1.35 fields per non-unit variant |
| Field and parameter types | 45% primitives, 30% user struct/enum, 17% references (incl. slices and `&str`), 5% arrays/tuples, 3% raw pointers |
| Consts / statics / aliases | 5 / 1 / 1; one static in 10 is a table of 16–256 elements |
| Matches | arms from their row; 60% on enums, 25% on integers/chars, 15% on tuples; 3% of arms guarded, 5% with or-patterns; pattern depth 1 (75%), 2 (20%), 3 (5%) |
| Callee | 60% same module, 30% imported, 10% by qualified path; Zipf (s ≈ 1) popularity within each |
| Identifiers | mean 7.2 bytes, ≈ 90 new distinct names per kLOC; locals, fields and methods reuse a shared Zipf vocabulary |
| Text | 7.0 ± 0.3 tokens and 35 ± 3 bytes per code line, rustfmt-like layout; 0.43 comment and 0.17 blank lines per code line |

Not measured, so treat as assumptions: receiver kinds, `use` shapes, type mix, call locality, match subjects, pattern
depth.

**Validity and termination.** The output must compile with rustc and terminate quickly.
- Compute types while generating. Mark structs without reference or `&mut` fields `Copy` and pass `&mut` only to
  distinct locals; this avoids borrow and move errors.
- Keep the call graph acyclic: assign each fn a level 0–5 and call only lower levels. Bound loops by small constants, for a total run time under 1 s.
- Everything must be **reachable from `main`**, since rustc emits no code for unreachable private fns, which would make
  the comparison unfair. Each module gets a `touch_all()` calling otherwise uncalled fns, called from `main` behind `if
  hide(0) != 0`, so it is compiled but not executed. `main` executes about 100 roots and prints a checksum.
- Avoid run-time panics by using `wrapping_*` for half the arithmetic, small operands, masked indexes and `| 1`
  divisors. Avoid the lints of §9.
- Output is a pure function of (seed, size, profile).

**Sizes** (code lines): 10 k, 100 k, 1 M; optionally 5 M. 1 M code lines are ≈ 1.6 M raw lines, 56 MB, 7.0 M tokens, 66
k fns, 1.5 M expression nodes and 3.4 k modules. Always state whether a lines/s figure uses code or raw lines.

**Stress profiles**, to expose designs that only suit the average (100 k code lines each):

| Profile | Change |
|---|---|
| `huge_fn` | 10 fns of 5,000 lines with 1,500 bindings each, rest normal: superlinear register allocation or inference |
| `tiny_fns` | all fns ≤ 3 lines, 250 per kLOC: per-fn fixed costs |
| `types` | 5 × structs and enums, fields 60% by-value aggregates, 8 levels deep: layout and copies |
| `wide_match` | matches with 100–700 arms, pattern depth 3: match lowering |
| `imports` | 5 × `use`, 50% globs, re-export chains of length 10: resolver fixpoint |
| `one_module` | everything in the root module: hash table scaling, no parallelism from modules |
| `deep_expr` | expression nesting of 200, blocks of 50: recursion and spilling |

**Acceptance.** Run the same measurements on the generated program. Each item density and expression frequency above 5
per 1000 must be within 15% of its target, and tokens per line within 0.3.

**Tier 1 additions**: 9% of fns and 28% of impls generic (mostly one parameter, one or two bounds); 68% of impls are
trait impls; 0.9 traits per kLOC with a mean of 3.8 items; 10 closures per 1000 nodes. The instantiation ratio
(instances per generic fn) is in 13.4.

**Baselines.** Compile the same file with the flags of §9 plus `-C debuginfo=0`, and separately with `--emit=metadata`
(front end only) and `--emit=obj` (no link). Record the default `codegen-units` and `-C codegen-units=1`. Report wall
and total CPU time, peak RSS, output size, and per-phase times and counts (tokens, nodes, fns, instructions), so that
results can be extrapolated to Rust.

### 13.4 Traits and generics: rates in real Rust, and the profile `real`

**Method.** Same corpus and rules as 13.1, counted by `experiments/measure/src/bin/traits.rs` (syntax only, names resolved per crate by last
segment). "Apps" are application crates (142 k code lines), counted apart to see how representative the corpus is. `r1m` is
`minigen --profile real --lines 1000000 --seed 1`, measured with the same tools. Everything is per 1000 code lines unless stated.

| | Apps | Corpus = target | r1m |
|---|---|---|---|
| Traits | 0.46 | 0.86 | 0.88 |
| with provided methods / with associated types | 0.16 / 0.10 | 0.21 / 0.14 | 0.22 / 0.17 |
| Required / provided methods in traits | 1.65 / 1.80 | 1.94 / 1.10 | 2.14 / 1.35 |
| Trait impls | 5.44 | 13.46 | 13.78 |
| of std / foreign / local traits | 3.14 / 0.73 / 1.57 | 7.98 / 1.58 / 3.90 | all local, see below |
| generic | 1.01 | 4.01 | 3.15 |
| Associated types in impls | 2.51 | 3.24 | 2.90 |
| Inherent impls / generic | 5.61 / 1.16 | 6.30 / 1.45 | **10.55** / 1.78 |
| Structs with type parameters | 1.27 | 1.41 | 1.36 |
| Fns | 44.5 | 65.9 | 68.3 |
| free / inherent / in trait impls | 11.3 / 18.2 / 13.2 | 6.4 / 34.8 / 23.6 | 7.6 / 37.1 / 22.3 |
| with type parameters of their own | 7.19 | 6.14 | 5.11 |
| that need instantiation (own or impl's parameters) | 15.1 | 19.7 (30% of fns) | 17.3 (25%) |
| Code lines in fns that need instantiation | 333 | 212 | 169 |
| Bounds / where predicates | 15.5 / 0.9 | 20.0 / 8.3 | 20.6 / 6.4 |
| Projections (`T::Item`) | 7.8 | 7.9 | 3.3 |
| Types written with type arguments | - | 63.2 | 39.9 |
| Method calls / surely on a type parameter | 223 / 2.5 | 218 / 6.9 | 217 / 2.3 |
| Derives of Clone and Copy / of other traits | 7.1 / 13.7 | 6.0 / 13.7 | **17.3** / 0 |

| Distributions | Corpus | r1m |
|---|---|---|
| Methods per trait | mean 3.5, p50 2, p90 7, p99 29, none 11% | mean 4.0, p50 2, p90 9, p99 30, none 9% |
| Impls per local trait | mean 4.7, p50 2, p90 8, p99 42, none 9% | mean 15.7, p50 3, p90 11, p99 87, none 7% |
| Fns per trait impl | mean 1.75, p50 1, p90 2 | mean 1.62, p50 1, p90 3 |
| Type parameters per generic fn / impl | 1.23 / 1.62 | 1.19 / 1.38 |
| Bounds per fn / impl parameter | 1.14 / 0.83 | 1.63 / 1.41 |

The mean of impls per trait is high in r1m because the stand-ins for std traits are local traits there; the commonest has 1,616 impls.

Most frequent derives: Debug 5.2, Clone 4.2, PartialEq 2.2, Eq 1.9, Copy 1.8, Hash 1.1, PartialOrd and Ord 0.9, Default 0.8. Hand-written std impls: From 1.5,
Display 1.2, Debug 1.0, Default 0.55, Iterator 0.49, PartialEq 0.26, Drop 0.24, Clone 0.21.

**What syntax cannot tell.** The receiver's type is unknown, so method calls can only be bounded: of 218, 93 name a method that only inherent impls
of the crate have, 8.8 only a local trait's, 26 either, 38 a std trait's (iterators 14), 52 no local method (taken as inherent methods of
foreign types). So between 4% and 16% of calls are to methods of local traits. Operators on non-primitive types: of 17.3 comparisons, 8.5 surely
have a primitive operand, of 20.2 arithmetic operators 12.2; the rest is unknown. Hand-written operator impls are 0.99. Impls made by item-position macros are not seen.

**Is the corpus representative?** It is mostly libraries. Applications have half the traits and 40% of the trait impls, but the same derives, more generic fns of their own, more free fns,
longer fns and more closures. The corpus stays the target, because building an application from source compiles mostly library code.

**Instances per generic fn (K)** come from rustc's list of mono items (`experiments/measure/instances.py`) for three applications with all
their dependencies, without std and closures:

| | generic fns | mean K | one instance | p75 | p90 | p95 | p99 | max |
|---|---|---|---|---|---|---|---|---|
| samply 0.13.1 | 7,957 | 2.50 | 58% | 2 | 4 | 8 | 15 | 190 |
| cargo-deny 0.20.2 | 3,368 | 3.21 | 60% | 2 | 5 | 12 | 34 | 144 |
| wasm-tools 1.264.0 | 8,585 | 2.97 | 48% | 2 | 4 | 7 | 28 | 487 |
| r100 | 1,805 | 1.90 | 61% | 2 | 4 | 5 | 9 | 26 |

Only fns with at least one instance are listed. In r100 the methods of the two types that stand for `Option` and `Result` are left out, like std in the others. The generator
draws K per item to match the quantiles; the far tail is missing, so its mean is lower. Std's own generic fns have a mean of 7-9 in these programs, and there is no std here: r100 has 0.7
generic instances per non-generic fn, the three applications (with std) 2.1-2.3. `--instances F` scales K; EXPERIMENTS 20 shows how much that matters.

**How `real` is built.** The `normal` mix, plus traits, generic items and impls at the rates above. Mini has no std traits, `Option` or `Result`, so a
prelude defines `Opt<T>`, `Res<T, E>` and eleven traits with the shapes and impl rates of From, Display, Debug, Default, Iterator, PartialEq, Error,
marker traits, Serialize, Deserialize and ToString (one blanket impl). `?` becomes `match` + `return`. Each generic body is generated once, against stand-in types that have only the methods of the bounds.

**Expressions and text.** `m1-like` is today's `normal` profile at 100 k lines.

| | Rust | m1-like | r1m | | Rust | m1-like | r1m |
|---|---|---|---|---|---|---|---|
| Nodes per code line | 1.47 | 2.03 | 1.72 | | cast | 5.8 | 20.8 | 16.5 |
| Tokens per code line | 7.04 | 6.92 | 7.03 | | comparison | 11.8 | 26.1 | 21.2 |
| Bytes per code line | 35.5 | 35.5 | 34.6 | | `+ - * / %` | 6.9 | 14.8 | 13.5 |
| Lines per fn, mean | 11.8 | 13.9 | 12.2 | | index | 7.4 | 16.7 | 10.6 |
| Lines per fn, p50 / p90 / p99 | 6 / 24 / 88 | 7 / 29 / 121 | 6 / 23 / 116 | | field access | 72 | 77 | 86 |
| Arms per match, mean | 4.26 | 3.12 | 2.97 | | method call | 148 | 110 | 126 |
| one-segment path | 353 | 306 | 315 | | function call | 45 | 59 | 59 |
| longer path | 64 | 73 | 88 | | constructor call | 33 | 9.3 | 20 |
| literal | 56 | 113 | 95 | | `match` (Rust with `?`: 29) | 9.4 | 13.6 | 12.0 |
| `&`, `&mut` | 21 | 26 | 31 | | `return` (with `?`: 27) | 7.9 | 11.1 | 9.0 |

(Rows from "one-segment path" and "cast" down are per 1000 nodes.)

**Where `real` still misses.** By the 15% rule of 13.3 it fails on: inherent impls (every type gets a constructor), derives of Clone and Copy (nearly every type is `Copy`), nodes per line (+17%), literals, casts, comparisons, arithmetic,
indexing, longer paths, function calls and `&` (too many), constructor calls, `match`, `return`, loops, projections, types with arguments, lines in generic fns and calls on type parameters (too few).
About 22% of its lines are drivers that keep everything reachable, against 15% in `normal`; without them there are 1.40 nodes per line and 7.8 casts
per 1000 nodes, near the real rates, but still too many literals (109) and comparisons (26).

**Left out, because Mini lacks them** (rate in the corpus | in applications; add them when the compiler gets the feature; closures, `Drop` and macros have options, see below): `?` 28.6 | 35.2; closures 14.1 | 22.6; iterator
calls 13.9 | 15.5; derives other than Clone and Copy 13.7; `.clone()` 5.6; `dyn` 3.5 | 0.6; `impl Trait` 1.7 | 2.6 (arguments become named parameters); `Fn` bounds 1.4; type parameters on methods of trait
impls 1.2; operator trait impls 1.0 | 0.3; `?Sized` 0.8; `.await` 0.7 | 0.9; async fns 0.4; impls for references 0.4 and primitives 0.3; `Drop` impls 0.24; blanket impls 0.14 (one exists); const generics 0.1.

**Macros.** Counted by `experiments/measure/src/bin/macros.rs`: same corpus and exclusions, by syntax, in the source as written; calls
inside bodies of `macro_rules!` are not counted, calls inside arguments of other calls are ("nested"). "Apps" are 21 application crates, 126 k code
lines. `r100m` is `minigen --profile real --seed 1 --lines 76000 --closures --drop --macros`, measured with the same tools. Per 1000 code lines:

| | Corpus = target | Apps | r100m |
|---|---|---|---|
| Macro calls | 31.7 | 38.9 | 29.4 |
| of macros of the crate itself | 10.1 | 5.4 | 9.8 |
| formatting, writing, logging | 9.6 | 20.0 | 9.0, stand-ins |
| `assert*!`, `debug_assert*!` | 4.4 | 2.1 | 4.2 |
| `panic!`, `unreachable!`, `todo!`, `unimplemented!` | 2.4 | 2.7 | 2.3 |
| `vec!` | 2.1 | 3.0 | 1.8, a stand-in |
| `matches!` | 1.3 | 0.9 | 1.4 |
| other macros of std / of other crates | 0.7 / 1.1 | 0.7 / 4.0 | 0.4 / 0.6, a stand-in |
| as operands / statements | 17.9 / 9.2 | 21.3 / 11.3 | 17.0 / 8.6 |
| as items / items of impls and traits | 2.4 / 0.58 | 3.2 / 0.07 | 2.1 / 0.46 |
| as types / patterns / nested in arguments | 0.35 / 0.035 / 1.2 | 0 / 0 / 2.5 | 0.27 / 0 / 1.0 |
| `macro_rules!` | 0.92 | 0.52 | 0.84 |
| that make items / are recursive / are defined in fns | 0.39 / 0.085 / 0.115 | 0.29 / 0.03 / 0.07 | 0.30 / 0.081 / **0** |
| Lines of calls / of definitions | 73 / 27 | 79 / 8.9 | 70 / 21 |
| Tokens in arguments / in definitions (of 7,037) | 355 / 225 | - | 354 / 176 (of 7,357) |

| Distributions | Corpus | r100m |
|---|---|---|
| Tokens of arguments | mean 11.5, p50 3, p90 17, p99 112, max 6,150 | mean 12.5, p50 5, p90 24, p99 145, max 551 |
| of calls that make items | mean 61, p50 15, p90 93 | mean 68, p50 37, p90 158 |
| Lines per definition | mean 29, p50 13, p90 50, max 952 | mean 25, p50 9, p90 33, max 181 |
| Arms per definition | mean 1.9, p90 2, max 101 | mean 1.3, p90 1, max 8 |
| Calls per macro of the crate | mean 11.9, p50 2, p90 20, max 1,141 | mean **25**, p50 2, p90 51, max 544 (with the stand-ins) |
| Depth of repetitions, of the definitions | none 47%, one 43%, two 4%, more 6% | none 48%, one 43%, two 8% |

Fragments in the corpus: ident 1.49, tt 0.65, expr 0.53, ty 0.35, meta 0.10, item 0.09, literal 0.09; lifetime, path, vis, block, pat and stmt together 0.08.

*How much code macros make* comes from `rustc -Zmacro-stats` (`experiments/measure/macrostats.py`), for the 34 crates of the corpus that could be built
offline (syn 2 in place of syn 3). What a nested or recursive macro makes counts again for the outer one, so these are upper bounds, and single crates exceed 100%.

| | Corpus | r100m |
|---|---|---|
| Share of the bytes of the expanded source made by calls | 33%, median crate 25% | 23% |
| made by derives | 13%, median crate 7% | 5% (Clone and Copy only) |
| Expansion per call: all | 5.6 lines, 236 bytes | 8.6 lines, 303 bytes |
| assertions and panics / `matches!` | 142 / 128 bytes | 109 / 104 bytes |
| formatting and logging / `vec!` | 118 / 79 bytes | 85 / 130 bytes, stand-ins |

An average expansion is thus about three times as long as its call. The corpus figures leave out wasmi, whose token-munching macro makes 30 MB,
14 times the crate; with it calls make 74%.

*Where r100m deviates.* Mini has no formatting, no `Vec` and no other crates: `digest!`, `text!`, `trace!`, `list!` and `largest!` stand for those macros and are ordinary `macro_rules!`,
while rustc expands `format_args!` itself. None in fns, no `vis`-only, `item`, `stmt`, `block`, `path` or `lifetime` fragments, no macros making macros
(profile `macros` has these last; the tests have all). Two macros make 1.1 MB, 56% of what calls make; with other seeds (2-5, at 85,000 lines) the share of calls is 12-21%.
`cfg!`, `line!`, `file!` and `module_path!` do not occur. Assumed, not measured: what the macros do, that 30% of assertions have a message, and that 30% of the definitions
stand at the root. Turning `--macros` on changes all later random choices: compare times per line, or with `--handwritten`, the same program expanded.
